use crate::{
    backup::AUDIO_EXTENSIONS,
    model::Track,
    store::{Paths, Store},
    youtube,
};
use anyhow::{Context, Result, ensure};
use rodio::{Decoder, Source};
use std::{
    fs::{self, File},
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub fn import_local(paths: &Paths, source: &Path, cancel: &AtomicBool) -> Result<Track> {
    let extension = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    ensure!(
        AUDIO_EXTENSIONS.contains(&extension.as_str()),
        "Định dạng không hỗ trợ"
    );
    let original = source.canonicalize()?.to_string_lossy().to_string();
    let db = Store::open(paths)?;
    if let Some(existing) = db.find_track_by_source("local", &original)?
        && existing.check_offline_disk()
    {
        return Ok(existing);
    }
    let decoder = Decoder::try_from(BufReader::with_capacity(65536, File::open(source)?))
        .context("Tệp không phải âm thanh hỗ trợ")?;
    let duration = decoder
        .total_duration()
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    drop(decoder);
    let id = uuid::Uuid::new_v4().to_string();
    let destination = paths.media.join(format!("{id}.{extension}"));
    let mut temporary = tempfile::NamedTempFile::new_in(&paths.media)?;
    crate::io_util::copy(
        &mut File::open(source)?,
        &mut temporary,
        cancel,
        4 * 1024 * 1024 * 1024,
    )?;
    temporary.as_file().sync_all()?;
    temporary.persist(&destination).map_err(|e| e.error)?;
    let mut track = Track {
        id,
        title: source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string(),
        artist: String::new(),
        duration_ms: duration,
        source_type: "local".into(),
        source_uri: original,
        file_path: Some(destination.to_string_lossy().to_string()),
        media_path: None,
        is_offline: true,
    };
    match db.upsert_track(&track) {
        Ok(id) => track.id = id,
        Err(error) => {
            let _ = fs::remove_file(&destination);
            return Err(error);
        }
    }
    Ok(track)
}

pub fn relink(paths: &Paths, id: &str, source: &Path, cancel: &AtomicBool) -> Result<()> {
    let extension = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    ensure!(
        AUDIO_EXTENSIONS.contains(&extension.as_str()),
        "Định dạng không hỗ trợ"
    );
    drop(Decoder::try_from(BufReader::with_capacity(
        65536,
        File::open(source)?,
    ))?);
    let mut temporary = tempfile::NamedTempFile::new_in(&paths.media)?;
    crate::io_util::copy(
        &mut File::open(source)?,
        &mut temporary,
        cancel,
        4 * 1024 * 1024 * 1024,
    )?;
    let db = Store::open(paths)?;
    let previous = db
        .tracks()?
        .into_iter()
        .find(|t| t.id == id)
        .and_then(|t| t.file_path);
    let destination = paths
        .media
        .join(format!("{}.{}", uuid::Uuid::new_v4(), extension));
    temporary.as_file().sync_all()?;
    temporary.persist(&destination).map_err(|e| e.error)?;
    if let Err(e) = Store::open(paths)?.set_file(id, Some(&destination)) {
        let _ = fs::remove_file(&destination);
        return Err(e);
    }
    if let Some(previous) = previous {
        let old = Path::new(&previous);
        if old.parent() == Some(paths.media.as_path())
            && !db
                .tracks()?
                .iter()
                .any(|t| t.file_path.as_deref() == Some(&previous))
        {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

pub fn download(
    paths: &Paths,
    track: &Track,
    cancel: &AtomicBool,
    progress: impl Fn(u64, Option<u64>),
) -> Result<()> {
    ensure!(track.source_type == "youtube", "Bài này đã là tệp trên máy");
    let mut last_error = None;
    for _ in 0..2 {
        let attempt = (|| -> Result<()> {
            ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy tải");
            let source = youtube::resolve(paths, &track.source_uri, cancel)?;
            let mut response = youtube::client()?
                .get(&source.url)
                .headers(source.headers()?)
                .send()?
                .error_for_status()?;
            let expected = response.content_length();
            ensure!(
                expected.is_none_or(|n| n <= 4 * 1024 * 1024 * 1024),
                "Tệp vượt giới hạn 4 GiB"
            );
            let mut output = tempfile::Builder::new()
                .suffix(".part")
                .tempfile_in(&paths.media)?;
            let mut bytes = [0u8; 65536];
            let mut downloaded = 0u64;
            let mut last = Instant::now();
            loop {
                ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy tải");
                let n = response.read(&mut bytes)?;
                if n == 0 {
                    break;
                }
                downloaded += n as u64;
                ensure!(
                    downloaded <= 4 * 1024 * 1024 * 1024,
                    "Tệp vượt giới hạn 4 GiB"
                );
                output.write_all(&bytes[..n])?;
                if last.elapsed() > Duration::from_millis(300) {
                    progress(downloaded, expected);
                    last = Instant::now();
                }
            }
            ensure!(
                downloaded > 0 && expected.is_none_or(|n| n == downloaded),
                "Tệp tải chưa đầy đủ"
            );
            output.as_file().sync_all()?;
            drop(
                Decoder::try_from(BufReader::with_capacity(65536, output.reopen()?))
                    .context("Nguồn trả về tệp âm thanh không hợp lệ")?,
            );
            let destination = paths.media.join(format!("{}.m4a", uuid::Uuid::new_v4()));
            output.persist(&destination).map_err(|e| e.error)?;
            if let Err(e) = Store::open(paths)?.set_file(&track.id, Some(&destination)) {
                let _ = fs::remove_file(&destination);
                return Err(e);
            }
            progress(downloaded, Some(downloaded));
            Ok(())
        })();
        match attempt {
            Ok(()) => return Ok(()),
            Err(e) => {
                if cancel.load(Ordering::Relaxed) {
                    return Err(e);
                }
                last_error = Some(e);
            }
        }
    }
    Err(last_error.unwrap())
}

pub fn remove_offline(paths: &Paths, track: &Track) -> Result<()> {
    if let Some(file) = &track.file_path {
        let path = PathBuf::from(file);
        let base = paths.media.canonicalize()?;
        if path.is_file() {
            ensure!(
                path.canonicalize()?.starts_with(&base),
                "Chỉ xóa tệp được app quản lý"
            );
            fs::remove_file(&path)?;
        }
    }
    Store::open(paths)?.set_file(&track.id, None)?;
    Ok(())
}
