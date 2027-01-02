use crate::{model::Track, store::Paths, youtube};
use anyhow::{Context, Result, bail, ensure};
use rodio::{Decoder, DeviceSinkBuilder, Player, Source};
use std::{
    fs::File,
    io::BufReader,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};
use stream_download::{
    Settings, StreamDownload, http::HttpStream, source::SourceStream,
    storage::temp::TempStorageProvider,
};

type AudioSource = Box<dyn Source<Item = f32> + Send>;

#[derive(Clone, Default)]
pub struct Snapshot {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub paused: bool,
    pub loading: bool,
    pub finished: bool,
    pub failed: bool,
}

pub enum Event {
    Ended,
    Error(String),
}
enum Command {
    Play(Track, u64),
    Prepared(u64, Track, Result<AudioSource>),
    Toggle,
    Pause(bool),
    Seek(u64),
    Volume(f32),
    Stop,
    Prefetch(Track),
    Shutdown,
    OutputError(String),
}

#[derive(Clone)]
pub struct AudioEngine {
    sender: mpsc::Sender<Command>,
    snapshot: Arc<Mutex<Snapshot>>,
}

impl AudioEngine {
    pub fn start(paths: Paths, events: mpsc::Sender<Event>) -> Result<Self> {
        let runtime = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?,
        );
        let (sender, receiver) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(Snapshot {
            paused: true,
            ..Default::default()
        }));
        let shared = snapshot.clone();
        let audio_commands = sender.clone();
        let reply = sender.clone();
        let (prepare_sender, prepare_receiver) = mpsc::channel::<(u64, Track, Arc<AtomicBool>)>();
        // One resolver/decoder worker: rapid track changes coalesce instead of spawning
        // an unbounded number of threads or helper processes.
        let (prefetch_sender, prefetch_receiver) = mpsc::channel::<Track>();
        let prefetch_paths = paths.clone();
        thread::Builder::new()
            .name("prefetch".into())
            .spawn(move || {
                let never = AtomicBool::new(false);
                while let Ok(mut track) = prefetch_receiver.recv() {
                    for newer in prefetch_receiver.try_iter() {
                        track = newer;
                    }
                    if track.source_type == "youtube"
                        && !track.check_offline_disk()
                        && youtube::tools_ready(&prefetch_paths)
                    {
                        let _ = youtube::resolve(&prefetch_paths, &track.source_uri, &never);
                    }
                }
            })?;
        thread::Builder::new()
            .name("source".into())
            .spawn(move || {
                while let Ok(mut request) = prepare_receiver.recv() {
                    for newer in prepare_receiver.try_iter() {
                        request = newer;
                    }
                    let (generation, track, cancel) = request;
                    if cancel.load(Ordering::Relaxed) {
                        continue;
                    }
                    let result = prepare(&paths, &track, &runtime, &cancel);
                    let _ = reply.send(Command::Prepared(generation, track, result));
                }
            })?;
        thread::Builder::new().name("audio".into()).spawn(move || {
            let mut output = None;
            let mut player: Option<Player> = None;
            let mut generation = 0u64;
            let mut cancel = Arc::new(AtomicBool::new(false));
            let mut pending_position = 0;
            let mut volume = 0.8;
            let mut active = false;
            let mut paused_state = true;
            loop {
                let poll = if active && !paused_state {
                    Duration::from_millis(100)
                } else {
                    Duration::from_millis(250)
                };
                match receiver.recv_timeout(poll) {
                    Ok(Command::Play(track, position)) => {
                        generation += 1;
                        cancel.store(true, Ordering::Relaxed);
                        cancel = Arc::new(AtomicBool::new(false));
                        if let Some(p) = player.take() {
                            p.stop();
                        }
                        active = false;
                        paused_state = false;
                        pending_position = position;
                        *shared.lock().unwrap() = Snapshot {
                            track_id: track.id.clone(),
                            title: track.title.clone(),
                            artist: track.artist.clone(),
                            position_ms: position,
                            duration_ms: track.duration_ms,
                            loading: true,
                            paused: false,
                            finished: false,
                            failed: false,
                        };
                        let _ = prepare_sender.send((generation, track, cancel.clone()));
                    }
                    Ok(Command::Prepared(g, track, result)) if g == generation => {
                        let result = (|| -> Result<()> {
                            let source = result?;
                            if output.is_none() {
                                output = Some(
                                    DeviceSinkBuilder::from_default_device()
                                        .context("Không mở được thiết bị âm thanh")?
                                        .with_error_callback({
                                            let commands = audio_commands.clone();
                                            move |error| {
                                                let _ = commands
                                                    .send(Command::OutputError(error.to_string()));
                                            }
                                        })
                                        .open_stream()?,
                                );
                            }
                            let sink = Player::connect_new(output.as_ref().unwrap().mixer());
                            let duration = source
                                .total_duration()
                                .map(|d| d.as_millis() as u64)
                                .unwrap_or(track.duration_ms);
                            let paused = shared.lock().unwrap().paused;
                            sink.set_volume(volume);
                            if paused {
                                sink.pause();
                            }
                            sink.append(source);
                            if pending_position > 0 {
                                sink.try_seek(Duration::from_millis(pending_position))?;
                            }
                            {
                                let mut s = shared.lock().unwrap();
                                s.loading = false;
                                s.duration_ms = duration;
                            }
                            player = Some(sink);
                            active = true;
                            Ok(())
                        })();
                        if let Err(e) = result {
                            let mut s = shared.lock().unwrap();
                            s.loading = false;
                            s.paused = true;
                            s.failed = true;
                            let _ = events.send(Event::Error(format!("{e:#}")));
                        }
                    }
                    Ok(Command::Prepared(..)) => {}
                    Ok(Command::OutputError(error)) => {
                        if let Some(p) = player.take() {
                            p.stop();
                        }
                        output = None;
                        active = false;
                        generation += 1;
                        cancel.store(true, Ordering::Relaxed);
                        let mut s = shared.lock().unwrap();
                        s.paused = true;
                        s.loading = false;
                        s.failed = true;
                        let _ = events.send(Event::Error(format!(
                            "Thiết bị âm thanh thay đổi: {error}. Bấm Phát để kết nối lại."
                        )));
                    }
                    Ok(Command::Toggle) => {
                        let mut s = shared.lock().unwrap();
                        s.paused = !s.paused;
                        paused_state = s.paused;
                        if let Some(p) = &player {
                            if s.paused {
                                p.pause();
                            } else {
                                p.play();
                            }
                        }
                    }
                    Ok(Command::Pause(paused)) => {
                        paused_state = paused;
                        shared.lock().unwrap().paused = paused;
                        if let Some(p) = &player {
                            if paused {
                                p.pause();
                            } else {
                                p.play();
                            }
                        }
                    }
                    Ok(Command::Seek(position)) => {
                        if let Some(p) = &player {
                            if let Err(e) = p.try_seek(Duration::from_millis(position)) {
                                let _ = events.send(Event::Error(e.to_string()));
                            }
                        } else {
                            pending_position = position;
                        }
                    }
                    Ok(Command::Volume(v)) => {
                        volume = v.clamp(0.0, 1.0);
                        if let Some(p) = &player {
                            p.set_volume(volume);
                        }
                    }
                    Ok(Command::Stop) => {
                        generation += 1;
                        cancel.store(true, Ordering::Relaxed);
                        if let Some(p) = player.take() {
                            p.stop();
                        }
                        output = None;
                        active = false;
                        paused_state = true;
                        *shared.lock().unwrap() = Snapshot {
                            paused: true,
                            ..Default::default()
                        };
                    }
                    Ok(Command::Prefetch(track)) => {
                        let _ = prefetch_sender.send(track);
                    }
                    Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        cancel.store(true, Ordering::Relaxed);
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if let Some(p) = &player {
                    shared.lock().unwrap().position_ms = p.get_pos().as_millis() as u64;
                    if active && p.empty() {
                        active = false;
                        paused_state = true;
                        let mut s = shared.lock().unwrap();
                        s.paused = true;
                        let interrupted =
                            s.duration_ms > 0 && s.position_ms.saturating_add(3000) < s.duration_ms;
                        s.finished = !interrupted;
                        s.failed = interrupted;
                        drop(s);
                        if interrupted {
                            let _ = events.send(Event::Error(
                                "Nguồn phát bị gián đoạn. Bấm Phát để thử lại từ vị trí đã lưu."
                                    .into(),
                            ));
                        } else {
                            let _ = events.send(Event::Ended);
                        }
                    }
                }
            }
        })?;
        Ok(Self { sender, snapshot })
    }
    pub fn play(&self, t: Track, pos: u64) {
        let _ = self.sender.send(Command::Play(t, pos));
    }
    pub fn toggle(&self) {
        let _ = self.sender.send(Command::Toggle);
    }
    pub fn pause(&self, p: bool) {
        let _ = self.sender.send(Command::Pause(p));
    }
    pub fn seek(&self, ms: u64) {
        let _ = self.sender.send(Command::Seek(ms));
    }
    pub fn volume(&self, v: f32) {
        let _ = self.sender.send(Command::Volume(v));
    }
    pub fn stop(&self) {
        let _ = self.sender.send(Command::Stop);
    }
    pub fn prefetch(&self, t: Track) {
        let _ = self.sender.send(Command::Prefetch(t));
    }
    pub fn shutdown(&self) {
        let _ = self.sender.send(Command::Shutdown);
    }
    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().unwrap().clone()
    }
}

