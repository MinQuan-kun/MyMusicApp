use crate::model::{PlaybackState, Playlist, Track};
use anyhow::{Context, Result, ensure};
use directories::ProjectDirs;
use rusqlite::{Connection, OptionalExtension, params};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone)]
pub struct Paths {
    pub root: PathBuf,
    pub media: PathBuf,
    pub tools: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn discover() -> Result<Self> {
        if let Some(root) = std::env::var_os("MIKU_DATA_DIR") {
            let root = PathBuf::from(root);
            ensure!(
                root.is_absolute(),
                "MIKU_DATA_DIR phải là đường dẫn tuyệt đối"
            );
            return Self::at(root);
        }
        let dirs = ProjectDirs::from("com", "minh", "MikuMusic")
            .context("Không tìm thấy thư mục dữ liệu")?;
        Self::at(dirs.data_local_dir().to_path_buf())
    }
    pub fn at(root: PathBuf) -> Result<Self> {
        let p = Self {
            media: root.join("media"),
            tools: root.join("tools"),
            cache: root.join("cache"),
            root,
        };
        for dir in [&p.root, &p.media, &p.tools, &p.cache] {
            fs::create_dir_all(dir)?;
        }
        Ok(p)
    }
}

pub struct Store {
    pub conn: Connection,
}

