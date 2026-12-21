//! Explicitly granted media operations. Never accept shell arguments or file paths from a webview.
use crate::error::{AppError, AppResult};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, LazyLock, Mutex,
};
use std::time::Duration;
use tauri_plugin_dialog::DialogExt;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

type Flag = Arc<AtomicBool>;
static JOBS: LazyLock<Mutex<HashMap<String, Flag>>> = LazyLock::new(Default::default);
struct Job(String, Flag);
fn error(code: &str) -> AppError {
    AppError::new(code, code)
}
impl Job {
    fn acquire(label: &str) -> AppResult<Self> {
        if !label.starts_with("ext-") {
            return Err(error("MEDIA_DENIED"));
        }
        let mut jobs = JOBS.lock().map_err(|_| error("MEDIA_BUSY"))?;
        if jobs.len() >= 2 || jobs.contains_key(label) {
            return Err(error("MEDIA_BUSY"));
        }
        let flag = Arc::new(AtomicBool::new(false));
        jobs.insert(label.to_owned(), flag.clone());
        Ok(Self(label.to_owned(), flag))
    }
    fn check(&self) -> AppResult<()> {
        if self.1.load(Ordering::Acquire) {
            return Err(error("MEDIA_CANCELLED"));
        }
        Ok(())
    }
    async fn execute(&self, mut cmd: Command, input: Option<&str>) -> AppResult<()> {
        self.check()?;
        let mut child = cmd
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| error("MEDIA_TOOL"))?;
        if let Some(text) = input {
            let mut pipe = child.stdin.take().ok_or_else(|| error("MEDIA_FAILED"))?;
            pipe.write_all(text.as_bytes())
                .await
                .map_err(|_| error("MEDIA_FAILED"))?;
        }
        let deadline = tokio::time::sleep(Duration::from_secs(7200));
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                result=child.wait()=>return match result{
                    Ok(status) if status.success()=>Ok(()),
                    _=>Err(error("MEDIA_FAILED"))
                },
                _=&mut deadline=>{let _=child.kill().await;return Err(error("MEDIA_TIMEOUT"));},
                _=tokio::time::sleep(Duration::from_millis(200))=>{
                    if self.check().is_err(){let _=child.kill().await;return Err(error("MEDIA_CANCELLED"));}
                }
            }
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        if let Ok(mut jobs) = JOBS.lock() {
            jobs.remove(&self.0);
        }
    }
}

#[tauri::command]
pub fn media_cancel(webview: tauri::Webview) -> AppResult<()> {
    if let Some(flag) = JOBS
        .lock()
        .map_err(|_| error("MEDIA_BUSY"))?
        .get(webview.label())
    {
        flag.store(true, Ordering::Release);
    }
    Ok(())
}

fn program(name: &str) -> AppResult<PathBuf> {
    if name == "ffmpeg" || name == "whisper-cli" {
        return crate::extension_host::runtime::tool(if name == "ffmpeg" {
            "ffmpeg"
        } else {
            "whisper"
        });
    }
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut dirs = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.to_owned());
        }
    }
    if cfg!(target_os = "windows") {
        if let Some(root) = std::env::var_os("ProgramFiles") {
            dirs.push(PathBuf::from(root).join("Bench").join("tools"));
        }
    } else {
        dirs.extend([
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/usr/local/bin"),
            PathBuf::from("/usr/bin"),
        ]);
    }
    dirs.into_iter()
        .map(|dir| dir.join(&file))
        .find(|p| p.is_file())
        .ok_or_else(|| error("MEDIA_TOOL"))
}

fn source(raw: &str) -> AppResult<&'static str> {
    let bad = || error("MEDIA_LINK");
    if raw.len() > 8192
        || raw
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return Err(bad());
    }
    let url = url::Url::parse(raw).map_err(|_| bad())?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(bad());
    }
    let host = url.host_str().ok_or_else(bad)?;
    let matches = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    if matches("douyin.com") || matches("iesdouyin.com") {
        Ok("douyin")
    } else if matches("bilibili.com") || host == "b23.tv" {
        Ok("bili")
    } else if host == "channels.weixin.qq.com" {
        Ok("channels")
    } else {
        Err(bad())
    }
}

