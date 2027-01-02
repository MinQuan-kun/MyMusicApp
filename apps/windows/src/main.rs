#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod audio;
mod backup;
mod files;
mod io_util;
mod model;
mod native;
mod store;
mod youtube;
slint::include_modules!();
use anyhow::{Result, ensure};
use audio::AudioEngine;
use model::{PlaybackState, Playlist, Track};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use store::{Paths, Store};

fn row_eq(a: &TrackRow, b: &TrackRow) -> bool {
    a.id == b.id
        && a.title == b.title
        && a.artist == b.artist
        && a.detail == b.detail
        && a.offline == b.offline
        && a.active == b.active
        && a.liked == b.liked
        && a.cover == b.cover
        && a.duration == b.duration
}

fn sync_string_model(model: &Rc<VecModel<SharedString>>, next: &[SharedString]) {
    let cur_len = model.row_count();
    let shared = cur_len.min(next.len());
    for (i, item) in next.iter().enumerate().take(shared) {
        if model.row_data(i).as_ref() != Some(item) {
            model.set_row_data(i, item.clone());
        }
    }
    if next.len() > cur_len {
        for item in &next[cur_len..] {
            model.push(item.clone());
        }
    } else if cur_len > next.len() {
        for _ in next.len()..cur_len {
            model.remove(model.row_count() - 1);
        }
    }
}

fn sync_track_model(model: &Rc<VecModel<TrackRow>>, next: &[TrackRow]) {
    let cur_len = model.row_count();
    let shared = cur_len.min(next.len());
    for (i, item) in next.iter().enumerate().take(shared) {
        let changed = match model.row_data(i) {
            Some(ref old) => !row_eq(old, item),
            None => true,
        };
        if changed {
            model.set_row_data(i, item.clone());
        }
    }
    if next.len() > cur_len {
        for item in &next[cur_len..] {
            model.push(item.clone());
        }
    } else if cur_len > next.len() {
        for _ in next.len()..cur_len {
            model.remove(model.row_count() - 1);
        }
    }
}

struct State {
    paths: Paths,
    db: Store,
    tracks: Vec<Track>,
    track_index: HashMap<String, usize>,
    playlists: Vec<Playlist>,
    visible: Vec<Track>,
    tracks_model: Rc<VecModel<TrackRow>>,
    queue_model: Rc<VecModel<TrackRow>>,
    liked: Vec<String>,
    recent: Vec<String>,
    filter: usize,
    view_names_model: Rc<VecModel<SharedString>>,
    playlist_names_model: Rc<VecModel<SharedString>>,
    view: usize,
    selected: String,
    query: String,
    playback: PlaybackState,
    dirty_playback: bool,
    last_saved_pos_ms: u64,
    active_track_id: String,
}