fn prepare(
    paths: &Paths,
    track: &Track,
    runtime: &tokio::runtime::Runtime,
    cancel: &AtomicBool,
) -> Result<AudioSource> {
    ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy");
    if track.check_offline_disk() {
        return Ok(Box::new(Decoder::try_from(BufReader::with_capacity(
            65536,
            File::open(track.file_path.as_deref().unwrap())?,
        ))?));
    }
    ensure!(
        track.source_type == "youtube",
        "Không còn tệp nhạc trên máy; hãy nhập lại hoặc khôi phục bản sao lưu kèm nhạc"
    );
    let mut last_error = None;
    for attempt in 0..2 {
        ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy");
        let resolved = if attempt == 0 {
            youtube::resolve(paths, &track.source_uri, cancel)?
        } else {
            youtube::invalidate(&track.source_uri);
            youtube::resolve_fresh(paths, &track.source_uri, cancel)?
        };
        let result = (|| -> Result<AudioSource> {
            let client = reqwest::Client::builder()
                .default_headers(resolved.headers()?)
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(20))
                .build()?;
            let reader = runtime.block_on(async {
                let stream = HttpStream::new(client, resolved.url.parse()?)
                    .await
                    .map_err(|e| anyhow::anyhow!("{e:?}"))?;
                let len = stream
                    .content_length()
                    .current_value()
                    .context("Nguồn không thông báo kích thước; hãy tải offline")?;
                ensure!(
                    len <= 128 * 1024 * 1024,
                    "Bài dài vượt cache 128 MiB; hãy tải offline để nghe"
                );
                StreamDownload::from_stream(
                    stream,
                    TempStorageProvider::with_prefix_in("stream-", paths.cache.clone()),
                    Settings::default().prefetch_bytes(128 * 1024),
                )
                .await
                .map_err(|e| anyhow::anyhow!("{e:?}"))
            })?;
            let length = reader.content_length().unwrap_or(0);
            let decoder = Decoder::builder()
                .with_data(BufReader::with_capacity(32768, reader))
                .with_byte_len(length)
                .with_seekable(true)
                .with_hint("m4a")
                .build()?;
            Ok(Box::new(decoder))
        })();
        match result {
            Ok(source) => return Ok(source),
            Err(e) => last_error = Some(e),
        }
    }
    bail!("Không mở được nguồn phát: {}", last_error.unwrap())
}
