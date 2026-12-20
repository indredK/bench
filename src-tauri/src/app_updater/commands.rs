use super::state::{CheckTicket, InFlightCheckResult, UpdaterCache};
use super::types::{
    AppUpdateDownloadEvent, AppUpdateInfo, AppUpdateInstallResult, APP_UPDATER_DOWNLOAD_EVENT,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_updater::{Update, Updater, UpdaterExt};

use crate::error::{AppError, AppResult};

/// 下载进度事件的最小间隔。
const PROGRESS_EMIT_INTERVAL: Duration = Duration::from_millis(80);
const GITHUB_RELEASES_API_URL: &str = "https://api.github.com/repos/indredK/bench/releases/latest";
const GITHUB_API_VERSION: &str = "2022-11-28";
const UPDATER_USER_AGENT: &str = "Bench-Updater";

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    #[serde(default)]
    assets: Vec<GitHubReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubReleaseAsset {
    name: String,
    url: String,
}

fn percent_decode_segment(value: &str) -> String {
    let mut bytes = Vec::with_capacity(value.len());
    let mut iter = value.as_bytes().iter().copied();
    while let Some(byte) = iter.next() {
        if byte == b'%' {
            let high = iter.next();
            let low = iter.next();
            if let (Some(h), Some(l)) = (high, low) {
                let hex = |b: u8| match b {
                    b'0'..=b'9' => Some(b - b'0'),
                    b'a'..=b'f' => Some(b - b'a' + 10),
                    b'A'..=b'F' => Some(b - b'A' + 10),
                    _ => None,
                };
                if let (Some(hv), Some(lv)) = (hex(h), hex(l)) {
                    bytes.push((hv << 4) | lv);
                    continue;
                }
                bytes.push(b'%');
                bytes.push(h);
                bytes.push(l);
                continue;
            }
            bytes.push(b'%');
            if let Some(h) = high {
                bytes.push(h);
            }
            if let Some(l) = low {
                bytes.push(l);
            }
            continue;
        }
        bytes.push(byte);
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// 将 `latest.json` 中指向公开下载页的 `platforms.<target>.url` 重写为 GitHub API 资产地址，
/// 使 `tauri-plugin-updater` 携带 `Authorization: Bearer <PAT>` 与 `Accept: application/octet-stream`
/// 可直接从私有仓库拉取更新包并走原生 minisign 签名校验。
fn rewrite_manifest_asset_urls(
    manifest: &mut serde_json::Value,
    assets: &[GitHubReleaseAsset],
) -> Result<(), String> {
    let asset_map: HashMap<&str, &str> = assets
        .iter()
        .map(|asset| (asset.name.as_str(), asset.url.as_str()))
        .collect();

    let platforms = manifest
        .get_mut("platforms")
        .and_then(|value| value.as_object_mut())
        .ok_or_else(|| "release manifest missing platforms object".to_string())?;

    for (platform, entry) in platforms.iter_mut() {
        let Some(entry_obj) = entry.as_object_mut() else {
            return Err("invalid release manifest platform".into());
        };
        let Some(raw_url) = entry_obj
            .get("url")
            .and_then(|value| value.as_str())
            .map(str::to_owned)
        else {
            return Err("invalid release manifest platform".into());
        };
        let parsed = url::Url::parse(&raw_url)
            .map_err(|error| format!("invalid release asset url for {platform}: {error}"))?;
        let file_name = parsed
            .path_segments()
            .and_then(|mut segments| segments.next_back())
            .map(percent_decode_segment)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("release asset url missing file name for {platform}"))?;

        let api_url = asset_map
            .get(file_name.as_str())
            .ok_or("manifest asset not found")?;
        if !api_url.starts_with("https://api.github.com/repos/indredK/bench/releases/assets/") {
            return Err("invalid manifest asset origin".into());
        }
        entry_obj.insert(
            "url".to_string(),
            serde_json::Value::String((*api_url).to_string()),
        );
    }

    Ok(())
}

async fn fetch_private_github_manifest(token: &str) -> Result<serde_json::Value, String> {
    let client = reqwest::Client::builder()
        .user_agent(UPDATER_USER_AGENT)
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| format!("network client init failed: {error}"))?;

    let releases_resp = client
        .get(GITHUB_RELEASES_API_URL)
        .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", GITHUB_API_VERSION)
        .send()
        .await
        .map_err(|error| format!("network request failed: {error}"))?;

    let status = releases_resp.status();
    if !status.is_success() {
        return Err(format!("HTTP status {}", status.as_u16()));
    }

    let release: GitHubRelease = releases_resp
        .json()
        .await
        .map_err(|error| format!("release metadata deserialize failed: {error}"))?;

    let latest_asset = release
        .assets
        .iter()
        .find(|asset| asset.name == "latest.json")
        .ok_or_else(|| "release manifest not found (404)".to_string())?;

    let manifest_resp = client
        .get(&latest_asset.url)
        .header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"))
        .header(reqwest::header::ACCEPT, "application/octet-stream")
        .header("X-GitHub-Api-Version", GITHUB_API_VERSION)
        .send()
        .await
        .map_err(|error| format!("network request failed: {error}"))?;

    let manifest_status = manifest_resp.status();
    if !manifest_status.is_success() {
        return Err(format!("HTTP status {}", manifest_status.as_u16()));
    }

    let mut manifest: serde_json::Value = manifest_resp
        .json()
        .await
        .map_err(|error| format!("release json deserialize failed: {error}"))?;

    rewrite_manifest_asset_urls(&mut manifest, &release.assets)?;
    Ok(manifest)
}

async fn check_update_with_optional_pat<R: Runtime>(
    app: &AppHandle<R>,
    operation: UpdaterOperation,
) -> AppResult<Option<Update>> {
    let saved_pat = crate::extension_host::private_vault::read_update_pat(app)
        .await
        .ok()
        .flatten();

    if let Some(token) = saved_pat {
        let manifest = match fetch_private_github_manifest(token.as_str()).await {
            Ok(manifest) => manifest,
            Err(error) => {
                // A stale PAT must not disable public releases.
                return app
                    .updater()
                    .map_err(|e| updater_error(operation, e))?
                    .check()
                    .await
                    .map_err(|_| updater_error(operation, error));
            }
        };
        let updater: Updater = app
            .updater_builder()
            .header("Authorization", format!("Bearer {}", token.as_str()))
            .map_err(|error| updater_error(operation, error))?
            .header("Accept", "application/octet-stream")
            .map_err(|error| updater_error(operation, error))?
            .header("X-GitHub-Api-Version", GITHUB_API_VERSION)
            .map_err(|error| updater_error(operation, error))?
            .build()
            .map_err(|error| updater_error(operation, error))?;
        return updater
            .restore_update(manifest)
            .map_err(|error| updater_error(operation, error));
    }

    let updater: Updater = app
        .updater()
        .map_err(|error| updater_error(operation, error))?;
    updater
        .check()
        .await
        .map_err(|error| updater_error(operation, error))
}

#[derive(Clone, Copy)]
enum UpdaterOperation {
    Check,
    Install,
}

fn updater_error(operation: UpdaterOperation, error: impl std::fmt::Display) -> AppError {
    let raw = error.to_string();
    let message = raw.to_ascii_lowercase();
    let code = if matches!(message.as_str(), "http status 401" | "http status 403") {
        "UPDATER_ACCESS_FAILED"
    } else if message.contains("429")
        || message.contains("rate limit")
        || message.contains("too many requests")
    {
        "UPDATER_RATE_LIMITED"
    } else if message.contains("platforms` object")
        || message.contains("platforms object")
        || message.contains("platform not found")
        || message.contains("missing required updater platforms")
    {
        "UPDATER_PLATFORM_MISSING"
    } else if message.contains("404") || message.contains("not found") {
        "UPDATER_MANIFEST_NOT_FOUND"
    } else if message.contains("release json")
        || message.contains("release metadata")
        || message.contains("deserialize")
        || message.contains("invalid release")
        || message.contains("manifest")
        || message.contains("json")
    {
        "UPDATER_MANIFEST_INVALID"
    } else if message.contains("signature")
        || message.contains("minisign")
        || message.contains("public key")
    {
        "UPDATER_SIGNATURE_INVALID"
    } else if message.contains("no space")
        || message.contains("disk full")
        || message.contains("os error 28")
    {
        "UPDATER_DISK_FULL"
    } else if message.contains("permission denied")
        || message.contains("access is denied")
        || message.contains("operation not permitted")
        || message.contains("os error 13")
    {
        "UPDATER_PERMISSION_DENIED"
    } else if message.contains("network")
        || message.contains("offline")
        || message.contains("dns")
        || message.contains("timed out")
        || message.contains("timeout")
        || message.contains("connection")
        || message.contains("request for url")
        || message.contains("tls")
    {
        "UPDATER_NETWORK_UNAVAILABLE"
    } else {
        match operation {
            UpdaterOperation::Check => "UPDATER_CHECK_FAILED",
            UpdaterOperation::Install => "UPDATER_INSTALL_FAILED",
        }
    };
    let public_message = match operation {
        UpdaterOperation::Check => "Unable to check for updates",
        UpdaterOperation::Install => "Unable to download or install the update",
    };
    AppError::new(code, public_message)
}

#[tauri::command]
pub async fn check_for_app_update<R: Runtime>(
    app: AppHandle<R>,
    cache: tauri::State<'_, UpdaterCache>,
) -> AppResult<AppUpdateInfo> {
    let current_version = app.package_info().version.to_string();

    match cache.begin_check() {
        CheckTicket::Leader(leader) => {
            let check_result: AppResult<Option<Update>> =
                check_update_with_optional_pat(&app, UpdaterOperation::Check).await;

            let info_for_caller: AppUpdateInfo;
            let in_flight_payload: InFlightCheckResult;
            let return_value: AppResult<AppUpdateInfo>;

            match &check_result {
                Ok(Some(update)) => {
                    info_for_caller = AppUpdateInfo {
                        available: true,
                        current_version: current_version.clone(),
                        version: Some(update.version.to_string()),
                        date: update.date.map(|value| value.to_string()),
                        body: update.body.clone(),
                    };
                    in_flight_payload = InFlightCheckResult {
                        available: true,
                        version: info_for_caller.version.clone(),
                        date: info_for_caller.date.clone(),
                        body: info_for_caller.body.clone(),
                        error: None,
                    };
                    return_value = Ok(info_for_caller.clone());
                }
                Ok(None) => {
                    info_for_caller = AppUpdateInfo {
                        available: false,
                        current_version: current_version.clone(),
                        version: None,
                        date: None,
                        body: None,
                    };
                    in_flight_payload = InFlightCheckResult {
                        available: false,
                        version: None,
                        date: None,
                        body: None,
                        error: None,
                    };
                    return_value = Ok(info_for_caller.clone());
                }
                Err(error) => {
                    in_flight_payload = InFlightCheckResult {
                        available: false,
                        version: None,
                        date: None,
                        body: None,
                        error: Some(error.clone()),
                    };
                    return_value = Err(error.clone());
                }
            }

            match check_result {
                Ok(opt) => cache.store(opt),
                Err(_) => cache.store(None),
            }

            cache.finish_check(leader, in_flight_payload);
            return_value
        }
        CheckTicket::Follower(mut rx) => {
            if rx.changed().await.is_err() {
                let update = check_update_with_optional_pat(&app, UpdaterOperation::Check).await?;
                return Ok(match update {
                    Some(u) => AppUpdateInfo {
                        available: true,
                        current_version,
                        version: Some(u.version.to_string()),
                        date: u.date.map(|v| v.to_string()),
                        body: u.body.clone(),
                    },
                    None => AppUpdateInfo {
                        available: false,
                        current_version,
                        version: None,
                        date: None,
                        body: None,
                    },
                });
            }
            let snapshot = rx.borrow().clone();
            match snapshot {
                Some(result) => {
                    if let Some(error) = result.error {
                        Err(error)
                    } else {
                        Ok(AppUpdateInfo {
                            available: result.available,
                            current_version,
                            version: result.version,
                            date: result.date,
                            body: result.body,
                        })
                    }
                }
                None => Err(AppError::internal(
                    "update check finished without publishing a result",
                )),
            }
        }
    }
}

#[tauri::command]
pub async fn download_and_install_app_update<R: Runtime>(
    app: AppHandle<R>,
    cache: tauri::State<'_, UpdaterCache>,
) -> AppResult<AppUpdateInstallResult> {
    let update: Update = match cache.take() {
        Some(update) => update,
        None => check_update_with_optional_pat(&app, UpdaterOperation::Install)
            .await?
            .ok_or_else(|| {
                AppError::new(
                    "UPDATER_UPDATE_NOT_AVAILABLE",
                    "No update is currently available",
                )
            })?,
    };

    let progress_handle: AppHandle<R> = app.clone();
    let finished_handle: AppHandle<R> = app.clone();
    let mut download_started = false;
    let mut downloaded_bytes: u64 = 0;
    let mut last_emit: Option<std::time::Instant> = None;
    let cancel_signal = cache.cancel_signal();

    let outcome = {
        let mut install_future = Box::pin(Update::download_and_install(
            &update,
            move |chunk_length: usize, content_length: Option<u64>| {
                if !download_started {
                    download_started = true;
                    downloaded_bytes = 0;
                    let _ = progress_handle.emit(
                        APP_UPDATER_DOWNLOAD_EVENT,
                        AppUpdateDownloadEvent::Started { content_length },
                    );
                }

                let raw = downloaded_bytes.saturating_add(chunk_length as u64);
                downloaded_bytes = match content_length {
                    Some(total) => raw.min(total),
                    None => raw,
                };

                // 每个网络块都 emit 会在快网络下每秒上千条 IPC，拖慢渲染；
                // 节流到 ~12 次/秒，但下载完成（达到总长度）那一条必发，保证进度条走到 100%。
                let finished_chunk = content_length.is_some_and(|total| downloaded_bytes >= total);
                let due = last_emit.is_none_or(|at| at.elapsed() >= PROGRESS_EMIT_INTERVAL);
                if !(due || finished_chunk) {
                    return;
                }
                last_emit = Some(std::time::Instant::now());
                let _ = progress_handle.emit(
                    APP_UPDATER_DOWNLOAD_EVENT,
                    AppUpdateDownloadEvent::Progress {
                        chunk_length,
                        downloaded_bytes,
                        content_length,
                    },
                );
            },
            move || {
                let _ = finished_handle
                    .emit(APP_UPDATER_DOWNLOAD_EVENT, AppUpdateDownloadEvent::Finished);
            },
        ));

        tokio::select! {
            biased;
            _ = cancel_signal.notified() => DownloadOutcome::Cancelled,
            install_result = install_future.as_mut() => match install_result {
                Ok(()) => DownloadOutcome::Success,
                Err(error) => {
                    DownloadOutcome::Failed(updater_error(UpdaterOperation::Install, &error))
                }
            },
        }
    };

    match outcome {
        DownloadOutcome::Success => Ok(AppUpdateInstallResult {
            installed: true,
            requires_restart: true,
        }),
        DownloadOutcome::Cancelled => {
            let _ = app.emit(
                APP_UPDATER_DOWNLOAD_EVENT,
                AppUpdateDownloadEvent::Cancelled,
            );
            cache.store(Some(update));
            Err(AppError::new(
                "UPDATER_CANCELLED",
                "Update download was cancelled",
            ))
        }
        DownloadOutcome::Failed(error) => {
            let _ = app.emit(
                APP_UPDATER_DOWNLOAD_EVENT,
                AppUpdateDownloadEvent::Failed {
                    error: error.message.clone(),
                },
            );
            cache.store(Some(update));
            Err(error)
        }
    }
}

enum DownloadOutcome {
    Success,
    Cancelled,
    Failed(AppError),
}

#[tauri::command]
pub fn cancel_app_update_download(cache: tauri::State<'_, UpdaterCache>) {
    cache.signal_cancel();
}

#[tauri::command]
pub fn restart_after_update<R: Runtime>(app: AppHandle<R>) {
    app.request_restart();
}

#[tauri::command]
pub fn get_current_app_version<R: Runtime>(app: AppHandle<R>) -> String {
    app.package_info().version.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_manifest_and_platform_failures() {
        assert_eq!(
            updater_error(
                UpdaterOperation::Check,
                "failed to deserialize release JSON"
            )
            .code,
            "UPDATER_MANIFEST_INVALID"
        );
        assert_eq!(
            updater_error(
                UpdaterOperation::Check,
                "target was not found in the response `platforms` object"
            )
            .code,
            "UPDATER_PLATFORM_MISSING"
        );
        assert_eq!(
            updater_error(UpdaterOperation::Check, "HTTP status 404").code,
            "UPDATER_MANIFEST_NOT_FOUND"
        );
    }

    #[test]
    fn classifies_network_signature_disk_and_permission_failures() {
        assert_eq!(
            updater_error(UpdaterOperation::Check, "network is offline").code,
            "UPDATER_NETWORK_UNAVAILABLE"
        );
        assert_eq!(
            updater_error(UpdaterOperation::Install, "minisign verification failed").code,
            "UPDATER_SIGNATURE_INVALID"
        );
        assert_eq!(
            updater_error(
                UpdaterOperation::Install,
                "No space left on device (os error 28)"
            )
            .code,
            "UPDATER_DISK_FULL"
        );
        assert_eq!(
            updater_error(UpdaterOperation::Install, "Permission denied (os error 13)").code,
            "UPDATER_PERMISSION_DENIED"
        );
    }

    #[test]
    fn does_not_expose_raw_updater_details() {
        let error = updater_error(
            UpdaterOperation::Check,
            "request failed for https://example.invalid/latest.json?token=secret",
        );
        assert!(!error.message.contains("secret"));
        assert!(!error.message.contains("https://"));
    }

    #[test]
    fn private_updates_fail_closed_for_unmatched_assets() {
        let mut manifest = serde_json::json!({"platforms":{"darwin-aarch64":{"url":"https://example.org/other.tar.gz"}}});
        assert!(rewrite_manifest_asset_urls(&mut manifest, &[]).is_err());
        assert_eq!(
            updater_error(UpdaterOperation::Check, "HTTP status 401").code,
            "UPDATER_ACCESS_FAILED"
        );
    }

    #[test]
    fn rewrites_manifest_urls_to_github_api_asset_urls() {
        let mut manifest = serde_json::json!({
            "version": "1.45.0",
            "platforms": {
                "darwin-aarch64": {
                    "signature": "sig",
                    "url": "https://github.com/indredK/bench/releases/download/v1.45.0/darwin-aarch64-Bench.app.tar.gz"
                }
            }
        });
        let assets = vec![GitHubReleaseAsset {
            name: "darwin-aarch64-Bench.app.tar.gz".to_string(),
            url: "https://api.github.com/repos/indredK/bench/releases/assets/123456".to_string(),
        }];

        rewrite_manifest_asset_urls(&mut manifest, &assets).expect("rewrite should succeed");
        assert_eq!(
            manifest["platforms"]["darwin-aarch64"]["url"].as_str(),
            Some("https://api.github.com/repos/indredK/bench/releases/assets/123456")
        );
    }
}
