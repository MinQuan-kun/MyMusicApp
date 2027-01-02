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

/// Keep recent history unique, most-recent first, and bounded independently of queue order.
pub fn remember_recent(recent: &mut Vec<String>, id: &str) {
    recent.retain(|value| value != id);
    recent.insert(0, id.to_string());
    recent.truncate(8);
}

impl PlaybackState {
    /// Select an item from the existing queue without rebuilding it from a filtered view.
    pub fn select_queue_index(&mut self, index: usize) -> bool {
        if index >= self.queue.len() {
            return false;
        }
        self.index = index;
        self.position_ms = 0;
        true
    }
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
    fn recent_history_is_unique_bounded_and_moves_replayed_items_to_front() {
        let mut recent = vec![];
        for index in 0..12 {
            remember_recent(&mut recent, &format!("track-{index}"));
        }
        assert_eq!(recent.len(), 8);
        assert_eq!(recent[0], "track-11");
        remember_recent(&mut recent, "track-8");
        assert_eq!(recent[0], "track-8");
        assert_eq!(recent.len(), 8);
        assert_eq!(recent.iter().filter(|id| *id == "track-8").count(), 1);
    }
    #[test]
    fn selecting_queue_item_preserves_original_order_and_rejects_invalid_indices() {
        let mut state = PlaybackState {
            queue: vec!["library-a".into(), "library-b".into(), "library-c".into()],
            index: 0,
            position_ms: 8_000,
            ..Default::default()
        };
        assert!(state.select_queue_index(2));
        assert_eq!(state.queue, vec!["library-a", "library-b", "library-c"]);
        assert_eq!(state.index, 2);
        assert_eq!(state.position_ms, 0);
        assert!(!state.select_queue_index(9));
        assert_eq!(state.index, 2);
    }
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
