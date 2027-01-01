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
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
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

struct State {
    paths: Paths,
    db: Store,
    tracks: Vec<Track>,
    playlists: Vec<Playlist>,
    visible: Vec<Track>,
    view: usize,
    selected: String,
    query: String,
    playback: PlaybackState,
}
impl State {
    fn new(paths: Paths) -> Result<Self> {
        let db = Store::open(&paths)?;
        let playback = db.playback();
        Ok(Self {
            paths,
            db,
            playback,
            tracks: vec![],
            playlists: vec![],
            visible: vec![],
            view: 0,
            selected: String::new(),
            query: String::new(),
        })
    }
    fn refresh(&mut self, ui: &AppWindow) -> Result<()> {
        let old_playlist = self.current_playlist().map(|p| p.id.clone());
        let current_id = self.playback.queue.get(self.playback.index).cloned();
        self.tracks = self.db.tracks()?;
        self.playlists = self.db.playlists()?;
        if let Some(id) = old_playlist {
            self.view = self
                .playlists
                .iter()
                .position(|p| p.id == id)
                .map(|i| i + 3)
                .unwrap_or(0);
        }
        self.playback
            .queue
            .retain(|id| self.tracks.iter().any(|t| &t.id == id));
        self.playback.index = self
            .playback
            .index
            .min(self.playback.queue.len().saturating_sub(1));
        if let Some(id) = current_id {
            if let Some(index) = self.playback.queue.iter().position(|s| s == &id) {
                self.playback.index = index;
            } else {
                self.playback.position_ms = 0;
            }
        }
        self.paint(ui);
        Ok(())
    }
    fn paint(&mut self, ui: &AppWindow) {
        self.view = self.view.min(self.playlists.len() + 2);
        let names: Vec<SharedString> = ["Thư viện", "Có trên máy", "Hàng đợi"]
            .into_iter()
            .map(Into::into)
            .chain(self.playlists.iter().map(|p| p.name.clone().into()))
            .collect();
        ui.set_view_names(ModelRc::new(VecModel::from(names)));
        ui.set_playlist_names(ModelRc::new(VecModel::from(
            self.playlists
                .iter()
                .map(|p| p.name.clone().into())
                .collect::<Vec<SharedString>>(),
        )));
        if ui.get_target_playlist() as usize >= self.playlists.len() {
            ui.set_target_playlist(0);
        }
        ui.set_view_index(self.view as i32);
        let all = match self.view {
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
                .filter_map(|id| self.tracks.iter().find(|t| &t.id == id).cloned())
                .collect(),
            _ => self
                .current_playlist()
                .map(|p| {
                    p.track_ids
                        .iter()
                        .filter_map(|id| self.tracks.iter().find(|t| &t.id == id).cloned())
                        .collect()
                })
                .unwrap_or_default(),
        };
        let query = self.query.trim().to_lowercase();
        self.visible = all
            .into_iter()
            .filter(|t| {
                query.is_empty()
                    || t.title.to_lowercase().contains(&query)
                    || t.artist.to_lowercase().contains(&query)
            })
            .collect();
        let current = self.playback.queue.get(self.playback.index);
        let rows = self
            .visible
            .iter()
            .map(|t| TrackRow {
                id: t.id.clone().into(),
                title: t.title.clone().into(),
                artist: t.artist.clone().into(),
                offline: t.available_offline(),
                active: current == Some(&t.id),
                detail: format!(
                    "{} · {}",
                    format_time(t.duration_ms),
                    if t.available_offline() {
                        "Offline"
                    } else if t.source_type == "youtube" {
                        "YouTube"
                    } else {
                        "Thiếu tệp"
                    }
                )
                .into(),
            })
            .collect::<Vec<_>>();
        ui.set_tracks(ModelRc::new(VecModel::from(rows)));
        ui.set_heading(match self.view {
            0 => "Nhạc của bạn".into(),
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
        self.tracks.iter().find(|t| t.id == self.selected)
    }
    fn current_playlist(&self) -> Option<&Playlist> {
        self.view.checked_sub(3).and_then(|i| self.playlists.get(i))
    }
    fn play_current(&self, engine: &AudioEngine) {
        if let Some(track) = self
            .playback
            .queue
            .get(self.playback.index)
            .and_then(|id| self.tracks.iter().find(|t| &t.id == id))
        {
            engine.play(track.clone(), self.playback.position_ms);
        }
    }
    fn advance(&mut self, engine: &AudioEngine, back: bool, ended: bool) {
        if self.playback.advance(back, ended).is_some() {
            self.play_current(engine);
        }
    }
    fn persist(&mut self, engine: &AudioEngine) -> Result<()> {
        let snap = engine.snapshot();
        if self.playback.queue.get(self.playback.index) == Some(&snap.track_id) {
            self.playback.position_ms = if snap.finished { 0 } else { snap.position_ms };
        }
        self.db.save_playback(&self.playback)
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
fn toggle(state: &State, engine: &AudioEngine) {
    let snapshot = engine.snapshot();
    if snapshot.track_id.is_empty() {
        state.play_current(engine);
    } else if snapshot.finished || snapshot.failed {
        if let Some(track) = state.tracks.iter().find(|t| t.id == snapshot.track_id) {
            engine.play(
                track.clone(),
                if snapshot.finished {
                    0
                } else {
                    snapshot.position_ms
                },
            );
        }
    } else {
        engine.toggle();
    }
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
    let state = Rc::new(RefCell::new(State::new(paths.clone())?));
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
    bind!(on_select_view,|win,s,_j,_a;index| {let mut s=s.borrow_mut();s.view=index.max(0) as usize;s.paint(&win);});
    bind!(on_show_queue,|win,s,_j,_a;| {let mut s=s.borrow_mut();s.view=2;s.paint(&win);});
    bind!(on_choose,|win,s,_j,_a;index| {
        let mut s=s.borrow_mut();if let Some(t)=s.visible.get(index as usize) {s.selected=t.id.clone();}s.paint_selection(&win);
    });
    bind!(on_play,|win,s,_j,a;index| {
        let mut s=s.borrow_mut();if index<0 || index as usize>=s.visible.len() {return;}
        s.playback.queue=s.visible.iter().map(|t|t.id.clone()).collect();s.playback.index=index as usize;s.playback.position_ms=0;
        s.play_current(a);s.paint(&win);report(&win,s.persist(a));
    });
    bind!(on_toggle,|_win,s,_j,a;| {toggle(&s.borrow(),a);});
    bind!(on_next,|win,s,_j,a;| {let mut s=s.borrow_mut();s.advance(a,false,false);s.paint(&win);});
    bind!(on_previous,|win,s,_j,a;| {
        if a.snapshot().position_ms>3000 {a.seek(0);}else{let mut s=s.borrow_mut();s.advance(a,true,false);s.paint(&win);}
    });
    bind!(on_seek,|_win,_s,_j,a;seconds| {a.seek((seconds.max(0.0)*1000.0) as u64);});
    bind!(on_volume,|_win,_s,_j,a;value| {a.volume(value);});
    bind!(on_shuffle,|win,s,_j,a;| {let mut s=s.borrow_mut();s.playback.shuffle = !s.playback.shuffle;s.paint(&win);report(&win,s.persist(a));});
    bind!(on_repeat,|win,s,_j,a;| {let mut s=s.borrow_mut();s.playback.repeat=(s.playback.repeat+1)%3;s.paint(&win);report(&win,s.persist(a));});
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
    bind!(on_quit,|win,s,j,a;| {j.cancel();report(&win,s.borrow_mut().persist(a));a.shutdown();let _=slint::quit_event_loop();});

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
    let mut last_track = String::new();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(250),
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
                            toggle(&tick_state.borrow(), &tick_audio);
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
                    toggle(&tick_state.borrow(), &tick_audio);
                } else if event.id == *next.id() {
                    tick_state.borrow_mut().advance(&tick_audio, false, false);
                } else if event.id == *quit.id() {
                    tick_jobs.cancel();
                    let _ = tick_state.borrow_mut().persist(&tick_audio);
                    tick_audio.shutdown();
                    let _ = slint::quit_event_loop();
                }
            }
            let snapshot = tick_audio.snapshot();
            if !snapshot.track_id.is_empty() {
                ui.set_now_title(snapshot.title.clone().into());
                ui.set_now_artist(snapshot.artist.clone().into());
                ui.set_duration(snapshot.duration_ms as f32 / 1000.0);
                ui.set_position(snapshot.position_ms as f32 / 1000.0);
                ui.set_time_label(
                    format!(
                        "{} / {}",
                        format_time(snapshot.position_ms),
                        format_time(snapshot.duration_ms)
                    )
                    .into(),
                );
            } else {
                let s = tick_state.borrow();
                if let Some(t) = s
                    .playback
                    .queue
                    .get(s.playback.index)
                    .and_then(|id| s.tracks.iter().find(|t| &t.id == id))
                {
                    ui.set_now_title(t.title.clone().into());
                    ui.set_now_artist(t.artist.clone().into());
                    ui.set_duration(t.duration_ms as f32 / 1000.0);
                    ui.set_position(s.playback.position_ms as f32 / 1000.0);
                }
            }
            ui.set_playing(!snapshot.paused);
            ui.set_loading(snapshot.loading);
            if snapshot.track_id != last_track {
                last_track = snapshot.track_id.clone();
                tick_state.borrow_mut().paint(&ui);
            }
            if let Some(media) = &mut media {
                media.update(&snapshot);
            }
            if last_saved.elapsed() >= Duration::from_secs(10) {
                report(&ui, tick_state.borrow_mut().persist(&tick_audio));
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
    let _ = state.borrow_mut().persist(&engine);
    engine.shutdown();
    drop(tray);
    Ok(())
}
