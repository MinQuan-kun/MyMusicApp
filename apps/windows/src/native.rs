use crate::audio::Snapshot;
use anyhow::Result;
use std::sync::mpsc::Sender;
use windows::{
    Foundation::TypedEventHandler,
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
        SystemMediaTransportControlsButton,
    },
    Win32::{
        Foundation::HWND,
        System::WinRT::{
            ISystemMediaTransportControlsInterop, RO_INIT_SINGLETHREADED, RoInitialize,
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WINDOW_STYLE},
    },
    core::{HSTRING, w},
};

#[derive(Clone, Copy)]
pub enum Action {
    Play,
    Pause,
    Next,
    Previous,
    Stop,
}
pub struct MediaControls {
    controls: SystemMediaTransportControls,
    window: HWND,
    token: i64,
    last_title: String,
    last_paused: Option<bool>,
}
impl MediaControls {
    pub fn new(actions: Sender<Action>) -> Result<Self> {
        unsafe {
            // The UI thread also hosts winit/OLE and native file dialogs, which require STA.
            RoInitialize(RO_INIT_SINGLETHREADED)?;
        }
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Miku Music Media"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )?
        };
        let interop: ISystemMediaTransportControlsInterop = windows::core::factory::<
            SystemMediaTransportControls,
            ISystemMediaTransportControlsInterop,
        >()?;
        let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(window)? };
        controls.SetIsEnabled(true)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.SetIsStopEnabled(true)?;
        let token = controls.ButtonPressed(&TypedEventHandler::new(
            move |_,
                  args: windows::core::Ref<
                '_,
                windows::Media::SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                if let Some(args) = args.as_ref() {
                    let action = match args.Button()? {
                        SystemMediaTransportControlsButton::Play => Some(Action::Play),
                        SystemMediaTransportControlsButton::Pause => Some(Action::Pause),
                        SystemMediaTransportControlsButton::Next => Some(Action::Next),
                        SystemMediaTransportControlsButton::Previous => Some(Action::Previous),
                        SystemMediaTransportControlsButton::Stop => Some(Action::Stop),
                        _ => None,
                    };
                    if let Some(a) = action {
                        let _ = actions.send(a);
                    }
                }
                Ok(())
            },
        ))?;
        Ok(Self {
            controls,
            window,
            token,
            last_title: String::new(),
            last_paused: None,
        })
    }
    pub fn update(&mut self, snapshot: &Snapshot) {
        if self.last_title != snapshot.track_id {
            if let Ok(updater) = self.controls.DisplayUpdater() {
                let _ = updater.SetType(MediaPlaybackType::Music);
                if let Ok(music) = updater.MusicProperties() {
                    let _ = music.SetTitle(&HSTRING::from(&snapshot.title));
                    let _ = music.SetArtist(&HSTRING::from(&snapshot.artist));
                }
                let _ = updater.Update();
            }
            self.last_title = snapshot.track_id.clone();
        }
        if self.last_paused != Some(snapshot.paused) {
            let _ = self.controls.SetPlaybackStatus(if snapshot.paused {
                MediaPlaybackStatus::Paused
            } else {
                MediaPlaybackStatus::Playing
            });
            self.last_paused = Some(snapshot.paused);
        }
    }
}
impl Drop for MediaControls {
    fn drop(&mut self) {
        let _ = self.controls.RemoveButtonPressed(self.token);
        let _ = self.controls.SetIsEnabled(false);
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