impl State {
    fn new(paths: Paths, ui: &AppWindow) -> Result<Self> {
        let db = Store::open(&paths)?;
        let playback = db.playback();
        let last_saved_pos_ms = playback.position_ms;
        let liked = db.track_ids_setting("liked_track_ids");
        let recent = db.track_ids_setting("recent_track_ids");
        let tracks_model = Rc::new(VecModel::<TrackRow>::default());
        let queue_model = Rc::new(VecModel::<TrackRow>::default());
        ui.set_queue_tracks(ModelRc::from(queue_model.clone()));
        let view_names_model = Rc::new(VecModel::<SharedString>::default());
        let playlist_names_model = Rc::new(VecModel::<SharedString>::default());
        ui.set_tracks(ModelRc::from(tracks_model.clone()));
        ui.set_view_names(ModelRc::from(view_names_model.clone()));
        ui.set_playlist_names(ModelRc::from(playlist_names_model.clone()));
        Ok(Self {
            paths,
            db,
            playback,
            tracks: vec![],
            track_index: HashMap::new(),
            playlists: vec![],
            visible: vec![],
            tracks_model,
            queue_model,
            liked,
            recent,
            filter: 0,
            view_names_model,
            playlist_names_model,
            view: 0,
            selected: String::new(),
            query: String::new(),
            dirty_playback: false,
            last_saved_pos_ms,
            active_track_id: String::new(),
        })
    }
    fn track_by_id(&self, id: &str) -> Option<&Track> {
        self.track_index.get(id).and_then(|&i| self.tracks.get(i))
    }
    fn refresh(&mut self, ui: &AppWindow) -> Result<()> {
        let old_playlist = self.current_playlist().map(|p| p.id.clone());
        let current_id = self.playback.queue.get(self.playback.index).cloned();
        self.tracks = self.db.tracks()?;
        self.track_index = self
            .tracks
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id.clone(), i))
            .collect();
        self.playlists = self.db.playlists()?;
        let old_liked = self.liked.clone();
        self.liked.retain(|id| self.track_index.contains_key(id));
        self.liked.sort();
        self.liked.dedup();
        if self.liked != old_liked {
            self.db
                .save_track_ids_setting("liked_track_ids", &self.liked)?;
        }
        let old_recent = self.recent.clone();
        let mut seen = std::collections::HashSet::new();
        self.recent
            .retain(|id| self.track_index.contains_key(id) && seen.insert(id.clone()));
        self.recent.truncate(8);
        if self.recent != old_recent {
            self.db
                .save_track_ids_setting("recent_track_ids", &self.recent)?;
        }

        if let Some(id) = old_playlist {
            self.view = self
                .playlists
                .iter()
                .position(|p| p.id == id)
                .map(|i| i + 3)
                .unwrap_or(0);
        }
        let prev_len = self.playback.queue.len();
        self.playback
            .queue
            .retain(|id| self.track_index.contains_key(id));
        if self.playback.queue.len() != prev_len {
            self.dirty_playback = true;
        }
        self.playback.index = self
            .playback
            .index
            .min(self.playback.queue.len().saturating_sub(1));
        if let Some(id) = current_id {
            if let Some(index) = self.playback.queue.iter().position(|s| s == &id) {
                self.playback.index = index;
            } else {
                self.playback.position_ms = 0;
                self.dirty_playback = true;
            }
        }
        self.paint(ui);
        Ok(())
    }
    fn paint_active_only(&mut self, ui: &AppWindow, new_active_id: &str) {
        if self.active_track_id == new_active_id {
            return;
        }
        self.active_track_id = new_active_id.to_string();
        for model in [&self.tracks_model, &self.queue_model] {
            for i in 0..model.row_count() {
                if let Some(mut row) = model.row_data(i) {
                    let active = row.id.as_str() == new_active_id;
                    if row.active != active {
                        row.active = active;
                        model.set_row_data(i, row);
                    }
                }
            }
        }
        self.paint_now(ui);
        let current = self.playback.queue.get(self.playback.index);
        let recent_rows = self
            .recent
            .iter()
            .filter_map(|id| self.track_by_id(id))
            .map(|track| self.row(track, current))
            .collect::<Vec<_>>();
        ui.set_recent_tracks(ModelRc::from(Rc::new(VecModel::from(recent_rows))));
        ui.set_tools_ready(youtube::tools_ready(&self.paths));
    }
    fn paint(&mut self, ui: &AppWindow) {
        self.view = self.view.min(self.playlists.len() + 2);
        let names: Vec<SharedString> = ["Thư viện", "Có trên máy", "Hàng đợi"]
            .into_iter()
            .map(Into::into)
            .chain(self.playlists.iter().map(|p| p.name.clone().into()))
            .collect();
        sync_string_model(&self.view_names_model, &names);
        let playlist_names: Vec<SharedString> = self
            .playlists
            .iter()
            .map(|p| p.name.clone().into())
            .collect();
        sync_string_model(&self.playlist_names_model, &playlist_names);
        if ui.get_target_playlist() as usize >= self.playlists.len() {
            ui.set_target_playlist(0);
        }
        ui.set_view_index(self.view as i32);
        ui.set_filter_index(self.filter as i32);
        ui.set_liked_count(self.liked.len() as i32);
        let all: Vec<Track> = match self.view {
            0 => self.tracks.clone(),
            1 => self
                .tracks
                .iter()
                .filter(|t| t.available_offline())
                .cloned()
                .collect(),
            2 => self
                .playback
                .queue
                .iter()
                .filter_map(|id| self.track_by_id(id).cloned())
                .collect(),
            _ => self
                .current_playlist()
                .map(|p| {
                    p.track_ids
                        .iter()
                        .filter_map(|id| self.track_by_id(id).cloned())
                        .collect()
                })
                .unwrap_or_default(),
        };
        let query = self.query.trim().to_lowercase();
        self.visible = all
            .into_iter()
            .filter(|t| {
                (self.filter != 2 || t.available_offline())
                    && (self.filter != 3 || self.liked.contains(&t.id))
                    && (query.is_empty()
                        || t.title.to_lowercase().contains(&query)
                        || t.artist.to_lowercase().contains(&query))
            })
            .collect();
        let current = self.playback.queue.get(self.playback.index);
        self.active_track_id = current.cloned().unwrap_or_default();
        let rows = self
            .visible
            .iter()
            .map(|track| self.row(track, current))
            .collect::<Vec<_>>();
        sync_track_model(&self.tracks_model, &rows);
        let queue_rows = self
            .playback
            .queue
            .iter()
            .filter_map(|id| self.track_by_id(id))
            .map(|track| self.row(track, current))
            .collect::<Vec<_>>();
        sync_track_model(&self.queue_model, &queue_rows);
        let mut cards = vec![
            CollectionCard {
                title: "Bài hát đã thích".into(),
                subtitle: format!("{} bài hát đã lưu", self.liked.len()).into(),
                cover: 4,
                target: -1,
            },
            CollectionCard {
                title: "Sẵn sàng offline".into(),
                subtitle: format!(
                    "{} bài trên thiết bị",
                    self.tracks.iter().filter(|t| t.available_offline()).count()
                )
                .into(),
                cover: 1,
                target: 1,
            },
        ];
        for (index, playlist) in self.playlists.iter().take(2).enumerate() {
            cards.push(CollectionCard {
                title: playlist.name.clone().into(),
                subtitle: format!("Playlist · {} bài", playlist.track_ids.len()).into(),
                cover: cover_index(&playlist.id),
                target: index as i32 + 3,
            });
        }
        ui.set_collections(ModelRc::from(Rc::new(VecModel::from(cards))));
        let recent_rows = self
            .recent
            .iter()
            .filter_map(|id| self.track_by_id(id))
            .map(|track| self.row(track, current))
            .collect::<Vec<_>>();
        ui.set_recent_tracks(ModelRc::from(Rc::new(VecModel::from(recent_rows))));
        self.paint_now(ui);
        ui.set_heading(match self.view {
            0 => {
                if self.filter == 3 {
                    "Bài hát đã thích".into()
                } else {
                    "Nhạc của bạn".into()
                }
            }
            1 => "Sẵn sàng offline".into(),
            2 => "Hàng đợi".into(),
            _ => self
                .current_playlist()
                .map(|p| p.name.clone())
                .unwrap_or_default()
                .into(),
        });
        ui.set_subtitle(
            if query.is_empty() {
                format!(
                    "{} bài hát · {} có trên máy",
                    self.visible.len(),
                    self.visible
                        .iter()
                        .filter(|t| t.available_offline())
                        .count()
                )
            } else {
                format!("{} kết quả", self.visible.len())
            }
            .into(),
        );
        self.paint_selection(ui);
        ui.set_tools_ready(youtube::tools_ready(&self.paths));
        ui.set_shuffled(self.playback.shuffle);
        ui.set_repeat_mode(self.playback.repeat as i32);
    }
    fn row(&self, track: &Track, current: Option<&String>) -> TrackRow {
        TrackRow {
            id: track.id.clone().into(),
            title: track.title.clone().into(),
            artist: track.artist.clone().into(),
            detail: if track.available_offline() {
                "Offline"
            } else if track.source_type == "youtube" {
                "YouTube"
            } else {
                "Thiếu tệp"
            }
            .into(),
            duration: format_time(track.duration_ms).into(),
            offline: track.available_offline(),
            active: current == Some(&track.id),
            liked: self.liked.contains(&track.id),
            cover: cover_index(&track.id),
        }
    }
    fn paint_now(&self, ui: &AppWindow) {
        let id = self
            .playback
            .queue
            .get(self.playback.index)
            .cloned()
            .unwrap_or_default();
        ui.set_now_id(id.clone().into());
        ui.set_now_liked(self.liked.contains(&id));
        ui.set_now_cover(cover_index(&id));
        if let Some(track) = self.track_by_id(&id) {
            ui.set_now_title(track.title.clone().into());
            ui.set_now_artist(track.artist.clone().into());
        } else {
            ui.set_now_title("Chưa chọn bài hát".into());
            ui.set_now_artist("Nhập nhạc để bắt đầu".into());
            ui.set_duration(1.0);
            ui.set_position(0.0);
        }
    }
    fn toggle_like(&mut self, id: &str, ui: &AppWindow) -> Result<()> {
        if !self.track_index.contains_key(id) {
            return Ok(());
        }
        let mut next = self.liked.clone();
        if next.iter().any(|value| value == id) {
            next.retain(|value| value != id);
        } else {
            next.push(id.to_string());
        }
        self.db.save_track_ids_setting("liked_track_ids", &next)?;
        self.liked = next;
        self.paint(ui);
        Ok(())
    }
    fn paint_selection(&self, ui: &AppWindow) {
        let track = self.selected_track();
        ui.set_selected_id(self.selected.clone().into());
        ui.set_has_selection(track.is_some());
        ui.set_can_download(
            track.is_some_and(|t| t.source_type == "youtube" && !t.available_offline()),
        );
        ui.set_selected_offline(track.is_some_and(Track::available_offline));
        ui.set_can_relink(track.is_some_and(|t| t.source_type == "local"));
    }
    fn selected_track(&self) -> Option<&Track> {
        self.track_by_id(&self.selected)
    }
    fn current_playlist(&self) -> Option<&Playlist> {
        self.view.checked_sub(3).and_then(|i| self.playlists.get(i))
    }
    fn play_current(&mut self, engine: &AudioEngine) {
        if let Some(track) = self
            .playback
            .queue
            .get(self.playback.index)
            .and_then(|id| self.track_by_id(id))
            .cloned()
        {
            self.dirty_playback = true;
            model::remember_recent(&mut self.recent, &track.id);
            let _ = self
                .db
                .save_track_ids_setting("recent_track_ids", &self.recent);
            engine.play(track, self.playback.position_ms);
            self.prefetch_next(engine);
        }
    }
    fn prefetch_next(&self, engine: &AudioEngine) {
        if self.playback.queue.len() <= 1 || self.playback.shuffle {
            return;
        }
        let next_idx = self.playback.index + 1;
        let resolved_idx = if next_idx < self.playback.queue.len() {
            Some(next_idx)
        } else if self.playback.repeat == 1 {
            Some(0)
        } else {
            None
        };
        if let Some(track) = resolved_idx
            .and_then(|i| self.playback.queue.get(i))
            .and_then(|id| self.track_by_id(id))
            && track.source_type == "youtube"
            && !track.available_offline()
        {
            engine.prefetch(track.clone());
        }
    }
    fn advance(&mut self, engine: &AudioEngine, back: bool, ended: bool) {
        if self.playback.advance(back, ended).is_some() {
            self.play_current(engine);
        }
    }
    fn persist(&mut self, engine: &AudioEngine, force: bool) -> Result<()> {
        let snap = engine.snapshot();
        if self.playback.queue.get(self.playback.index) == Some(&snap.track_id) {
            let next_pos = if snap.finished { 0 } else { snap.position_ms };
            if next_pos.abs_diff(self.last_saved_pos_ms) >= 2000 {
                self.dirty_playback = true;
            }
            self.playback.position_ms = next_pos;
        }
        if !force && !self.dirty_playback {
            return Ok(());
        }
        self.db.save_playback(&self.playback)?;
        self.dirty_playback = false;
        self.last_saved_pos_ms = self.playback.position_ms;
        Ok(())
    }
}

