use crate::{model::Track, store::Paths};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    Url,
    blocking::Client,
    header::{HeaderMap, HeaderName, HeaderValue},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::io::AsRawHandle,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    },
};

struct ProcessJob(HANDLE);
impl ProcessJob {
    fn contain(child: &std::process::Child) -> Result<Self> {
        let job = Self(unsafe { CreateJobObjectW(None, windows::core::PCWSTR::null())? });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const _,
                std::mem::size_of_val(&limits) as u32,
            )?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle()))?;
        }
        Ok(job)
    }
}
impl Drop for ProcessJob {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Deserialize)]
struct ToolManifest {
    files: Vec<Tool>,
}
#[derive(Deserialize)]
struct Tool {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Resolved {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub uploader: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    pub url: String,
    #[serde(default)]
    pub http_headers: HashMap<String, String>,
    #[serde(default)]
    pub is_live: bool,
}

impl Resolved {
    pub fn track(&self, original: &str) -> Track {
        Track {
            id: uuid::Uuid::new_v4().to_string(),
            title: self.title.clone(),
            artist: self
                .artist
                .clone()
                .or_else(|| self.uploader.clone())
                .unwrap_or_default(),
            duration_ms: self
                .duration
                .map(|s| (s.max(0.0) * 1000.0) as u64)
                .unwrap_or(0),
            source_type: "youtube".into(),
            source_uri: original.into(),
            ..Default::default()
        }
    }
    pub fn headers(&self) -> Result<HeaderMap> {
        let mut map = HeaderMap::new();
        for (k, v) in &self.http_headers {
            map.insert(
                HeaderName::from_bytes(k.as_bytes())?,
                HeaderValue::from_str(v)?,
            );
        }
        Ok(map)
    }
}

pub fn canonical_url(input: &str) -> Result<String> {
    let url = Url::parse(input.trim()).context("Hãy nhập link YouTube đầy đủ")?;
    ensure!(
        matches!(url.scheme(), "https" | "http")
            && url.username().is_empty()
            && url.password().is_none(),
        "Link YouTube không hợp lệ"
    );
    let host = url.host_str().unwrap_or("");
    let id = match host {
        "youtu.be" => url
            .path_segments()
            .and_then(|mut p| p.next())
            .map(str::to_string),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            if url.path() == "/watch" {
                url.query_pairs()
                    .find(|(k, _)| k == "v")
                    .map(|(_, v)| v.into_owned())
            } else {
                let parts: Vec<_> = url
                    .path_segments()
                    .map(Iterator::collect)
                    .unwrap_or_default();
                if parts.len() == 2 && matches!(parts[0], "shorts" | "embed" | "live") {
                    Some(parts[1].to_string())
                } else {
                    None
                }
            }
        }
        _ => None,
    }
    .context("Chỉ hỗ trợ link một video YouTube")?;
    ensure!(
        id.len() == 11
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
        "ID video không hợp lệ"
    );
    Ok(format!("https://www.youtube.com/watch?v={id}"))
}

pub fn client() -> Result<Client> {
    static SHARED_CLIENT: OnceLock<Client> = OnceLock::new();
    if let Some(c) = SHARED_CLIENT.get() {
        return Ok(c.clone());
    }
    let c = Client::builder()
        .user_agent("MikuMusic/0.2 (+personal-player)")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(20))
        .build()?;
    let _ = SHARED_CLIENT.set(c.clone());
    Ok(c)
}

const STREAM_CACHE_TTL: Duration = Duration::from_secs(600);
const STREAM_CACHE_MAX: usize = 32;