fn folder(webview: &tauri::Webview) -> AppResult<PathBuf> {
    let path = webview
        .dialog()
        .file()
        .blocking_pick_folder()
        .ok_or_else(|| error("MEDIA_CANCELLED"))?
        .into_path()
        .map_err(|_| error("MEDIA_IO"))?;
    if !path.is_dir() {
        return Err(error("MEDIA_IO"));
    }
    let target = path.join(format!("Bench-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir(&target).map_err(|_| error("MEDIA_IO"))?;
    Ok(target)
}
fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

async fn download(job: &Job, dir: &Path, link: &str, quality: &str) -> AppResult<()> {
    let provider = source(link)?;
    if cfg!(target_os = "macos") && provider != "bili" {
        let mut cmd = Command::new(program("bench-media")?);
        cmd.arg(dir).arg(quality);
        return job.execute(cmd, Some(link)).await;
    }
    if provider == "channels" {
        return Err(error("MEDIA_PLATFORM"));
    }
    let mut cmd = Command::new(crate::extension_host::runtime::tool("python")?);
    cmd.args([
        "-I",
        "-B",
        "-c",
        "import sys;sys.path.insert(0,sys.argv.pop(1));import yt_dlp;yt_dlp.main()",
    ])
    .arg(crate::extension_host::runtime::library("yt-dlp")?);
    let ffmpeg = program("ffmpeg")?;
    cmd.current_dir(dir)
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--no-overwrites",
            "--no-cache-dir",
            "--no-progress",
            "--playlist-end",
            "1",
            "--max-filesize",
            "4G",
            "--socket-timeout",
            "25",
            "--retries",
            "1",
            "--ffmpeg-location",
        ])
        .arg(ffmpeg)
        .args([
            "--restrict-filenames",
            "--merge-output-format",
            "mp4",
            "-o",
            "video.%(ext)s",
            "-f",
            if quality == "compact" {
                "bv*[height<=720]+ba/b[height<=720]/worst"
            } else {
                "bv*+ba/b"
            },
            "--",
            link,
        ]);
    job.execute(cmd, None).await
}

#[tauri::command]
pub async fn media_download(
    webview: tauri::Webview,
    links: Vec<String>,
    quality: String,
) -> AppResult<Vec<String>> {
    if links.is_empty() || links.len() > 30 || !matches!(quality.as_str(), "best" | "compact") {
        return Err(error("MEDIA_LINK"));
    }
    for link in &links {
        source(link)?;
    }
    let job = Job::acquire(webview.label())?;
    let root = folder(&webview)?;
    let mut results = Vec::new();
    for (i, link) in links.iter().enumerate() {
        job.check()?;
        let dir = root.join(format!("{:02}", i + 1));
        std::fs::create_dir(&dir).map_err(|_| error("MEDIA_IO"))?;
        match download(&job, &dir, link, &quality).await {
            Ok(()) => {
                let saved = std::fs::read_dir(&dir)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|item| {
                        let path = item.path();
                        matches!(
                            path.extension().and_then(|e| e.to_str()),
                            Some("mp4" | "webm" | "mkv" | "flv" | "mov")
                        ) && path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0)
                    });
                results.push(if saved {
                    format!("{}/{:02}", filename(&root), i + 1)
                } else {
                    "MEDIA_FAILED".to_owned()
                });
            }
            Err(err) => {
                job.check()?;
                results.push(err.code);
            }
        }
    }
    Ok(results)
}

fn pick(webview: &tauri::Webview, extensions: &[&str]) -> AppResult<PathBuf> {
    let path = webview
        .dialog()
        .file()
        .add_filter("Bench", extensions)
        .blocking_pick_file()
        .ok_or_else(|| error("MEDIA_CANCELLED"))?
        .into_path()
        .map_err(|_| error("MEDIA_IO"))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !extensions.contains(&ext.as_str()) || !path.is_file() {
        return Err(error("MEDIA_IO"));
    }
    Ok(path)
}