enum JobEvent {
    Progress(String),
    Done(Result<String>),
}
#[derive(Clone)]
struct Jobs {
    sender: mpsc::Sender<JobEvent>,
    active: Arc<AtomicBool>,
    cancel: Arc<Mutex<Arc<AtomicBool>>>,
}
impl Jobs {
    fn start(
        &self,
        ui: &AppWindow,
        paths: Paths,
        title: &str,
        work: impl FnOnce(&Paths, &AtomicBool, &mpsc::Sender<JobEvent>) -> Result<String>
        + Send
        + 'static,
    ) {
        if self.active.swap(true, Ordering::SeqCst) {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *self.cancel.lock().unwrap() = cancel.clone();
        ui.set_busy(true);
        ui.set_status(title.into());
        let sender = self.sender.clone();
        thread::spawn(move || {
            let result = work(&paths, &cancel, &sender);
            let _ = sender.send(JobEvent::Done(result));
        });
    }
    fn cancel(&self) {
        self.cancel.lock().unwrap().store(true, Ordering::Relaxed);
    }
}

fn cover_index(id: &str) -> i32 {
    (id.bytes().fold(0u32, |value, byte| {
        value.wrapping_mul(31).wrapping_add(byte as u32)
    }) % 6) as i32
}

fn format_time(ms: u64) -> String {
    let sec = ms / 1000;
    if sec >= 3600 {
        format!("{}:{:02}:{:02}", sec / 3600, (sec / 60) % 60, sec % 60)
    } else {
        format!("{}:{:02}", sec / 60, sec % 60)
    }
}
fn report(ui: &AppWindow, result: Result<()>) {
    if let Err(e) = result {
        ui.set_status(format!("Lỗi: {e:#}").into());
    }
}
fn confirm(message: &str) -> bool {
    rfd::MessageDialog::new()
        .set_title("Miku Music")
        .set_description(message)
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
fn toggle(state: &mut State, engine: &AudioEngine) {
    let snapshot = engine.snapshot();
    if snapshot.track_id.is_empty() {
        state.play_current(engine);
    } else if snapshot.finished || snapshot.failed {
        if let Some(track) = state.track_by_id(&snapshot.track_id).cloned() {
            engine.play(
                track,
                if snapshot.finished {
                    0
                } else {
                    snapshot.position_ms
                },
            );
            state.prefetch_next(engine);
        }
    } else {
        engine.toggle();
    }
}

#[derive(Default)]
struct RenderCache {
    track_id: String,
    title: String,
    artist: String,
    duration_ms: u64,
    position_ms: u64,
    time_label: String,
    playing: bool,
    loading: bool,
}

fn main() {
    if let Err(e) = run() {
        rfd::MessageDialog::new()
            .set_title("Miku Music")
            .set_description(format!("Không mở được ứng dụng: {e:#}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
fn run() -> Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke-test");
    let temporary = if smoke {
        Some(tempfile::tempdir()?)
    } else {
        None
    };
    let paths = if let Some(dir) = &temporary {
        Paths::at(dir.path().to_path_buf())?
    } else {
        Paths::discover()?
    };
    let instance = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(paths.root.join("instance.lock"))?;
    anyhow::ensure!(
        instance.try_lock().is_ok(),
        "Miku Music đang chạy; mở lại từ biểu tượng ở khay hệ thống"
    );
    for file in std::fs::read_dir(&paths.cache)?.flatten() {
        if file.file_name().to_string_lossy().starts_with("stream-") && file.path().is_file() {
            let _ = std::fs::remove_file(file.path());
        }
    }
    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State::new(paths.clone(), &ui)?));
    state.borrow_mut().refresh(&ui)?;
    let (audio_tx, audio_rx) = mpsc::channel();
    let engine = AudioEngine::start(paths.clone(), audio_tx)?;
    let (job_tx, job_rx) = mpsc::channel();
    let jobs = Jobs {
        sender: job_tx,
        active: Arc::new(AtomicBool::new(false)),
        cancel: Arc::new(Mutex::new(Arc::new(AtomicBool::new(false)))),
    };

    macro_rules! bind {
        ($method:ident, |$win:ident,$s:ident,$j:ident,$a:ident; $($arg:ident),*| $body:block) => {{
            let weak=ui.as_weak();let capture=state.clone();let tasks=jobs.clone();let playback=engine.clone();
            ui.$method(move |$($arg),*| {if let Some($win)=weak.upgrade() {let $s=&capture;let $j=&tasks;let $a=&playback;$body}});
        }};
    }
    bind!(on_search,|win,s,_j,_a;text| {let mut s=s.borrow_mut();s.query=text.to_string();s.paint(&win);});
    bind!(on_select_view,|win,s,_j,_a;index| {let mut s=s.borrow_mut();s.view=index.max(0) as usize;s.filter=0;s.paint(&win);});
    bind!(on_filter,|win,s,_j,_a;index| {let mut s=s.borrow_mut();s.filter=index.clamp(0,3) as usize;s.paint(&win);});
    bind!(on_like_track,|win,s,_j,_a;id| {report(&win,s.borrow_mut().toggle_like(id.as_str(),&win));});
    bind!(on_open_collection,|win,s,_j,_a;target| {let mut s=s.borrow_mut();s.view=target.max(0) as usize;s.filter=if target<0 {3}else{0};s.paint(&win);});
    bind!(on_play_recent,|win,s,_j,a;id| {let mut s=s.borrow_mut();if s.track_by_id(id.as_str()).is_none(){return;}s.playback.queue=s.recent.clone();if let Some(index)=s.playback.queue.iter().position(|value|value==id.as_str()){s.playback.index=index;s.playback.position_ms=0;s.play_current(a);s.paint(&win);report(&win,s.persist(a,true));}});
    bind!(on_play_collection,|win,s,_j,a;target| {let mut s=s.borrow_mut();s.view=target.max(0) as usize;s.filter=if target<0 {3}else{0};s.query.clear();win.set_query("".into());s.paint(&win);if !s.visible.is_empty(){s.playback.queue=s.visible.iter().map(|track|track.id.clone()).collect();s.playback.index=0;s.playback.position_ms=0;s.play_current(a);s.paint(&win);report(&win,s.persist(a,true));}});
    bind!(on_play_queue,|win,s,_j,a;index| {let mut s=s.borrow_mut();if index>=0 && s.playback.select_queue_index(index as usize){s.play_current(a);s.paint(&win);report(&win,s.persist(a,true));}});
    bind!(on_show_queue,|win,s,_j,_a;| {let mut s=s.borrow_mut();s.view=2;s.paint(&win);});
    bind!(on_choose,|win,s,_j,_a;index| {
        let mut s=s.borrow_mut();if let Some(t)=s.visible.get(index as usize) {s.selected=t.id.clone();}s.paint_selection(&win);
    });
    bind!(on_play,|win,s,_j,a;index| {
        let mut s=s.borrow_mut();if index<0 || index as usize>=s.visible.len() {return;}
        s.playback.queue=s.visible.iter().map(|t|t.id.clone()).collect();s.playback.index=index as usize;s.playback.position_ms=0;
        s.play_current(a);s.paint(&win);report(&win,s.persist(a, true));
    });
    bind!(on_toggle,|_win,s,_j,a;| {toggle(&mut s.borrow_mut(),a);});
    bind!(on_next,|win,s,_j,a;| {let mut s=s.borrow_mut();s.advance(a,false,false);s.paint(&win);});
    bind!(on_previous,|win,s,_j,a;| {
        if a.snapshot().position_ms>3000 {a.seek(0);}else{let mut s=s.borrow_mut();s.advance(a,true,false);s.paint(&win);}
    });
    bind!(on_seek,|win,s,_j,a;seconds| {
        let ms = (seconds.max(0.0)*1000.0) as u64;
        a.seek(ms);
        win.set_position(seconds.max(0.0));
        s.borrow_mut().dirty_playback = true;
    });
    bind!(on_volume,|_win,_s,_j,a;value| {a.volume(value);});
    bind!(on_shuffle,|win,s,_j,a;| {let mut s=s.borrow_mut();s.playback.shuffle = !s.playback.shuffle;s.dirty_playback = true;s.paint(&win);report(&win,s.persist(a, true));});
    bind!(on_repeat,|win,s,_j,a;| {let mut s=s.borrow_mut();s.playback.repeat=(s.playback.repeat+1)%3;s.dirty_playback = true;s.paint(&win);report(&win,s.persist(a, true));});
    bind!(on_cancel_job,|win,_s,j,_a;| {j.cancel();win.set_status("Đang hủy thao tác…".into());});

    bind!(on_import_files,|win,s,j,_a;| {
        if win.get_busy(){return;}
        if let Some(files)=rfd::FileDialog::new().set_title("Chọn tệp nhạc").add_filter("Âm thanh",backup::AUDIO_EXTENSIONS).pick_files() {
            j.start(&win,s.borrow().paths.clone(),"Đang nhập nhạc…",move |paths,cancel,tx| {
                let mut count=0;let mut errors=vec![];
                for file in files {ensure!(!cancel.load(Ordering::Relaxed),"Đã hủy; các bài đã nhập vẫn được giữ");
                    let _=tx.send(JobEvent::Progress(format!("Đang nhập {}…",file.file_name().unwrap_or_default().to_string_lossy())));
                    match files::import_local(paths,&file,cancel){Ok(_)=>count+=1,Err(e)=>errors.push(format!("{}: {e}",file.display()))}
                }
                Ok(if errors.is_empty(){format!("Đã nhập {count} bài hát")}else{format!("Đã nhập {count} bài; lỗi: {}",errors.join("; "))})
            });
        }
    });
    bind!(on_add_youtube,|win,s,j,_a;| {
        if win.get_busy(){return;}
        let url=match youtube::canonical_url(&win.get_youtube_url()){Ok(url)=>url,Err(e)=>{win.set_status(e.to_string().into());return;}};
        let install=!youtube::tools_ready(&s.borrow().paths);
        if install && !confirm(&format!("Cài bộ hỗ trợ YouTube từ nguồn chính thức ({:.1} MiB)? Chỉ chạy khi cần lấy nguồn; có thể gỡ riêng sau.",youtube::tools_size() as f64/1048576.0)){return;}
        j.start(&win,s.borrow().paths.clone(),"Đang lấy thông tin YouTube…",move |paths,cancel,tx| {
            if install {youtube::install_tools(paths,cancel,|msg|{let _=tx.send(JobEvent::Progress(msg));})?;}
            let resolved=youtube::resolve(paths,&url,cancel)?;
            Store::open(paths)?.upsert_track(&resolved.track(&url))?;
            Ok(format!("Đã thêm: {}",resolved.title))
        });
        win.set_youtube_url("".into());
    });
    bind!(on_tools,|win,s,j,_a;| {
        if win.get_busy(){return;}
        let ready=youtube::tools_ready(&s.borrow().paths);
        if !confirm(if ready{"Gỡ bộ hỗ trợ YouTube? Nhạc đã tải vẫn nghe được."}else{"Tải bộ hỗ trợ YouTube (~24,5 MiB) từ nguồn phát hành chính thức?"}){return;}
        j.start(&win,s.borrow().paths.clone(),"Đang cập nhật bộ hỗ trợ…",move |paths,cancel,tx| {
            if ready {youtube::remove_tools(paths)?;}else{youtube::install_tools(paths,cancel,|msg|{let _=tx.send(JobEvent::Progress(msg));})?;}
            Ok(if ready{"Đã gỡ bộ hỗ trợ"}else{"Đã cài bộ hỗ trợ YouTube"}.into())
        });
    });
    bind!(on_download,|win,s,j,_a;| {
        if win.get_busy(){return;}
        let Some(track)=s.borrow().selected_track().cloned() else{return;};
        j.start(&win,s.borrow().paths.clone(),"Đang lấy nguồn tải…",move |paths,cancel,tx| {
            files::download(paths,&track,cancel,|bytes,total|{let _=tx.send(JobEvent::Progress(format!("Đang tải {} · {:.1} / {} MiB",track.title,bytes as f64/1048576.0,total.map(|n|format!("{:.1}",n as f64/1048576.0)).unwrap_or("?".into()))));})?;
            Ok(format!("Đã lưu offline: {}",track.title))
        });
    });
    bind!(on_relink,|win,s,j,_a;| {
        if win.get_busy(){return;}
        let Some(track)=s.borrow().selected_track().cloned() else{return;};
        if let Some(file)=rfd::FileDialog::new().set_title("Chọn lại tệp cho bài hát").add_filter("Âm thanh",backup::AUDIO_EXTENSIONS).pick_file() {
            j.start(&win,s.borrow().paths.clone(),"Đang nhập lại tệp…",move |paths,cancel,_|{files::relink(paths,&track.id,&file,cancel)?;Ok("Đã khôi phục tệp cho bài hát".into())});
        }
    });
    bind!(on_remove_offline,|win,s,j,a;| {
        if win.get_busy(){return;}
        let Some(track)=s.borrow().selected_track().cloned() else{return;};
        if !confirm("Xóa bản nhạc lưu trên máy? Bài vẫn còn trong thư viện và playlist."){return;}
        if a.snapshot().track_id==track.id {a.stop();}
        j.start(&win,s.borrow().paths.clone(),"Đang xóa bản offline…",move |paths,_,_|{files::remove_offline(paths,&track)?;Ok("Đã xóa bản offline".into())});
    });
    bind!(on_delete_track,|win,s,j,a;| {
        if win.get_busy(){return;}
        let Some(track)=s.borrow().selected_track().cloned() else{return;};
        if !confirm("Xóa bài khỏi thư viện, playlist và tệp do ứng dụng quản lý?"){return;}
        if a.snapshot().track_id==track.id {a.stop();}
        j.start(&win,s.borrow().paths.clone(),"Đang xóa bài…",move |paths,_,_|{files::remove_offline(paths,&track)?;Store::open(paths)?.delete_track(&track.id)?;Ok("Đã xóa bài hát".into())});
    });
    bind!(on_backup,|win,s,j,_a;include| {
        if win.get_busy(){return;}
        if let Some(file)=rfd::FileDialog::new().set_title("Xuất sao lưu Miku Music").set_file_name("miku-backup.zip").add_filter("Sao lưu ZIP",&["zip"]).save_file() {
            j.start(&win,s.borrow().paths.clone(),"Đang xuất bản sao lưu…",move |paths,cancel,_|{backup::export(paths,&file,include,cancel)?;Ok(format!("Đã lưu {}",file.display()))});
        }
    });
    bind!(on_restore,|win,s,j,_a;| {
        if win.get_busy(){return;}
        if let Some(file)=rfd::FileDialog::new().set_title("Nhập bản sao lưu").add_filter("Sao lưu ZIP",&["zip"]).pick_file() {
            if !confirm("Gộp bản sao lưu vào thư viện? Playlist có cùng ID sẽ được cập nhật theo bản sao lưu."){return;}
            j.start(&win,s.borrow().paths.clone(),"Đang nhập bản sao lưu…",move |paths,cancel,_|{let n=backup::import(paths,&file,cancel)?;Ok(format!("Đã khôi phục {n} bài hát"))});
        }
    });
    bind!(on_create_playlist,|win,s,_j,_a;| {
        if win.get_busy(){return;}
        let mut s=s.borrow_mut();let name=win.get_playlist_name().trim().to_string();
        let result=(||->Result<()>{s.db.save_playlist(&Playlist{id:uuid::Uuid::new_v4().to_string(),name,track_ids:vec![]})?;s.refresh(&win)})();
        report(&win,result);win.set_playlist_name("".into());
    });
    bind!(on_rename_playlist,|win,s,_j,_a;| {
        if win.get_busy(){return;}
        let mut s=s.borrow_mut();if let Some(mut p)=s.current_playlist().cloned(){p.name=win.get_playlist_name().trim().to_string();let result=s.db.save_playlist(&p).and_then(|_|s.refresh(&win));report(&win,result);}
    });
    bind!(on_delete_playlist,|win,s,_j,_a;| {
        if win.get_busy(){return;}
        let playlist=s.borrow().current_playlist().cloned();
        if let Some(p)=playlist && confirm("Xóa playlist này? Các bài hát vẫn được giữ."){let mut s=s.borrow_mut();let result=s.db.delete_playlist(&p.id).and_then(|_|s.refresh(&win));report(&win,result);}
    });
    bind!(on_add_to_playlist,|win,s,_j,_a;index| {
        if win.get_busy(){return;}
        let mut s=s.borrow_mut();if let (Some(track),Some(mut p))=(s.selected_track().cloned(),s.playlists.get(index as usize).cloned()){
            if !p.track_ids.contains(&track.id){p.track_ids.push(track.id);}
            let result=s.db.save_playlist(&p).and_then(|_|s.refresh(&win));report(&win,result);
        }
    });
    bind!(on_remove_from_playlist,|win,s,_j,_a;| {
        if win.get_busy(){return;}
        let mut s=s.borrow_mut();if let Some(mut p)=s.current_playlist().cloned(){p.track_ids.retain(|id|id!=&s.selected);let result=s.db.save_playlist(&p).and_then(|_|s.refresh(&win));report(&win,result);}
    });
    bind!(on_move_track,|win,s,_j,_a;direction| {
        if win.get_busy(){return;}
        let mut s=s.borrow_mut();if let Some(mut p)=s.current_playlist().cloned() && let Some(i)=p.track_ids.iter().position(|id|id==&s.selected){let target=i as i32+direction;if target>=0 && (target as usize)<p.track_ids.len(){p.track_ids.swap(i,target as usize);let result=s.db.save_playlist(&p).and_then(|_|s.refresh(&win));report(&win,result);}}
    });
    bind!(on_quit,|win,s,j,a;| {j.cancel();report(&win,s.borrow_mut().persist(a, true));a.shutdown();let _=slint::quit_event_loop();});

    let (native_tx, native_rx) = mpsc::channel();
    let mut media = match native::MediaControls::new(native_tx) {
        Ok(controls) => Some(controls),
        Err(error) => {
            ui.set_status(format!("Điều khiển media Windows chưa sẵn sàng: {error}").into());
            None
        }
    };
    let menu = tray_icon::menu::Menu::new();
    let show = tray_icon::menu::MenuItem::new("Mở Miku Music", true, None);
    let pause = tray_icon::menu::MenuItem::new("Phát / Tạm dừng", true, None);
    let next = tray_icon::menu::MenuItem::new("Bài tiếp theo", true, None);
    let quit = tray_icon::menu::MenuItem::new("Thoát", true, None);
    menu.append_items(&[&show, &pause, &next, &quit])?;
    let icon = tray_icon::Icon::from_rgba(
        include_bytes!("../../../shared/branding/tray.rgba").to_vec(),
        32,
        32,
    )?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_tooltip("Miku Music")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .build();
    if tray.is_ok() {
        let weak = ui.as_weak();
        ui.window().on_close_requested(move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    } else {
        ui.window().on_close_requested(|| {
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::HideWindow
        });
    }
    let weak = ui.as_weak();
    let tick_state = state.clone();
    let tick_audio = engine.clone();
    let tick_jobs = jobs.clone();
    let timer = slint::Timer::default();
    let mut last_saved = Instant::now();
    let started = Instant::now();
    let mut cache = RenderCache::default();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(120),
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            while let Ok(event) = job_rx.try_recv() {
                match event {
                    JobEvent::Progress(message) => ui.set_status(message.into()),
                    JobEvent::Done(result) => {
                        tick_jobs.active.store(false, Ordering::SeqCst);
                        ui.set_busy(false);
                        ui.set_status(
                            match result {
                                Ok(s) => s,
                                Err(e) => format!("Lỗi: {e:#}"),
                            }
                            .into(),
                        );
                        report(&ui, tick_state.borrow_mut().refresh(&ui));
                    }
                }
            }
            while let Ok(event) = audio_rx.try_recv() {
                match event {
                    audio::Event::Ended => {
                        let mut s = tick_state.borrow_mut();
                        s.advance(&tick_audio, false, true);
                        s.paint(&ui);
                    }
                    audio::Event::Error(error) => ui.set_status(error.into()),
                }
            }
            while let Ok(action) = native_rx.try_recv() {
                match action {
                    native::Action::Play => {
                        let snapshot = tick_audio.snapshot();
                        if snapshot.track_id.is_empty() || snapshot.finished || snapshot.failed {
                            toggle(&mut tick_state.borrow_mut(), &tick_audio);
                        } else {
                            tick_audio.pause(false);
                        }
                    }
                    native::Action::Pause => tick_audio.pause(true),
                    native::Action::Stop => tick_audio.stop(),
                    native::Action::Next => {
                        tick_state.borrow_mut().advance(&tick_audio, false, false)
                    }
                    native::Action::Previous => {
                        tick_state.borrow_mut().advance(&tick_audio, true, false)
                    }
                }
            }
            while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                if event.id == *show.id() {
                    let _ = ui.show();
                } else if event.id == *pause.id() {
                    toggle(&mut tick_state.borrow_mut(), &tick_audio);
                } else if event.id == *next.id() {
                    tick_state.borrow_mut().advance(&tick_audio, false, false);
                } else if event.id == *quit.id() {
                    tick_jobs.cancel();
                    let _ = tick_state.borrow_mut().persist(&tick_audio, true);
                    tick_audio.shutdown();
                    let _ = slint::quit_event_loop();
                }
            }
            let snapshot = tick_audio.snapshot();
            let (title, artist, duration_ms, position_ms, track_id) =
                if !snapshot.track_id.is_empty() {
                    (
                        snapshot.title.clone(),
                        snapshot.artist.clone(),
                        snapshot.duration_ms,
                        snapshot.position_ms,
                        snapshot.track_id.clone(),
                    )
                } else {
                    let s = tick_state.borrow();
                    if let Some(t) = s
                        .playback
                        .queue
                        .get(s.playback.index)
                        .and_then(|id| s.track_by_id(id))
                    {
                        (
                            t.title.clone(),
                            t.artist.clone(),
                            t.duration_ms,
                            s.playback.position_ms,
                            String::new(),
                        )
                    } else {
                        (String::new(), String::new(), 0, 0, String::new())
                    }
                };
            if !title.is_empty() {
                if cache.title != title {
                    ui.set_now_title(title.clone().into());
                    cache.title = title;
                }
                if cache.artist != artist {
                    ui.set_now_artist(artist.clone().into());
                    cache.artist = artist;
                }
                if cache.duration_ms != duration_ms {
                    ui.set_duration((duration_ms as f32 / 1000.0).max(1.0));
                    cache.duration_ms = duration_ms;
                }
                if !ui.get_seeking() && cache.position_ms != position_ms {
                    ui.set_position(position_ms as f32 / 1000.0);
                    cache.position_ms = position_ms;
                }
                if !snapshot.track_id.is_empty() {
                    let label = format!(
                        "{} / {}",
                        format_time(position_ms),
                        format_time(duration_ms)
                    );
                    if cache.time_label != label {
                        ui.set_time_label(label.clone().into());
                        cache.time_label = label;
                    }
                }
            }
            let playing = !snapshot.paused;
            if cache.playing != playing {
                ui.set_playing(playing);
                cache.playing = playing;
            }
            if cache.loading != snapshot.loading {
                ui.set_loading(snapshot.loading);
                cache.loading = snapshot.loading;
            }
            if track_id != cache.track_id {
                cache.track_id = track_id.clone();
                tick_state.borrow_mut().paint_active_only(&ui, &track_id);
            }
            if let Some(media) = &mut media {
                media.update(&snapshot);
            }
            if last_saved.elapsed() >= Duration::from_secs(10) {
                report(&ui, tick_state.borrow_mut().persist(&tick_audio, false));
                last_saved = Instant::now();
            }
            if smoke && started.elapsed() > Duration::from_secs(2) {
                tick_audio.shutdown();
                let _ = slint::quit_event_loop();
            }
        },
    );
    ui.show()?;
    slint::run_event_loop_until_quit()?;
    jobs.cancel();
    let _ = state.borrow_mut().persist(&engine, true);
    engine.shutdown();
    drop(tray);
    Ok(())
}