fn tool_verify_cache() -> &'static Mutex<HashMap<PathBuf, (u64, SystemTime)>> {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (u64, SystemTime)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn stream_cache() -> &'static Mutex<HashMap<String, (Instant, Resolved)>> {
    static CACHE: OnceLock<Mutex<HashMap<String, (Instant, Resolved)>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn invalidate(input: &str) {
    if let Ok(url) = canonical_url(input)
        && let Ok(mut cache) = stream_cache().lock()
    {
        cache.remove(&url);
    }
}

fn tools() -> ToolManifest {
    serde_json::from_str(include_str!("../tools-manifest.json"))
        .expect("valid embedded tools manifest")
}

pub fn tools_size() -> u64 {
    tools().files.iter().map(|t| t.size).sum()
}

pub fn tools_ready(paths: &Paths) -> bool {
    tools().files.iter().all(|t| {
        paths
            .tools
            .join(&t.name)
            .metadata()
            .is_ok_and(|m| m.len() == t.size)
    })
}

pub fn install_tools(paths: &Paths, cancel: &AtomicBool, progress: impl Fn(String)) -> Result<()> {
    let client = client()?;
    for tool in tools().files {
        ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy");
        let destination = paths.tools.join(&tool.name);
        if destination.is_file() && verify_file(&destination, &tool.sha256).is_ok() {
            continue;
        }
        progress(format!(
            "Đang cài {} ({:.1} MiB)…",
            tool.name,
            tool.size as f64 / 1048576.0
        ));
        let mut response = client.get(&tool.url).send()?.error_for_status()?;
        let mut output = tempfile::NamedTempFile::new_in(&paths.tools)?;
        let mut hash = Sha256::new();
        let mut count = 0u64;
        let mut buffer = [0u8; 65536];
        loop {
            ensure!(!cancel.load(Ordering::Relaxed), "Đã hủy");
            let n = response.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            count += n as u64;
            ensure!(count <= tool.size, "Gói hỗ trợ có kích thước không đúng");
            hash.update(&buffer[..n]);
            output.write_all(&buffer[..n])?;
        }
        ensure!(
            count == tool.size && hex::encode(hash.finalize()) == tool.sha256,
            "Kiểm tra SHA-256 thất bại; không chạy tệp đã tải"
        );
        output.as_file().sync_all()?;
        output.persist(&destination).map_err(|e| e.error)?;
        if let Ok(mut cache) = tool_verify_cache().lock() {
            cache.remove(&destination);
        }
    }
    Ok(())
}

pub fn remove_tools(paths: &Paths) -> Result<()> {
    for tool in tools().files {
        let path = paths.tools.join(tool.name);
        if path.exists() {
            fs::remove_file(&path)?;
        }
        if let Ok(mut cache) = tool_verify_cache().lock() {
            cache.remove(&path);
        }
    }
    Ok(())
}

fn verify_file(path: &Path, expected: &str) -> Result<()> {
    let meta = fs::metadata(path)?;
    let stamp = (
        meta.len(),
        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
    );
    if let Ok(cache) = tool_verify_cache().lock()
        && cache.get(path) == Some(&stamp)
    {
        return Ok(());
    }
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut bytes = [0u8; 65536];
    loop {
        let n = file.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        hash.update(&bytes[..n]);
    }
    ensure!(
        hex::encode(hash.finalize()) == expected,
        "Bộ hỗ trợ đã thay đổi; hãy cài lại"
    );
    if let Ok(mut cache) = tool_verify_cache().lock() {
        cache.insert(path.to_path_buf(), stamp);
    }
    Ok(())
}

pub fn resolve(paths: &Paths, input: &str, cancel: &AtomicBool) -> Result<Resolved> {
    resolve_inner(paths, input, cancel, false)
}

pub fn resolve_fresh(paths: &Paths, input: &str, cancel: &AtomicBool) -> Result<Resolved> {
    resolve_inner(paths, input, cancel, true)
}

fn resolve_inner(paths: &Paths, input: &str, cancel: &AtomicBool, fresh: bool) -> Result<Resolved> {
    let original = canonical_url(input)?;
    if !fresh
        && let Ok(mut cache) = stream_cache().lock()
        && let Some((at, resolved)) = cache.get(&original)
    {
        if at.elapsed() < STREAM_CACHE_TTL {
            return Ok(resolved.clone());
        }
        cache.remove(&original);
    }
    ensure!(
        tools_ready(paths),
        "Chưa cài bộ hỗ trợ YouTube. Chọn ‘Cài YouTube’ trong ứng dụng."
    );
    // Validate executables once per session (re-hashing if size or mtime changes).
    for tool in tools().files {
        verify_file(&paths.tools.join(tool.name), &tool.sha256)?;
    }
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = Command::new(paths.tools.join("yt-dlp.exe"))
        .args([
            "--ignore-config",
            "--no-playlist",
            "--skip-download",
            "--dump-single-json",
            "--no-warnings",
            "--socket-timeout",
            "15",
            "--retries",
            "1",
            "--js-runtimes",
        ])
        .arg(format!("quickjs:{}", paths.tools.join("qjs.exe").display()))
        .args([
            "-f",
            "bestaudio[ext=m4a][abr<=160]/bestaudio[ext=m4a]",
            "--",
            &original,
        ])
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .creation_flags(0x08000000)
        .spawn()
        .context("Không khởi động được yt-dlp")?;
    // The one-file helper and its JS engine can create descendants. Closing this
    // job also terminates those descendants on timeout/cancel/early error.
    let _job = match ProcessJob::contain(&child) {
        Ok(job) => job,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error).context("Không tạo được nhóm tiến trình YouTube");
        }
    };
    let start = Instant::now();
    let status = loop {
        if cancel.load(Ordering::Relaxed) || start.elapsed() > Duration::from_secs(75) {
            let _ = child.kill();
            let _ = child.wait();
            bail!(if cancel.load(Ordering::Relaxed) {
                "Đã hủy"
            } else {
                "YouTube phản hồi quá lâu; thử lại sau"
            });
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        thread::sleep(Duration::from_millis(50));
    };
    ensure!(
        stdout.metadata()?.len() <= 8 * 1024 * 1024,
        "Phản hồi YouTube quá lớn"
    );
    if !status.success() {
        stderr.seek(SeekFrom::Start(0))?;
        let mut text = String::new();
        stderr.take(4096).read_to_string(&mut text)?;
        bail!("Không lấy được nguồn YouTube: {}", text.trim());
    }
    stdout.seek(SeekFrom::Start(0))?;
    let resolved: Resolved =
        serde_json::from_reader(stdout).context("Phản hồi YouTube không hợp lệ")?;
    ensure!(
        original.ends_with(&format!("v={}", resolved.id)),
        "YouTube trả về video khác với liên kết yêu cầu"
    );
    ensure!(!resolved.is_live, "Bản này chưa hỗ trợ livestream");
    let audio = Url::parse(&resolved.url)?;
    ensure!(audio.scheme() == "https", "Nguồn âm thanh phải dùng HTTPS");
    if let Ok(mut cache) = stream_cache().lock() {
        if cache.len() >= STREAM_CACHE_MAX
            && let Some(oldest) = cache
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(k, _)| k.clone())
        {
            cache.remove(&oldest);
        }
        cache.insert(original, (Instant::now(), resolved.clone()));
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Opt-in network metadata check; never downloads audio"]
    fn public_metadata_smoke() -> Result<()> {
        let url = std::env::var("MIKU_YOUTUBE_SMOKE_URL")
            .context("Set MIKU_YOUTUBE_SMOKE_URL to a public test video")?;
        let root = tempfile::tempdir()?;
        let paths = Paths::at(root.path().to_path_buf())?;
        install_tools(&paths, &AtomicBool::new(false), |msg| println!("{msg}"))?;
        let result = resolve(&paths, &url, &AtomicBool::new(false))?;
        ensure!(
            !result.title.is_empty() && result.duration.unwrap_or_default() > 0.0,
            "Missing metadata"
        );
        println!("Metadata resolved; audio was not requested.");
        Ok(())
    }
    #[test]
    fn normalizes_video_links_and_rejects_other_hosts() {
        for url in [
            "https://youtu.be/abcdefghijk?si=x",
            "https://music.youtube.com/watch?v=abcdefghijk&list=test",
            "https://www.youtube.com/shorts/abcdefghijk",
        ] {
            assert_eq!(
                canonical_url(url).unwrap(),
                "https://www.youtube.com/watch?v=abcdefghijk"
            );
        }
        for url in [
            "https://youtube.com.evil.test/watch?v=abcdefghijk",
            "https://youtube.com/playlist?list=test",
            "file:///a",
            "https://youtu.be/../x",
        ] {
            assert!(canonical_url(url).is_err());
        }
    }
}