async fn transcribe(
    job: &Job,
    input: &Path,
    weights: &Path,
    dir: &Path,
    language: &str,
) -> AppResult<()> {
    let ffmpeg = program("ffmpeg")?;
    let whisper = program("whisper-cli")?;
    let mut decode = Command::new(ffmpeg);
    decode
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-i",
        ])
        .arg(input)
        .args(["-vn", "-ar", "16000", "-ac", "1", "-f", "wav", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut decoder = decode.spawn().map_err(|_| error("MEDIA_TOOL"))?;
    let pipe: Stdio = decoder
        .stdout
        .take()
        .ok_or_else(|| error("MEDIA_FAILED"))?
        .try_into()
        .map_err(|_| error("MEDIA_FAILED"))?;
    let mut cmd = Command::new(whisper);
    cmd.current_dir(dir)
        .arg("-m")
        .arg(weights)
        .args([
            "-f",
            "-",
            "-l",
            language,
            "-otxt",
            "-oj",
            "-of",
            "transcript",
        ])
        .stdin(pipe)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut worker = cmd.spawn().map_err(|_| error("MEDIA_TOOL"))?;
    let start = std::time::Instant::now();
    loop {
        job.check()?;
        if start.elapsed() > Duration::from_secs(7200) {
            return Err(error("MEDIA_TIMEOUT"));
        }
        if let Some(status) = worker.try_wait().map_err(|_| error("MEDIA_FAILED"))? {
            if !status.success() || !decoder.wait().await.is_ok_and(|s| s.success()) {
                return Err(error("MEDIA_FAILED"));
            }
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let text =
        std::fs::read_to_string(dir.join("transcript.txt")).map_err(|_| error("MEDIA_IO"))?;
    if text.trim().is_empty() {
        return Err(error("MEDIA_EMPTY"));
    }
    let heading = if language == "zh" {
        "# 视频文稿\n\n> 机器转写，未经校对。"
    } else {
        "# Transcript\n\n> Automatic transcription, unverified."
    };
    std::fs::write(dir.join("transcript.md"), format!("{heading}\n\n{text}\n"))
        .map_err(|_| error("MEDIA_IO"))
}

#[tauri::command]
pub async fn media_transcribe(webview: tauri::Webview, language: String) -> AppResult<String> {
    if !matches!(language.as_str(), "zh" | "en" | "auto") {
        return Err(error("MEDIA_LANGUAGE"));
    }
    let job = Job::acquire(webview.label())?;
    let input = pick(
        &webview,
        &[
            "wav", "m4a", "mp3", "mp4", "mov", "mkv", "aac", "flac", "webm", "aiff",
        ],
    )?;
    let weights = match std::env::var_os("BENCH_WHISPER_MODEL")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
    {
        Some(path) => path,
        None => crate::extension_host::runtime::tool("whisper-tiny")?,
    };
    let dir = folder(&webview)?;
    transcribe(&job, &input, &weights, &dir, &language).await?;
    Ok(filename(&dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowed_sources() {
        for u in [
            "https://b23.tv/123",
            "https://v.douyin.com/ab",
            "https://channels.weixin.qq.com/a",
        ] {
            assert!(source(u).is_ok());
        }
        for u in [
            "file:///tmp/x",
            "https://qq.com",
            "https://evilbilibili.com",
            "https://b23.tv:90/a",
            "https://a@douyin.com",
            "https://b23.tv.evil.com/",
        ] {
            assert!(source(u).is_err());
        }
    }
    #[test]
    fn isolated_jobs() {
        let job = Job::acquire("ext-test").unwrap();
        assert!(Job::acquire("ext-test").is_err());
        job.1.store(true, Ordering::Release);
        assert!(job.check().is_err());
        drop(job);
        assert!(Job::acquire("ext-test").is_ok());
    }
    #[tokio::test]
    #[ignore = "requires local sample and model"]
    async fn sample_to_markdown() {
        let sample = PathBuf::from(std::env::var_os("BENCH_TEST_AUDIO").unwrap());
        let weights = PathBuf::from(std::env::var_os("BENCH_WHISPER_MODEL").unwrap());
        let dir = sample.parent().unwrap();
        let job = Job::acquire("ext-sample").unwrap();
        transcribe(&job, &sample, &weights, dir, "zh")
            .await
            .unwrap();
        assert!(std::fs::read_to_string(dir.join("transcript.md"))
            .unwrap()
            .contains("音频测试"));
    }
}
