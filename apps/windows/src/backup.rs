use crate::{
    model::Manifest,
    store::{Paths, Store},
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path},
    sync::atomic::{AtomicBool, Ordering},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const MAX_MANIFEST: u64 = 8 * 1024 * 1024;
const MAX_MEDIA: u64 = 4 * 1024 * 1024 * 1024;
pub const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg"];

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn safe_media_path(name: &str) -> Result<&str> {
    ensure!(
        !name.contains('\\') && !name.contains(':') && !name.contains('\0'),
        "Đường dẫn sao lưu không hợp lệ"
    );
    let parts: Vec<_> = Path::new(name).components().collect();
    ensure!(
        parts.len() == 2
            && parts[0] == Component::Normal("media".as_ref())
            && matches!(parts[1], Component::Normal(_)),
        "Đường dẫn sao lưu phải nằm trong media/"
    );
    let file = name.strip_prefix("media/").context("Thiếu thư mục media")?;
    let ext = Path::new(file)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    ensure!(
        AUDIO_EXTENSIONS.contains(&ext),
        "Định dạng âm thanh không hỗ trợ: {ext}"
    );
    ensure!(
        valid_id(
            Path::new(file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
        ),
        "Tên tệp không hợp lệ"
    );
    Ok(file)
}

pub fn export(
    paths: &Paths,
    destination: &Path,
    include_media: bool,
    cancel: &AtomicBool,
) -> Result<()> {
    let db = Store::open(paths)?;
    let mut manifest = Manifest {
        version: 1,
        tracks: db.tracks()?,
        playlists: db.playlists()?,
    };
    let parent = destination.parent().context("Không có thư mục đích")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    {
        let mut zip = ZipWriter::new(temporary.as_file_mut());
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for t in &mut manifest.tracks {
            ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy thao tác");
            if include_media && t.check_offline_disk() {
                ensure!(valid_id(&t.id), "ID bài hát không hợp lệ");
                let file = Path::new(t.file_path.as_deref().unwrap());
                let ext = file
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("m4a")
                    .to_lowercase();
                let name = format!("media/{}.{ext}", t.id);
                safe_media_path(&name)?;
                ensure!(file != destination, "Không ghi bản sao lưu đè lên tệp nhạc");
                zip.start_file(&name, options)?;
                crate::io_util::copy(&mut File::open(file)?, &mut zip, cancel, MAX_MEDIA)?;
                t.media_path = Some(name);
            }
            if t.source_type == "local" {
                t.source_uri = format!("local:{}", t.id);
            }
        }
        zip.start_file(
            "manifest.json",
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        serde_json::to_writer(&mut zip, &manifest)?;
        zip.finish()?;
    }
    temporary.as_file_mut().flush()?;
    temporary.as_file().sync_all()?;
    temporary.persist(destination).map_err(|e| e.error)?;
    Ok(())
}

pub fn import(paths: &Paths, source: &Path, cancel: &AtomicBool) -> Result<usize> {
    ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy thao tác");
    let mut zip = ZipArchive::new(File::open(source)?)?;
    ensure!(zip.len() <= 100_001, "Bản sao lưu có quá nhiều tệp");
    let mut names = HashSet::new();
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        ensure!(
            names.insert(entry.name().to_string()),
            "Bản sao lưu có tên tệp trùng"
        );
        ensure!(
            entry.enclosed_name().is_some(),
            "Đường dẫn ZIP không an toàn"
        );
        ensure!(
            entry.unix_mode().is_none_or(|m| m & 0o170000 != 0o120000),
            "Không chấp nhận liên kết tượng trưng"
        );
        if !entry.is_dir() && entry.name() != "manifest.json" {
            safe_media_path(entry.name())?;
        }
    }
    let mut json = String::new();
    {
        let mut entry = zip
            .by_name("manifest.json")
            .context("Không tìm thấy manifest.json")?;
        ensure!(entry.size() <= MAX_MANIFEST, "Manifest quá lớn");
        entry
            .by_ref()
            .take(MAX_MANIFEST + 1)
            .read_to_string(&mut json)?;
        ensure!(json.len() as u64 <= MAX_MANIFEST, "Manifest quá lớn");
    }
    let mut manifest: Manifest = serde_json::from_str(&json).context("Manifest không hợp lệ")?;
    ensure!(manifest.version == 1, "Phiên bản sao lưu chưa được hỗ trợ");
    ensure!(
        manifest.tracks.len() <= 100_000 && manifest.playlists.len() <= 10_000,
        "Thư viện quá lớn"
    );
    let mut ids = HashSet::new();
    for t in &manifest.tracks {
        ensure!(
            valid_id(&t.id) && ids.insert(t.id.clone()),
            "ID bài hát không hợp lệ hoặc bị trùng"
        );
        ensure!(
            t.source_type == "local" || t.source_type == "youtube",
            "Nguồn nhạc không hợp lệ"
        );
        if t.source_type == "youtube" {
            crate::youtube::canonical_url(&t.source_uri)?;
        }
        if let Some(name) = &t.media_path {
            safe_media_path(name)?;
        }
    }
    let mut playlist_ids = HashSet::new();
    for p in &manifest.playlists {
        ensure!(
            valid_id(&p.id) && playlist_ids.insert(p.id.clone()) && !p.name.trim().is_empty(),
            "Playlist không hợp lệ"
        );
        ensure!(
            p.track_ids.iter().all(|id| ids.contains(id)),
            "Playlist tham chiếu bài không có trong manifest"
        );
    }
    let staging = tempfile::tempdir_in(&paths.root)?;
    let mut moved = Vec::new();
    let result = (|| -> Result<usize> {
        for t in &mut manifest.tracks {
            ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy thao tác");
            t.file_path = None;
            if let Some(name) = &t.media_path {
                let filename = safe_media_path(name)?;
                let mut entry = zip
                    .by_name(name)
                    .with_context(|| format!("Thiếu tệp {name}"))?;
                let size = entry.size();
                ensure!(
                    size > 0 && size <= MAX_MEDIA,
                    "Kích thước tệp nhạc không hợp lệ"
                );
                let staged = staging.path().join(filename);
                let mut output = File::create(&staged)?;
                let copied = crate::io_util::copy(&mut entry, &mut output, cancel, MAX_MEDIA)?;
                ensure!(copied == size, "Tệp âm thanh bị cắt hoặc sai kích thước");
                output.sync_all()?;
                drop(output);
                let ext = Path::new(filename).extension().unwrap().to_string_lossy();
                let destination = paths
                    .media
                    .join(format!("{}.{}", uuid::Uuid::new_v4(), ext));
                fs::rename(&staged, &destination)?;
                t.file_path = Some(destination.to_string_lossy().to_string());
                moved.push(destination);
            }
            t.media_path = None;
            if t.source_type == "local" {
                t.source_uri = format!("local:{}", t.id);
            }
        }
        let mut db = Store::open(paths)?;
        let before = db.tracks()?;
        ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy thao tác");
        db.conn.execute_batch("SAVEPOINT restore")?;
        let imported = (|| -> Result<()> {
            let mut mapping = HashMap::new();
            for t in &manifest.tracks {
                if let Some(existing) = before.iter().find(|old| old.id == t.id) {
                    ensure!(
                        existing.source_type == t.source_type
                            && (t.source_type == "local" || existing.source_uri == t.source_uri),
                        "ID bài hát thuộc một nguồn khác"
                    );
                }
                mapping.insert(t.id.clone(), db.upsert_track(t)?);
            }
            for p in &mut manifest.playlists {
                for id in &mut p.track_ids {
                    *id = mapping.get(id).context("Thiếu bài hát")?.clone();
                }
                db.save_playlist(p)?;
            }
            Ok(())
        })();
        match imported {
            Ok(()) => db.conn.execute_batch("RELEASE restore")?,
            Err(e) => {
                let _ = db
                    .conn
                    .execute_batch("ROLLBACK TO restore; RELEASE restore");
                bail!(e);
            }
        }
        if let Ok(after) = db.tracks() {
            let referenced: HashSet<_> = after.into_iter().filter_map(|t| t.file_path).collect();
            for old in before.into_iter().filter_map(|t| t.file_path) {
                let file = Path::new(&old);
                if !referenced.contains(&old) && file.parent() == Some(paths.media.as_path()) {
                    let _ = fs::remove_file(file);
                }
            }
        }
        Ok(manifest.tracks.len())
    })();
    if result.is_err() {
        for path in moved {
            let _ = fs::remove_file(path);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Playlist, Track};
    fn wave() -> Vec<u8> {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&16036u32.to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.resize(16044, 0);
        wav
    }
    #[test]
    fn shared_fixture_imports_in_declared_order() -> Result<()> {
        let root = tempfile::tempdir()?;
        let paths = Paths::at(root.path().join("data"))?;
        let archive = root.path().join("fixture.zip");
        let mut zip = ZipWriter::new(File::create(&archive)?);
        zip.start_file("manifest.json", SimpleFileOptions::default())?;
        zip.write_all(include_bytes!("../../../shared/fixtures/backup-v1.json"))?;
        zip.finish()?;
        assert_eq!(import(&paths, &archive, &AtomicBool::new(false))?, 2);
        let db = Store::open(&paths)?;
        assert_eq!(
            db.playlists()?[0].track_ids[0],
            "00000000-0000-4000-8000-000000000002"
        );
        assert!(db.tracks()?.iter().all(|t| !t.check_offline_disk()));
        Ok(())
    }
    #[test]
    fn media_roundtrip_and_reimport_do_not_accumulate_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        let a = Paths::at(root.path().join("a"))?;
        let b = Paths::at(root.path().join("b"))?;
        let source = root.path().join("silence.wav");
        fs::write(&source, wave())?;
        let track = crate::files::import_local(&a, &source, &AtomicBool::new(false))?;
        assert_eq!(Store::open(&a)?.tracks()?.len(), 1);
        crate::files::import_local(&a, &source, &AtomicBool::new(false))?;
        assert_eq!(fs::read_dir(&a.media)?.count(), 1);
        let full = root.path().join("full.zip");
        export(&a, &full, true, &AtomicBool::new(false))?;
        import(&b, &full, &AtomicBool::new(false))?;
        import(&b, &full, &AtomicBool::new(false))?;
        let restored = Store::open(&b)?.tracks()?.remove(0);
        assert_eq!(restored.id, track.id);
        assert_eq!(fs::read(restored.file_path.unwrap())?, wave());
        assert_eq!(fs::read_dir(&b.media)?.count(), 1);
        let metadata = root.path().join("metadata.zip");
        export(&a, &metadata, false, &AtomicBool::new(false))?;
        import(&b, &metadata, &AtomicBool::new(false))?;
        assert!(Store::open(&b)?.tracks()?[0].check_offline_disk());
        Ok(())
    }
    #[test]
    fn failed_restore_keeps_database_and_existing_media() -> Result<()> {
        let root = tempfile::tempdir()?;
        let paths = Paths::at(root.path().join("data"))?;
        let source = root.path().join("silence.wav");
        fs::write(&source, wave())?;
        let original = crate::files::import_local(&paths, &source, &AtomicBool::new(false))?;
        let mut changed = original.clone();
        changed.source_type = "youtube".into();
        changed.source_uri = "https://www.youtube.com/watch?v=abcdefghijk".into();
        changed.media_path = Some("media/test.wav".into());
        let manifest = Manifest {
            version: 1,
            tracks: vec![changed],
            playlists: vec![],
        };
        let file = root.path().join("bad.zip");
        let mut zip = ZipWriter::new(File::create(&file)?);
        zip.start_file("media/test.wav", SimpleFileOptions::default())?;
        zip.write_all(&wave())?;
        zip.start_file("manifest.json", SimpleFileOptions::default())?;
        serde_json::to_writer(&mut zip, &manifest)?;
        zip.finish()?;
        assert!(import(&paths, &file, &AtomicBool::new(false)).is_err());
        assert_eq!(Store::open(&paths)?.tracks()?[0], original);
        assert_eq!(fs::read_dir(&paths.media)?.count(), 1);
        assert!(import(&paths, &file, &AtomicBool::new(true)).is_err());
        Ok(())
    }
    #[test]
    fn rejects_traversal_and_platform_paths() {
        for name in [
            "../outside.mp3",
            "media/../../a.mp3",
            "C:/a.mp3",
            "media\\a.mp3",
            "media/x:y.mp3",
            "media/a.exe",
            "media/a/b.mp3",
        ] {
            assert!(safe_media_path(name).is_err(), "{name}");
        }
        assert!(safe_media_path("media/abc-123.m4a").is_ok());
    }
    #[test]
    fn cross_device_roundtrip_without_media_keeps_playlists() -> Result<()> {
        let a = tempfile::tempdir()?;
        let b = tempfile::tempdir()?;
        let pa = Paths::at(a.path().join("data"))?;
        let pb = Paths::at(b.path().join("data"))?;
        let mut db = Store::open(&pa)?;
        db.upsert_track(&Track {
            id: "track1".into(),
            title: "Bài thử".into(),
            source_type: "local".into(),
            source_uri: "C:/private/file.wav".into(),
            ..Default::default()
        })?;
        db.save_playlist(&Playlist {
            id: "p1".into(),
            name: "Playlist thử".into(),
            track_ids: vec!["track1".into()],
        })?;
        let archive = a.path().join("backup.zip");
        export(&pa, &archive, false, &AtomicBool::new(false))?;
        assert_eq!(import(&pb, &archive, &AtomicBool::new(false))?, 1);
        let other = Store::open(&pb)?;
        assert_eq!(other.tracks()?[0].source_uri, "local:track1");
        assert!(!other.tracks()?[0].check_offline_disk());
        assert_eq!(other.playlists()?[0].track_ids, vec!["track1"]);
        Ok(())
    }
}
