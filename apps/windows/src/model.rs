use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub duration_ms: u64,
    pub source_type: String,
    pub source_uri: String,
    #[serde(default)]
    pub media_path: Option<String>,
    #[serde(skip)]
    pub file_path: Option<String>,
    #[serde(skip)]
    pub is_offline: bool,
}

impl Track {
    /// Cached offline state for zero-I/O UI rendering.
    pub fn available_offline(&self) -> bool {
        self.is_offline
    }

    /// Explicitly checks the filesystem for the managed audio file.
    pub fn check_offline_disk(&self) -> bool {
        self.file_path
            .as_deref()
            .is_some_and(|p| Path::new(p).is_file())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub queue: Vec<String>,
    pub index: usize,
    pub position_ms: u64,
    pub shuffle: bool,
    /// 0 = off, 1 = repeat queue, 2 = repeat track.
    pub repeat: u8,
}

impl PlaybackState {
    pub fn advance(&mut self, backwards: bool, ended: bool) -> Option<&str> {
        let len = self.queue.len();
        if len == 0 {
            return None;
        }
        self.index = self.index.min(len - 1);
        if ended && self.repeat == 2 {
            // Keep the current index.
        } else if self.shuffle && len > 1 && !backwards {
            let offset = (uuid::Uuid::new_v4().as_u128() % (len - 1) as u128) as usize + 1;
            self.index = (self.index + offset) % len;
        } else if backwards {
            self.index = self.index.checked_sub(1).unwrap_or(len - 1);
        } else if self.index + 1 < len {
            self.index += 1;
        } else if !ended || self.repeat == 1 {
            self.index = 0;
        } else {
            self.position_ms = 0;
            return None;
        }
        self.position_ms = 0;
        self.queue.get(self.index).map(String::as_str)
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub version: u32,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_stops_and_repeat_modes_work() {
        let mut s = PlaybackState {
            queue: vec!["a".into(), "b".into()],
            ..Default::default()
        };
        assert_eq!(s.advance(false, true), Some("b"));
        assert_eq!(s.advance(false, true), None);
        s.repeat = 1;
        assert_eq!(s.advance(false, true), Some("a"));
        s.repeat = 2;
        assert_eq!(s.advance(false, true), Some("a"));
        assert_eq!(s.advance(true, false), Some("b"));
    }
}