impl Store {
    pub fn open(paths: &Paths) -> Result<Self> {
        let conn = Connection::open(paths.root.join("library.sqlite3"))?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
            CREATE TABLE IF NOT EXISTS tracks(
                id TEXT PRIMARY KEY, title TEXT NOT NULL, artist TEXT NOT NULL,
                duration_ms INTEGER NOT NULL DEFAULT 0, source_type TEXT NOT NULL,
                source_uri TEXT NOT NULL, file_path TEXT, UNIQUE(source_type,source_uri));
            CREATE TABLE IF NOT EXISTS playlists(id TEXT PRIMARY KEY,name TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS playlist_tracks(
                playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
                track_id TEXT NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                position INTEGER NOT NULL, PRIMARY KEY(playlist_id,track_id));
            CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY,value TEXT NOT NULL);
            PRAGMA user_version=1;",
        )?;
        Ok(Self { conn })
    }

    pub fn tracks(&self) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare("SELECT id,title,artist,duration_ms,source_type,source_uri,file_path FROM tracks ORDER BY title COLLATE NOCASE,id")?;
        let tracks = stmt
            .query_map([], |r| {
                let file_path: Option<String> = r.get(6)?;
                let is_offline = file_path.as_deref().is_some_and(|p| Path::new(p).is_file());
                Ok(Track {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    artist: r.get(2)?,
                    duration_ms: r.get(3)?,
                    source_type: r.get(4)?,
                    source_uri: r.get(5)?,
                    file_path,
                    media_path: None,
                    is_offline,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(tracks)
    }

    pub fn find_track_by_source(
        &self,
        source_type: &str,
        source_uri: &str,
    ) -> Result<Option<Track>> {
        self.conn
            .query_row(
                "SELECT id,title,artist,duration_ms,source_type,source_uri,file_path FROM tracks WHERE source_type=?1 AND source_uri=?2 LIMIT 1",
                params![source_type, source_uri],
                |r| {
                    let file_path: Option<String> = r.get(6)?;
                    let is_offline = file_path
                        .as_deref()
                        .is_some_and(|p| Path::new(p).is_file());
                    Ok(Track {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        artist: r.get(2)?,
                        duration_ms: r.get(3)?,
                        source_type: r.get(4)?,
                        source_uri: r.get(5)?,
                        file_path,
                        media_path: None,
                        is_offline,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn upsert_track(&self, t: &Track) -> Result<String> {
        let existing: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM tracks WHERE source_type=?1 AND source_uri=?2",
                params![t.source_type, t.source_uri],
                |r| r.get(0),
            )
            .optional()?;
        let id = existing.unwrap_or_else(|| t.id.clone());
        self.conn.execute(
            "INSERT INTO tracks(id,title,artist,duration_ms,source_type,source_uri,file_path)
            VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET
            title=excluded.title,artist=excluded.artist,duration_ms=excluded.duration_ms,
            file_path=COALESCE(excluded.file_path,tracks.file_path)",
            params![
                id,
                t.title,
                t.artist,
                t.duration_ms,
                t.source_type,
                t.source_uri,
                t.file_path
            ],
        )?;
        Ok(id)
    }

    pub fn set_file(&self, id: &str, file: Option<&Path>) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE tracks SET file_path=?1 WHERE id=?2",
            params![file.map(|p| p.to_string_lossy().to_string()), id],
        )?;
        ensure!(updated == 1, "Bài hát đã bị xóa");
        Ok(())
    }

    pub fn playlists(&self) -> Result<Vec<Playlist>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id,name FROM playlists ORDER BY name COLLATE NOCASE")?;
        let mut result = stmt
            .query_map([], |r| {
                Ok(Playlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    track_ids: vec![],
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if !result.is_empty() {
            let mut members = std::collections::HashMap::<String, Vec<String>>::new();
            let mut s = self.conn.prepare(
                "SELECT playlist_id,track_id FROM playlist_tracks ORDER BY playlist_id,position",
            )?;
            let rows = s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for row in rows {
                let (pid, tid) = row?;
                members.entry(pid).or_default().push(tid);
            }
            for p in &mut result {
                if let Some(ids) = members.remove(&p.id) {
                    p.track_ids = ids;
                }
            }
        }
        Ok(result)
    }

    pub fn save_playlist(&mut self, p: &Playlist) -> Result<()> {
        ensure!(
            !p.name.trim().is_empty(),
            "Tên playlist không được để trống"
        );
        let tx = self.conn.savepoint()?;
        tx.execute("INSERT INTO playlists(id,name) VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET name=excluded.name", params![p.id,p.name.trim()])?;
        tx.execute("DELETE FROM playlist_tracks WHERE playlist_id=?1", [&p.id])?;
        for (position, id) in p.track_ids.iter().enumerate() {
            tx.execute("INSERT OR IGNORE INTO playlist_tracks(playlist_id,track_id,position) SELECT ?1,id,?2 FROM tracks WHERE id=?3", params![p.id,position as i64,id])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM playlists WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn delete_track(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM tracks WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn track_ids_setting(&self, key: &str) -> Vec<String> {
        self.conn
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |row| {
                row.get::<_, String>(0)
            })
            .ok()
            .and_then(|value| serde_json::from_str(&value).ok())
            .unwrap_or_default()
    }
    pub fn save_track_ids_setting(&self, key: &str, ids: &[String]) -> Result<()> {
        self.conn.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", rusqlite::params![key, serde_json::to_string(ids)?])?;
        Ok(())
    }
    pub fn playback(&self) -> PlaybackState {
        self.conn
            .query_row("SELECT value FROM settings WHERE key='playback'", [], |r| {
                r.get::<_, String>(0)
            })
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }
    pub fn save_playback(&self, state: &PlaybackState) -> Result<()> {
        self.conn.execute("INSERT INTO settings(key,value) VALUES('playback',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [serde_json::to_string(state)?])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn liked_ids_survive_reopening_and_corrupt_settings_are_ignored() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let paths = Paths::at(directory.path().to_path_buf())?;
        let db = Store::open(&paths)?;
        assert!(db.track_ids_setting("liked_track_ids").is_empty());
        db.save_track_ids_setting("liked_track_ids", &["a".into(), "b".into()])?;
        drop(db);
        let db = Store::open(&paths)?;
        assert_eq!(db.track_ids_setting("liked_track_ids"), vec!["a", "b"]);
        db.save_track_ids_setting("liked_track_ids", &["b".into()])?;
        assert_eq!(db.track_ids_setting("liked_track_ids"), vec!["b"]);
        db.conn.execute(
            "UPDATE settings SET value='invalid-json' WHERE key='liked_track_ids'",
            [],
        )?;
        assert!(db.track_ids_setting("liked_track_ids").is_empty());
        Ok(())
    }
    #[test]
    fn dedup_preserves_download_and_playlist_order() -> Result<()> {
        let d = tempfile::tempdir()?;
        let paths = Paths::at(d.path().to_path_buf())?;
        let mut db = Store::open(&paths)?;
        let mut t = Track {
            id: "a".into(),
            title: "A".into(),
            source_type: "youtube".into(),
            source_uri: "https://www.youtube.com/watch?v=abcdefghijk".into(),
            file_path: Some("existing.m4a".into()),
            ..Default::default()
        };
        db.upsert_track(&t)?;
        t.id = "other".into();
        t.file_path = None;
        assert_eq!(db.upsert_track(&t)?, "a");
        assert_eq!(db.tracks()?[0].file_path.as_deref(), Some("existing.m4a"));
        db.save_playlist(&Playlist {
            id: "p".into(),
            name: "Test".into(),
            track_ids: vec!["a".into(), "a".into(), "missing".into()],
        })?;
        assert_eq!(db.playlists()?[0].track_ids, vec!["a"]);
        db.delete_track("a")?;
        assert!(db.playlists()?[0].track_ids.is_empty());
        Ok(())
    }
}
