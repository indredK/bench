//! Market 端到端闭环（P4，spec §6）：目录拉取 → 安装管线 → 诊断。
//!
//! **信任边界（D-007）**：renderer 只提交 `extension_id` + `version`；
//! 下载 URL / hash / 签名材料全部由宿主从自身拉取的 registry 解析。
//!
//! 安装管线（spec §6.1 步骤，任一步失败清理临时产物、已安装版本不变）：
//! 1. 拉 registry（canonical 基址，env 配置）
//! 2. 解析条目（拒绝 `yanked`）
//! 3. 下载 zip 到缓存目录（体积上限 + content-length 预检）
//! 4. 校验整包 `sha256` + `size`
//! 5. 安全解压到临时目录（P3.3 extraction，路径穿越/zip bomb/symlink 防御）
//! 6. manifest v2 校验 + `id`/`version` 与请求绑定
//! 7. engines 兼容
//! 8. market 签名（canonical 文本 + trusted comment）
//! 9. 逐文件完整性（P3.1）
//! 10. 版本单调性（`new <= installed` 拒绝）
//! 11. 原子落位 → 审计 `install`

use std::{
    fs,
    path::{Path, PathBuf},
};

use http::Uri;
use hyper_util::client::proxy::matcher::{Intercept, Matcher};
use serde::Serialize;
use sha2::Digest;
use tauri::{AppHandle, Manager, Runtime};
use url::Url;

use crate::app_manager::types::OperationResult;
use crate::error::{AppError, AppResult};

use super::{
    audit::{self, AuditEvent},
    commands::{ext_list_installed, ExtensionSummary},
    extraction::{self, ExtractLimits},
    integrity,
    manifest::{ExtensionDistribution, ExtensionManifest, MANIFEST_FILE},
    records,
    registry::{self, RegistryDoc, RegistryEntry, RegistryVersion},
    signature,
};

/// 整包下载上限（与解压总体积上限一致；registry 声明的 size 另行精确校验）。
const MAX_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;
/// registry 是远程可变 JSON；限制解压后的响应大小，避免 gzip/brotli 放大耗尽宿主内存。
const MAX_REGISTRY_BYTES: usize = 4 * 1024 * 1024;
const MAX_MARKET_REDIRECTS: usize = 10;

/// 下载缓存目录名（`$APPDATA/extension-cache`）。
const CACHE_DIR_NAME: &str = "extension-cache";

/// market 列表（返回给插件中心；**不含下载 URL** —— renderer 不得提交地址）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketListing {
    pub missing_verification_key: bool,
    pub refresh_record_failed: bool,
    pub updated_at: Option<String>,
    pub extensions: Vec<MarketExtensionDto>,
    /// 本次拉取时命中吊销并已强制禁用的已装插件（UI 显著警示）。
    pub revoked_hits: Vec<RevokedHitDto>,
    /// 本次列表是否来自本地离线缓存兜底（只读降级态）。
    pub from_cache: bool,
    /// 离线缓存快照的抓取时间戳（Unix 秒）；在线实时拉取时为 `None`。
    pub cached_at_unix: Option<i64>,
    /// 离线缓存快照是否超过新鲜度阈值（>15 分钟）。
    pub cache_stale: bool,
    /// 触发离线兜底的原始网络/服务端错误码，供 UI 清晰区分离线降级与正常在线。
    pub offline_error_code: Option<String>,
    /// 尚未被用户查看的新上线插件 ID（跨重启持久化，仅公开源可用）。
    pub unread_plugin_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketExtensionDto {
    pub discovery: Option<registry::Discovery>,
    pub claim_required: bool,
    pub id: String,
    pub display_en: String,
    pub display_zh: Option<String>,
    pub description_en: Option<String>,
    pub description_zh: Option<String>,
    pub publisher_name: Option<String>,
    pub versions: Vec<MarketVersionDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketVersionDto {
    pub version: String,
    pub engines_bench: String,
    pub size: u64,
    pub published_at: Option<String>,
    pub yanked: bool,
    /// 宿主版本是否满足 engines（不满足禁止安装）。
    pub compatible: bool,
    pub runtime_unavailable: bool,
    pub platform_unsupported: bool,
    /// 已安装（版本完全一致）。
    pub installed: bool,
    /// 已装版本低于该版本（可升级）。
    pub update_available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RevokedHitDto {
    pub id: String,
    pub version: String,
    pub reason: String,
}

fn next_market_redirect_url(current: &Url, location: &str) -> AppResult<Url> {
    let next = current.join(location).map_err(|error| {
        AppError::forbidden_path(format!("market redirect is invalid: {error}"))
    })?;
    registry::validate_download_url(next.as_str())?;
    Ok(next)
}

fn market_proxy_intercept(url: &Url, matcher: &Matcher) -> AppResult<Option<Intercept>> {
    let uri = url.as_str().parse::<Uri>().map_err(|error| {
        AppError::forbidden_path(format!("market URL cannot be routed: {error}"))
    })?;
    Ok(matcher.intercept(&uri))
}

fn reqwest_market_proxy(intercept: &Intercept) -> AppResult<reqwest::Proxy> {
    let proxy_uri = intercept.uri().to_string();
    let mut proxy_url = Url::parse(&proxy_uri)
        .map_err(|_| AppError::internal("configured market proxy URL is invalid"))?;
    if let Some((username, password)) = intercept.raw_auth() {
        proxy_url
            .set_username(username)
            .map_err(|_| AppError::internal("configured market proxy credentials are invalid"))?;
        proxy_url
            .set_password(Some(password))
            .map_err(|_| AppError::internal("configured market proxy credentials are invalid"))?;
    }
    let mut proxy = reqwest::Proxy::all(proxy_url.as_str())
        .map_err(|_| AppError::internal("configured market proxy is unsupported"))?;
    if let Some(auth) = intercept.basic_auth() {
        proxy = proxy.custom_http_auth(auth.clone());
    }
    Ok(proxy)
}

fn market_timeout_error() -> AppError {
    AppError::new(
        "EXTENSION_MARKET_TIMEOUT",
        "Extension market request timed out",
    )
}

fn remaining_market_timeout(deadline: tokio::time::Instant) -> AppResult<std::time::Duration> {
    let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
    if remaining.is_zero() {
        Err(market_timeout_error())
    } else {
        Ok(remaining)
    }
}

fn append_registry_chunk(body: &mut Vec<u8>, chunk: &[u8], max_bytes: usize) -> AppResult<()> {
    let next_len = body.len().checked_add(chunk.len()).ok_or_else(|| {
        AppError::new(
            "EXTENSION_REGISTRY_TOO_LARGE",
            "Registry response is too large",
        )
    })?;
    if next_len > max_bytes {
        return Err(AppError::new(
            "EXTENSION_REGISTRY_TOO_LARGE",
            format!("Registry response exceeds the {max_bytes}-byte limit"),
        ));
    }
    body.extend_from_slice(chunk);
    Ok(())
}

fn is_org_api(url: &Url) -> bool {
    url.scheme() == "https"
        && url.host_str() == Some("api.github.com")
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.path().starts_with("/repos/kindred-plugin-market/")
}

fn contents_api(raw: &str) -> Option<String> {
    let url = Url::parse(raw).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some("raw.githubusercontent.com")
        || url.port().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let mut parts = url
        .path()
        .strip_prefix("/kindred-plugin-market/")?
        .splitn(3, '/');
    let repo = parts.next()?;
    let branch = parts.next()?;
    let file = parts.next()?;
    if repo.is_empty() || branch.is_empty() || file.is_empty() {
        return None;
    }
    Some(format!(
        "https://api.github.com/repos/kindred-plugin-market/{repo}/contents/{file}?ref={branch}"
    ))
}

fn needs_access(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 401 | 403 | 404)
}

fn access_error(status: reqwest::StatusCode, configured: bool) -> AppError {
    let (code, message) = match (configured, status.as_u16()) {
        (false, _) => (
            "MARKET_AUTH_REQUIRED",
            "Check the market URL or configure an organization token for private repositories.",
        ),
        (_, 401) => (
            "MARKET_AUTH_INVALID",
            "Organization token rejected or expired.",
        ),
        (_, 403) => (
            "MARKET_AUTH_DENIED",
            "Check repository access, organization approval or API rate limit.",
        ),
        _ => (
            "MARKET_AUTH_NOT_FOUND",
            "Check repository, branch, file and token Contents read access.",
        ),
    };
    AppError::new(code, format!("{message} HTTP {status}"))
}

/// 解析 `https://github.com/{owner}/{repo}/releases/download/{tag}/{asset}` 结构。
fn parse_github_release_download_url(url: &str) -> Option<(String, String, String, String)> {
    let parsed = Url::parse(url).ok()?;
    if parsed.host_str()? != "github.com" {
        return None;
    }
    let segments: Vec<&str> = parsed.path_segments()?.collect();
    if segments.len() >= 6 && segments[2] == "releases" && segments[3] == "download" {
        let owner = segments[0].to_string();
        let repo = segments[1].to_string();
        let tag = segments[4].to_string();
        let asset = segments[5..].join("/");
        if !owner.is_empty() && !repo.is_empty() && !tag.is_empty() && !asset.is_empty() {
            return Some((owner, repo, tag, asset));
        }
    }
    None
}

const ANONYMOUS_FETCH_MAX_ATTEMPTS: usize = 3;
const ANONYMOUS_RETRY_MIN_DELAY: std::time::Duration = std::time::Duration::from_millis(250);
const ANONYMOUS_RETRY_MAX_DELAY: std::time::Duration = std::time::Duration::from_secs(5);

enum AnonymousFetchAttemptError {
    Retryable {
        error: AppError,
        retry_after: Option<String>,
    },
    Fatal(AppError),
}

fn is_retryable_anonymous_status(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 429 | 502 | 503 | 504)
}

fn anonymous_retry_delay(
    attempt_index: usize,
    retry_after_header: Option<&str>,
) -> std::time::Duration {
    if let Some(secs) = retry_after_header
        .map(str::trim)
        .and_then(|raw| raw.parse::<u64>().ok())
    {
        return std::time::Duration::from_secs(secs)
            .clamp(ANONYMOUS_RETRY_MIN_DELAY, ANONYMOUS_RETRY_MAX_DELAY);
    }
    let backoff_ms = match attempt_index {
        0 => 300,
        _ => 900,
    };
    std::time::Duration::from_millis(backoff_ms)
}

async fn run_with_anonymous_retry<T, F, Fut>(
    timeout: std::time::Duration,
    max_attempts: usize,
    mut attempt_fn: F,
) -> AppResult<T>
where
    F: FnMut(std::time::Duration) -> Fut,
    Fut: std::future::Future<Output = Result<T, AnonymousFetchAttemptError>>,
{
    let overall_deadline = tokio::time::Instant::now() + timeout;
    let total_attempts = max_attempts.max(1);

    for attempt in 0..total_attempts {
        let remaining = remaining_market_timeout(overall_deadline)?;
        match attempt_fn(remaining).await {
            Ok(value) => return Ok(value),
            Err(AnonymousFetchAttemptError::Fatal(error)) => return Err(error),
            Err(AnonymousFetchAttemptError::Retryable { error, retry_after }) => {
                if attempt + 1 >= total_attempts {
                    return Err(error);
                }
                let Some(left) =
                    overall_deadline.checked_duration_since(tokio::time::Instant::now())
                else {
                    return Err(error);
                };
                let delay = anonymous_retry_delay(attempt, retry_after.as_deref());
                if left <= delay {
                    return Err(error);
                }
                tokio::time::sleep(delay).await;
            }
        }
    }

    Err(AppError::new(
        "V2_NETWORK_ERROR",
        "Encrypted resource fetch failed after retries.",
    ))
}

/// Strictly anonymous, SSRF-vetted, DNS-pinned, streaming bounded fetch for encrypted v2 sources.
/// Zero Authorization / PAT headers are ever attached, redirects are vetted per-hop, transient
/// edge/network errors retry within the caller's single timeout budget, and body chunks are
/// bounded incrementally to prevent OOM DoS.
pub(super) async fn fetch_anonymous_bytes(
    url: &str,
    timeout: std::time::Duration,
    max_bytes: usize,
) -> AppResult<Vec<u8>> {
    run_with_anonymous_retry(
        timeout,
        ANONYMOUS_FETCH_MAX_ATTEMPTS,
        |attempt_timeout| async move {
            let mut response =
                match market_request(url, attempt_timeout, None, None, None, true).await {
                    Ok(response) => response,
                    Err(error) if error.code == "MARKET_INDEX_HTTP" => {
                        return Err(AnonymousFetchAttemptError::Retryable {
                            error,
                            retry_after: None,
                        });
                    }
                    Err(error) => return Err(AnonymousFetchAttemptError::Fatal(error)),
                };
            if !response.status().is_success() {
                let status = response.status();
                let error = AppError::new(
                    "V2_HTTP_ERROR",
                    format!("Encrypted source returned HTTP {}", status.as_u16()),
                );
                if is_retryable_anonymous_status(status) {
                    let retry_after = response
                        .headers()
                        .get(reqwest::header::RETRY_AFTER)
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_string);
                    return Err(AnonymousFetchAttemptError::Retryable { error, retry_after });
                }
                return Err(AnonymousFetchAttemptError::Fatal(error));
            }
            if response
                .content_length()
                .is_some_and(|length| length > max_bytes as u64)
            {
                return Err(AnonymousFetchAttemptError::Fatal(AppError::new(
                    "V2_BLOB_TOO_LARGE",
                    "Encrypted resource exceeded maximum allowed size.",
                )));
            }
            let mut body = Vec::new();
            while let Some(chunk) =
                response
                    .chunk()
                    .await
                    .map_err(|e| AnonymousFetchAttemptError::Retryable {
                        error: AppError::new(
                            "V2_NETWORK_ERROR",
                            format!("Read response failed: {e}"),
                        ),
                        retry_after: None,
                    })?
            {
                append_registry_chunk(&mut body, &chunk, max_bytes).map_err(|_| {
                    AnonymousFetchAttemptError::Fatal(AppError::new(
                        "V2_BLOB_TOO_LARGE",
                        "Encrypted resource exceeded maximum allowed size.",
                    ))
                })?;
            }
            Ok(body)
        },
    )
    .await
}

/// GET a market URL only after vetting its URL and route. Direct requests pin their checked DNS
/// answers; proxied requests rely on the explicitly matched system proxy for origin DNS. Redirects
/// are handled manually so each hop gets its own URL validation and route decision.
async fn get_market_response_with_auth(
    url: &str,
    timeout: std::time::Duration,
    github_token: Option<&str>,
    accept_header: Option<&str>,
) -> AppResult<reqwest::Response> {
    market_request(url, timeout, github_token, accept_header, None, true).await
}

async fn market_request(
    url: &str,
    timeout: std::time::Duration,
    github_token: Option<&str>,
    accept_header: Option<&str>,
    etag: Option<&reqwest::header::HeaderValue>,
    follow_redirects: bool,
) -> AppResult<reqwest::Response> {
    let mut current = Url::parse(url)
        .map_err(|error| AppError::forbidden_path(format!("market URL is invalid: {error}")))?;
    // One deadline covers DNS and every redirect hop. Per-hop Client timeouts use only the
    // remaining budget, so redirect chains cannot multiply the caller's timeout.
    let deadline = tokio::time::Instant::now() + timeout;

    for redirect_count in 0..=MAX_MARKET_REDIRECTS {
        registry::validate_download_url(current.as_str())?;
        let proxy_intercept = market_proxy_intercept(&current, &Matcher::from_system())?;
        // System proxies may intentionally resolve domains to synthetic addresses (for example,
        // Shadowrocket's 198.18/15 fake-IP mode). The proxy receives the vetted hostname and is
        // the egress boundary for proxied requests; only direct requests use local DNS pinning.
        let addresses = if proxy_intercept.is_none() {
            tokio::time::timeout_at(deadline, registry::resolve_public_download_addrs(&current))
                .await
                .map_err(|_| market_timeout_error())??
        } else {
            Vec::new()
        };
        let mut builder = reqwest::Client::builder()
            .timeout(remaining_market_timeout(deadline)?)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy();
        if let Some(intercept) = proxy_intercept {
            builder = builder.proxy(reqwest_market_proxy(&intercept)?);
        } else if let Some(url::Host::Domain(host)) = current.host() {
            // Direct connections are pinned to the complete checked DNS answer set.
            builder = builder.resolve_to_addrs(host, &addresses);
        }
        let client = builder
            .build()
            .map_err(|error| AppError::internal(format!("build market HTTP client: {error}")))?;
        let mut request = client
            .get(current.clone())
            .header(reqwest::header::USER_AGENT, "Bench-Extension-Host");
        if let Some(tag) = etag.filter(|_| redirect_count == 0) {
            request = request.header(reqwest::header::IF_NONE_MATCH, tag.clone());
        }
        if redirect_count == 0 && is_org_api(&current) {
            if let Some(token) = github_token {
                request = request.header(reqwest::header::AUTHORIZATION, format!("Bearer {token}"));
            }
            if let Some(accept) = accept_header {
                request = request.header(reqwest::header::ACCEPT, accept);
            }
        }
        let response = tokio::time::timeout_at(deadline, request.send())
            .await
            .map_err(|_| market_timeout_error())?
            .map_err(|error| {
                if error.is_timeout() {
                    market_timeout_error()
                } else {
                    AppError::new("MARKET_INDEX_HTTP", "Market request failed")
                }
            })?;
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            if redirect_count != 0 || etag.is_none() {
                return Err(AppError::invalid_input("Unexpected conditional response"));
            }
            return Ok(response);
        }
        if !response.status().is_redirection() {
            return Ok(response);
        }
        if !follow_redirects {
            return Err(AppError::new(
                "MARKET_REDIRECT",
                "Direct catalog URL required",
            ));
        }
        if redirect_count == MAX_MARKET_REDIRECTS {
            return Err(AppError::forbidden_path("market redirect limit exceeded"));
        }
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .ok_or_else(|| AppError::forbidden_path("market redirect has no Location"))?
            .to_str()
            .map_err(|error| {
                AppError::forbidden_path(format!("market redirect Location is invalid: {error}"))
            })?;
        current = next_market_redirect_url(&current, location)?;
    }

    Err(AppError::forbidden_path("market redirect limit exceeded"))
}

/// 通过 GitHub API 将私有 Release 下载地址解析为带鉴权的资产下载流。
pub(super) async fn download_market_asset_response(
    download_url: &str,
    timeout: std::time::Duration,
    github_token: Option<&str>,
) -> AppResult<reqwest::Response> {
    let public = get_market_response_with_auth(download_url, timeout, None, None).await?;
    if !needs_access(public.status()) {
        return Ok(public);
    }
    if let Some((owner, repo, tag, asset_name)) = parse_github_release_download_url(download_url) {
        if owner != "kindred-plugin-market" {
            return Ok(public);
        }
        let token = github_token.ok_or_else(|| access_error(public.status(), false))?;
        let api_release_url =
            format!("https://api.github.com/repos/{owner}/{repo}/releases/tags/{tag}");
        let meta_resp = get_market_response_with_auth(
            &api_release_url,
            std::time::Duration::from_secs(30),
            Some(token),
            Some("application/vnd.github+json"),
        )
        .await?;
        if needs_access(meta_resp.status()) {
            return Err(access_error(meta_resp.status(), true));
        }
        if meta_resp.status().is_success() {
            let meta: serde_json::Value = meta_resp
                .json()
                .await
                .map_err(|e| AppError::internal(format!("parse github release metadata: {e}")))?;
            if let Some(assets) = meta.get("assets").and_then(|v| v.as_array()) {
                if let Some(api_asset_url) = assets.iter().find_map(|item| {
                    let name = item.get("name")?.as_str()?;
                    if name == asset_name {
                        item.get("url")?.as_str().map(str::to_string)
                    } else {
                        None
                    }
                }) {
                    return get_market_response_with_auth(
                        &api_asset_url,
                        timeout,
                        Some(token),
                        Some("application/octet-stream"),
                    )
                    .await;
                }
            }
        }
    }
    Ok(public)
}

use super::private_vault::{current_source, MarketSource, SETTINGS_WRITE};

mod catalog_session;
pub(crate) mod offline_cache;
mod preflight;
use catalog_session::session;
use preflight::Baseline;

// Retain bounded, validated responses within one unlocked session. Never persist private metadata
// or use a public endpoint's validator on the authenticated representation.
#[derive(Clone)]
struct ValidatedCatalog {
    revision: String,
    raw_json: Option<String>,
    doc: RegistryDoc,
}

struct CatalogSnapshot {
    source: MarketSource,
    endpoint: String,
    authenticated: bool,
    tag: reqwest::header::HeaderValue,
    doc: ValidatedCatalog,
}

pub(super) fn forget_catalog(preserve_for: Option<u64>) {
    if let Ok(mut cache) = session() {
        cache.rotate(preserve_for);
    }
    let _ = REVIEW.replace(None);
}

impl CatalogSnapshot {
    fn matches(&self, source: &MarketSource, endpoint: &str, authenticated: bool) -> bool {
        self.source == *source && self.endpoint == endpoint && self.authenticated == authenticated
    }
}

fn validator(
    source: &MarketSource,
    endpoint: &str,
    authenticated: bool,
) -> Option<reqwest::header::HeaderValue> {
    session()
        .ok()?
        .find(source, endpoint, authenticated)
        .map(|snapshot| snapshot.tag.clone())
}

async fn catalog_response(
    source: &MarketSource,
    token: Option<&str>,
) -> AppResult<(
    reqwest::Response,
    String,
    bool,
    Option<reqwest::header::HeaderValue>,
)> {
    let url = registry::registry_index_url(&source.base);
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
    let tag = validator(source, &url, false);
    let response = market_request(
        &url,
        remaining_market_timeout(deadline)?,
        None,
        None,
        tag.as_ref(),
        source.builtin,
    )
    .await?;
    if !source.builtin {
        check_public_status(response.status())?;
    }
    if needs_access(response.status()) {
        let Some(api) = contents_api(&url) else {
            return Err(access_error(response.status(), false));
        };
        let token = token.ok_or_else(|| access_error(response.status(), false))?;
        let tag = validator(source, &api, true);
        let response = market_request(
            &api,
            remaining_market_timeout(deadline)?,
            Some(token),
            Some("application/vnd.github.raw+json"),
            tag.as_ref(),
            true,
        )
        .await?;
        if needs_access(response.status()) {
            return Err(access_error(response.status(), true));
        }
        return Ok((response, api, true, tag));
    }
    Ok((response, url, false, tag))
}

fn check_public_status(status: reqwest::StatusCode) -> AppResult<()> {
    match status.as_u16() {
        200 | 304 => Ok(()),
        404 => Err(AppError::new("MARKET_INDEX_MISSING", "Catalog unavailable")),
        401 | 403 => Err(AppError::new(
            "MARKET_INDEX_PRIVATE",
            "Anonymous access denied",
        )),
        408 | 429 | 500..=599 => Err(AppError::new("MARKET_INDEX_HTTP", "Cannot read catalog")),
        _ => Err(AppError::invalid_input("Unexpected catalog response")),
    }
}

async fn read_catalog(response: reqwest::Response) -> AppResult<ValidatedCatalog> {
    check_public_status(response.status())?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Err(AppError::invalid_input("Missing conditional catalog"));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_REGISTRY_BYTES as u64)
    {
        return Err(AppError::new(
            "EXTENSION_REGISTRY_TOO_LARGE",
            format!("Registry response exceeds the {MAX_REGISTRY_BYTES}-byte limit"),
        ));
    }
    let mut body = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AppError::new("MARKET_INDEX_HTTP", "Catalog transfer interrupted"))?
    {
        append_registry_chunk(&mut body, &chunk, MAX_REGISTRY_BYTES)?;
    }
    let text = String::from_utf8(body)
        .map_err(|error| AppError::invalid_input(format!("registry JSON is not UTF-8: {error}")))?;
    let doc: RegistryDoc = serde_json::from_str(&text)
        .map_err(|e| AppError::invalid_input(format!("registry JSON invalid: {e}")))?;
    registry::validate_registry_doc(&doc)?;
    let revision = records::digest(&text);
    Ok(ValidatedCatalog {
        revision,
        raw_json: Some(text),
        doc,
    })
}

pub(super) async fn probe_public_catalog(base: &str) -> AppResult<(RegistryDoc, String)> {
    let url = registry::registry_index_url(base);
    let response = market_request(
        &url,
        std::time::Duration::from_secs(30),
        None,
        None,
        None,
        false,
    )
    .await?;
    check_public_status(response.status())?;
    read_catalog(response)
        .await
        .map(|catalog| (catalog.doc, catalog.revision))
        .map_err(|error| match error.code.as_str() {
            "EXTENSION_REGISTRY_TOO_LARGE" | "EXTENSION_MARKET_TIMEOUT" => error,
            _ => AppError::new("MARKET_INDEX_FORMAT", "Unsupported catalog"),
        })
}

async fn fetch_registry<R: Runtime>(
    app: &AppHandle<R>,
) -> AppResult<(
    ValidatedCatalog,
    MarketSource,
    Option<zeroize::Zeroizing<String>>,
)> {
    // Serialize conditional requests per generation. Do not hold SETTINGS_WRITE
    // while queued or downloading. A source change immediately gets a new queue.
    let (source, queue) = {
        let _guard = SETTINGS_WRITE.lock().await;
        (current_source(app)?, session()?.requests.clone())
    };
    let _request = queue.lock().await;
    if official_channel(&source) {
        let sealed = super::center::fetch().await?;
        let _guard = SETTINGS_WRITE.lock().await;
        source.check(&current_source(app)?)?;
        return Ok((
            ValidatedCatalog {
                doc: sealed.registry(),
                revision: sealed.revision(),
                raw_json: None,
            },
            source,
            None,
        ));
    }
    let github_token: Option<zeroize::Zeroizing<String>> = {
        let _guard = SETTINGS_WRITE.lock().await;
        source.check(&current_source(app)?)?;
        None
    };
    let (response, endpoint, authenticated, sent_tag) =
        catalog_response(&source, github_token.as_deref().map(String::as_str)).await?;
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        let _guard = SETTINGS_WRITE.lock().await;
        source.check(&current_source(app)?)?;
        let doc = session()?
            .find(&source, &endpoint, authenticated)
            .filter(|s| Some(&s.tag) == sent_tag.as_ref())
            .map(|s| s.doc.clone())
            .ok_or_else(|| {
                AppError::invalid_input("Conditional response without matching catalog")
            })?;
        return Ok((doc, source, github_token));
    }
    let tag = response
        .headers()
        .get(reqwest::header::ETAG)
        .filter(|v| v.as_bytes().len() <= 512 && response.url().as_str() == endpoint)
        .cloned();
    let doc = read_catalog(response).await?;
    let _guard = SETTINGS_WRITE.lock().await;
    source.check(&current_source(app)?)?;
    session()?.replace(
        &source,
        tag.map(|tag| CatalogSnapshot {
            source: source.clone(),
            endpoint,
            authenticated,
            tag,
            doc: doc.clone(),
        }),
    );
    Ok((doc, source, github_token))
}

fn official_channel(source: &MarketSource) -> bool {
    source.builtin && registry::is_official_registry(&source.base)
}

fn missing_key(source: &MarketSource) -> bool {
    !official_channel(source)
        && !signature::dev_mode_enabled()
        && signature::configured_key_digest().is_none()
}

fn may_apply_revocation(source: &MarketSource, bound: bool) -> bool {
    // Only the original default channel preserves legacy revocation without a receipt.
    bound || (source.builtin && source.base == registry::OFFICIAL_REGISTRY_URL)
}

/// Only transient transport/timeout/HTTP errors may fall back to a persisted public
/// offline snapshot; auth, vault-lock, config, and source-change errors remain fatal.
fn is_offline_cache_fallback_eligible(code: &str) -> bool {
    matches!(code, "EXTENSION_MARKET_TIMEOUT" | "MARKET_INDEX_HTTP")
}

/// 标记市场新插件已读（跨重启持久化；仅宿主主窗口可调用）。
#[tauri::command]
pub async fn ext_market_mark_seen(
    app: AppHandle,
    webview: tauri::Webview,
    plugin_ids: Vec<String>,
) -> AppResult<()> {
    if webview.label() != "main" {
        return Err(AppError::forbidden_path(
            "ext_market_mark_seen is only available to the host main window",
        ));
    }
    if !super::private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    if plugin_ids.len() > 200 {
        return Err(AppError::invalid_input("Too many plugin IDs to mark seen"));
    }
    for id in &plugin_ids {
        if !super::manifest::is_valid_extension_id(id) {
            return Err(AppError::invalid_input(format!(
                "invalid extension id `{id}`"
            )));
        }
    }
    if plugin_ids.is_empty() {
        return Ok(());
    }
    let _settings = SETTINGS_WRITE.lock().await;
    let source = current_source(&app)?;
    let location = records::digest(&source.base);
    let cache_root = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(CACHE_DIR_NAME);
    tokio::task::spawn_blocking(move || {
        offline_cache::mark_seen(&cache_root, &source.id, &location, &plugin_ids)
    })
    .await
    .map_err(|e| AppError::task_failed(format!("ext_market_mark_seen task failed: {e}")))??;
    Ok(())
}

/// 浏览 market：拉目录 + 吊销强制禁用 + 与已装版本比对（离线时自动降级到经校验的公开缓存快照）。
#[tauri::command]
pub async fn ext_market_list(app: AppHandle) -> AppResult<MarketListing> {
    let (expected, cell) = {
        let _settings = SETTINGS_WRITE.lock().await;
        let source = current_source(&app)?;
        let cell = session()?.listing(&source);
        (source, cell)
    };
    let result = cell
        .get_or_init(|| build_listing(app.clone(), &expected))
        .await;
    let _settings = SETTINGS_WRITE.lock().await;
    expected.check(&current_source(&app)?)?;
    result.clone()
}

fn load_offline_fallback(
    cache_root: &Path,
    source: &MarketSource,
    location: &str,
    now_unix: i64,
) -> Option<(RegistryDoc, i64, bool, Vec<String>)> {
    if official_channel(source) {
        return None;
    }
    let snapshot = offline_cache::load_snapshot(cache_root, &source.id, location)
        .ok()
        .flatten()?;
    let doc: RegistryDoc = serde_json::from_str(&snapshot.raw_json).ok()?;
    registry::validate_registry_doc(&doc).ok()?;
    let stale = offline_cache::is_stale(&snapshot, now_unix);
    let unread = offline_cache::unread_plugin_ids(
        &snapshot.seen_plugin_ids,
        doc.extensions.iter().map(|e| e.id.as_str()),
    );
    Some((doc, snapshot.fetched_at_unix, stale, unread))
}

async fn build_listing(app: AppHandle, expected: &MarketSource) -> AppResult<MarketListing> {
    let fetched = fetch_registry(&app).await;
    let sealed_cache = match &fetched {
        Err(e)
            if official_channel(expected)
                && (is_offline_cache_fallback_eligible(&e.code)
                    || matches!(e.code.as_str(), "V2_NETWORK_ERROR" | "V2_HTTP_ERROR")) =>
        {
            super::center::offline().await.ok().map(|s| s.registry())
        }
        _ => None,
    };
    let _settings = SETTINGS_WRITE.lock().await;
    expected.check(&current_source(&app)?)?;
    let location = records::digest(&expected.base);
    let now_unix = chrono::Utc::now().timestamp();
    let cache_root_opt = app
        .path()
        .app_data_dir()
        .ok()
        .map(|d| d.join(CACHE_DIR_NAME));

    let (
        mut doc,
        source,
        refresh_record_failed,
        from_cache,
        cached_at_unix,
        cache_stale,
        offline_error_code,
        unread_plugin_ids,
    ) = match fetched {
        Ok((
            ValidatedCatalog {
                doc,
                revision,
                raw_json,
            },
            source,
            token,
        )) => {
            expected.check(&source)?;
            let refresh_record_failed =
                super::private_vault::record_refresh(&app, expected, Ok(&revision)).is_err();
            // Persist plaintext offline catalog snapshots only for unauthenticated public sources;
            // authenticated private metadata stays volatile in memory.
            let mut unread = Vec::new();
            if token.is_none() {
                if let (Some(raw), Some(cache_root)) =
                    (raw_json.as_deref(), cache_root_opt.as_deref())
                {
                    let current_ids: Vec<&str> =
                        doc.extensions.iter().map(|e| e.id.as_str()).collect();
                    if let Ok(saved) = offline_cache::save_snapshot(
                        cache_root,
                        &source.id,
                        &location,
                        &revision,
                        now_unix,
                        raw,
                        &current_ids,
                    ) {
                        unread = offline_cache::unread_plugin_ids(
                            &saved.seen_plugin_ids,
                            current_ids.iter().copied(),
                        );
                    }
                }
            }
            (
                doc,
                source,
                refresh_record_failed,
                false,
                None,
                false,
                None,
                unread,
            )
        }
        Err(error) => {
            let _ = super::private_vault::record_refresh(&app, expected, Err(&error.code));
            if let Some(doc) = sealed_cache {
                (
                    doc,
                    expected.clone(),
                    false,
                    true,
                    None,
                    false,
                    Some(error.code),
                    Vec::new(),
                )
            } else if !official_channel(expected) && is_offline_cache_fallback_eligible(&error.code)
            {
                if let Some(cache_root) = cache_root_opt.as_deref() {
                    if let Some((cached_doc, fetched_at, stale, unread)) =
                        load_offline_fallback(cache_root, expected, &location, now_unix)
                    {
                        (
                            cached_doc,
                            expected.clone(),
                            false,
                            true,
                            Some(fetched_at),
                            stale,
                            Some(error.code),
                            unread,
                        )
                    } else {
                        return Err(error);
                    }
                } else {
                    return Err(error);
                }
            } else {
                return Err(error);
            }
        }
    };
    let _activation = super::activation::guard()?;
    let installed = ext_list_installed(app.clone())?;
    let mut excluded = std::collections::HashSet::new();
    let mut unbound = std::collections::HashSet::new();
    for summary in &installed {
        if let Some(receipt) = records::Receipt::read(&app, &summary.id)? {
            if official_channel(&source) && receipt.legacy_official() {
                unbound.insert(summary.id.clone());
            } else if receipt.source_id != source.id || receipt.location_hash != location {
                excluded.insert(summary.id.clone());
            }
        } else {
            unbound.insert(summary.id.clone());
        }
    }
    // Keep foreign entries out of both runtime selection and revocation handling.
    doc.extensions.retain(|entry| !excluded.contains(&entry.id));
    doc.revoked.retain(|entry| !excluded.contains(&entry.id));
    let missing_verification_key = missing_key(&source);
    // 吊销通道（spec §5.3）：在线拉取时强制禁用 + 警示信息回传；离线缓存只读不触发写副作用。
    let mut revoked_hits = Vec::new();
    let mut revoke_failure = None;
    for summary in &installed {
        // Keep the catalog's own yanked versions unavailable even when it cannot disable local copies.
        if !may_apply_revocation(&source, !unbound.contains(&summary.id)) {
            continue;
        }
        if let Some(reason) = registry::revoke_hit(&doc, &summary.id, &summary.version) {
            if !from_cache {
                if let Some(dir) = installed_extension_dir(&app, &summary.id) {
                    let disabled = super::activation::revoke(&dir);
                    let stopped = super::commands::stop_extension(&app, &summary.id);
                    if let Err(error) = disabled.and(stopped) {
                        revoke_failure.get_or_insert(error);
                    } else if !summary.revoked {
                        audit::record(
                            &app,
                            AuditEvent::RevokeHit,
                            &summary.id,
                            Some(&summary.version),
                            Some(&reason),
                        );
                    }
                }
            }
            revoked_hits.push(RevokedHitDto {
                id: summary.id.clone(),
                version: summary.version.clone(),
                reason,
            });
        }
    }
    if let Some(error) = revoke_failure {
        return Err(error);
    }
    // The DTO below uses only installed ID and version, unaffected by disabling.
    drop(_activation);
    let installed_by_id: std::collections::BTreeMap<String, &ExtensionSummary> =
        installed.iter().map(|s| (s.id.clone(), s)).collect();
    let host_version = app.package_info().version.to_string();

    let mut extensions = Vec::new();
    for entry in &doc.extensions {
        let discovery = entry
            .discovery()
            .filter(|details| registry::revoke_hit(&doc, &entry.id, &details.version).is_none());
        let claim_required = unbound.contains(&entry.id);
        // A previously cached plan does not attest to this catalog entry.
        let verified = entry
            .description
            .as_ref()
            .and_then(|desc| desc.requirements.as_ref())
            .filter(|notice| {
                !missing_verification_key
                    && registry::revoke_hit(&doc, &entry.id, &notice.version).is_none()
                    && runtime_notice(entry, &notice.version).is_some()
                    && (from_cache || super::runtime::remember(entry).is_ok())
            })
            .map(|notice| notice.version.as_str());
        let installed_version = installed_by_id.get(&entry.id).map(|s| s.version.clone());
        let versions = entry
            .versions
            .iter()
            .map(|version| {
                let manifest_like = ManifestEnginesProbe {
                    bench: version.engines.bench.clone(),
                };
                let compatible = manifest_like.satisfies(&host_version);
                let installed = installed_version
                    .as_deref()
                    .is_some_and(|v| v == version.version);
                let runtime_unavailable = verified != Some(version.version.as_str());
                let platform_unsupported = discovery
                    .as_ref()
                    .is_some_and(|d| d.excludes_host(&version.version));
                let update_available = !platform_unsupported
                    && !runtime_unavailable
                    && !claim_required
                    && installed_version.as_deref().is_some_and(|v| {
                        super::manifest::semver_at_least(&version.version, v)
                            && v != version.version
                    });
                MarketVersionDto {
                    version: version.version.clone(),
                    engines_bench: version.engines.bench.clone(),
                    size: version.size,
                    published_at: version.published_at.clone(),
                    yanked: version.yanked
                        || registry::revoke_hit(&doc, &entry.id, &version.version).is_some(),
                    compatible,
                    runtime_unavailable,
                    platform_unsupported,
                    installed,
                    update_available,
                }
            })
            .collect();
        extensions.push(MarketExtensionDto {
            discovery,
            claim_required,
            id: entry.id.clone(),
            display_en: entry.display.en.clone(),
            display_zh: entry.display.zh.clone(),
            description_en: entry.description.as_ref().map(|d| d.en.clone()),
            description_zh: entry.description.as_ref().and_then(|d| d.zh.clone()),
            publisher_name: entry.publisher.as_ref().map(|p| p.name.clone()),
            versions,
        });
    }

    let unread_plugin_ids: Vec<String> = unread_plugin_ids
        .into_iter()
        .filter(|id| !excluded.contains(id))
        .collect();

    Ok(MarketListing {
        refresh_record_failed,
        missing_verification_key,
        updated_at: doc.updated_at.clone(),
        extensions,
        revoked_hits,
        from_cache,
        cached_at_unix,
        cache_stale,
        offline_error_code,
        unread_plugin_ids,
    })
}

/// Host-owned native app catalog. It is local and remains available if the
/// extension registry cannot be reached.
#[tauri::command]
pub async fn native_app_market_list(
    webview: tauri::Webview,
) -> AppResult<Vec<crate::app_manager::native_apps::NativeAppMarketItem>> {
    ensure_native_market_host_window(&webview)?;
    tauri::async_runtime::spawn_blocking(crate::app_manager::native_apps::market_list)
        .await
        .map_err(|error| AppError::internal(format!("native_app_market_list task: {error}")))
}

/// Checking the device-bound local package requires an explicit host request. A second
/// window/navigation cannot start another download while the first is active.
#[tauri::command]
pub async fn native_app_check_versions(
    app: AppHandle,
    webview: tauri::Webview,
) -> AppResult<Vec<crate::app_manager::native_apps::NativeAppMarketItem>> {
    ensure_native_market_host_window(&webview)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<crate::app_manager::state::AppManagerState>();
        let _guard = state
            .try_lock_operation("bench-native-app:check-versions")
            .ok_or_else(|| AppError::new("NATIVE_APP_CHECK_BUSY", "Version check in progress"))?;
        crate::app_manager::native_apps::check_versions()
    })
    .await
    .map_err(|e| AppError::task_failed(format!("native_app_check_versions: {e}")))?
}

async fn run_native_app_operation(
    app_id: String,
    app: AppHandle,
    operation: fn(&str) -> OperationResult,
    operation_name: &'static str,
) -> AppResult<OperationResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: tauri::State<'_, crate::app_manager::state::AppManagerState> = app.state();
        crate::app_manager::native_apps::run_market_operation(&app_id, operation, &state)
    })
    .await
    .map_err(|error| AppError::internal(format!("{operation_name} task: {error}")))
}

fn ensure_native_market_host_window(webview: &tauri::Webview) -> AppResult<()> {
    if webview.label() != "main" || webview.window().label() != "main" {
        return Err(AppError::forbidden_path(
            "原生应用市场命令仅允许 Bench 主窗口调用。",
        ));
    }
    Ok(())
}

/// Install a fixed, locally sealed app. Renderer input is limited to a catalog ID.
#[tauri::command]
pub async fn native_app_install(
    app_id: String,
    app: AppHandle,
    webview: tauri::Webview,
) -> AppResult<OperationResult> {
    ensure_native_market_host_window(&webview)?;
    run_native_app_operation(
        app_id,
        app,
        crate::app_manager::native_apps::install,
        "native_app_install",
    )
    .await
}

/// Move a verified Bench-managed app bundle to the user's Trash.
#[tauri::command]
pub async fn native_app_uninstall(
    app_id: String,
    app: AppHandle,
    webview: tauri::Webview,
) -> AppResult<OperationResult> {
    ensure_native_market_host_window(&webview)?;
    run_native_app_operation(
        app_id,
        app,
        crate::app_manager::native_apps::uninstall,
        "native_app_uninstall",
    )
    .await
}

/// Launch a verified Bench-managed app bundle.
#[tauri::command]
pub async fn native_app_open(
    app_id: String,
    app: AppHandle,
    webview: tauri::Webview,
) -> AppResult<OperationResult> {
    ensure_native_market_host_window(&webview)?;
    run_native_app_operation(
        app_id,
        app,
        crate::app_manager::native_apps::open,
        "native_app_open",
    )
    .await
}

/// engines 探针（复用 manifest 的 satisfies_engines 逻辑而不构造完整 manifest）。
struct ManifestEnginesProbe {
    bench: String,
}

impl ManifestEnginesProbe {
    fn satisfies(&self, host_version: &str) -> bool {
        let constraint = self.bench.trim();
        if constraint == "*" || constraint.is_empty() {
            return true;
        }
        match constraint.strip_prefix(">=") {
            Some(minimum) => {
                super::manifest::is_valid_semver(minimum)
                    && super::manifest::semver_at_least(host_version, minimum)
            }
            None => false,
        }
    }
}

/// `$APPDATA/extensions/<id>`（id 已校验）。
fn installed_extension_dir<R: Runtime>(app: &AppHandle<R>, extension_id: &str) -> Option<PathBuf> {
    if !super::manifest::is_valid_extension_id(extension_id) {
        return None;
    }
    let root = app.path().app_data_dir().ok()?;
    Some(root.join(super::assets::EXT_DIR_NAME).join(extension_id))
}

/// 下载缓存目录（`$APPDATA/extension-cache`）。
fn cache_dir<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    let dir = dir.join(CACHE_DIR_NAME);
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create cache dir: {e}")))?;
    Ok(dir)
}

/// market 安装预览（返回给确认弹窗；A4-1 信任披露数据源）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketInstallPreview {
    pub catalog_revision: String,
    pub package_sha256: String,
    pub platforms: Vec<String>,
    pub host_requirement: String,
    pub payload_bytes: u64,
    pub added_commands: Option<Vec<String>>,
    pub review_id: String,
    pub source_location: String,
    pub claim_required: bool,
    pub id: String,
    pub version: String,
    pub display_en: String,
    pub display_zh: Option<String>,
    pub publisher_name: Option<String>,
    pub size_bytes: u64,
    pub requirements: Option<registry::RuntimeRequirements>,
    /// 产物 manifest 申请的宿主命令（ACL 披露）。
    pub acl_commands: Vec<String>,
}

fn runtime_notice(entry: &RegistryEntry, version: &str) -> Option<registry::RuntimeRequirements> {
    entry
        .description
        .as_ref()?
        .requirements
        .as_ref()
        .filter(|r| r.version == version && !r.zh.trim().is_empty() && !r.en.trim().is_empty())
        .cloned()
}

fn check_review_entry(
    doc: &RegistryDoc,
    reviewed: &RegistryEntry,
    version: &str,
    reviewed_revision: &str,
    current_revision: &str,
) -> AppResult<()> {
    let mut entries = doc.extensions.iter().filter(|item| item.id == reviewed.id);
    if entries.next() != Some(reviewed)
        || entries.next().is_some()
        || !reviewed
            .versions
            .iter()
            .any(|v| v.version == version && !v.yanked)
    {
        return Err(AppError::new(
            "MARKET_ENTRY_CHANGED",
            "Catalog changed. Review the plugin again.",
        ));
    }
    if registry::revoke_hit(doc, &reviewed.id, version).is_some() {
        return Err(AppError::new(
            "EXTENSION_REVOKED",
            "Plugin revoked after preview",
        ));
    }
    if current_revision != reviewed_revision {
        return Err(AppError::new(
            "MARKET_ENTRY_CHANGED",
            "Catalog revision changed. Review again.",
        ));
    }
    Ok(())
}

struct InstallReview {
    revision: String,
    baseline: Baseline,
    entry: RegistryEntry,
    claim_required: bool,
    receipt: records::Receipt,
    manifest: ExtensionManifest,
    id: String,
    version: String,
    source: MarketSource,
}

mod preview;
static REVIEW: preview::Pending<InstallReview> = preview::Pending::new();

#[tauri::command]
pub async fn ext_market_cancel(review_id: String) -> AppResult<()> {
    drop(REVIEW.claim(&review_id)?);
    Ok(())
}

/// 安装第一步（spec §6.1 步骤 1-9）：下载 → 校验 → 解压到预览目录，
/// 返回 ACL 披露信息；**不落位、不改水位** —— 用户确认后调
/// [`ext_market_commit`]。任一步失败即清理预览目录。
#[tauri::command]
pub async fn ext_market_prepare(
    app: AppHandle,
    extension_id: String,
    version: String,
) -> AppResult<MarketInstallPreview> {
    let _guard = super::mutation_guard()?;
    if !super::manifest::is_valid_extension_id(&extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    if !super::manifest::is_valid_semver(&version) {
        return Err(AppError::invalid_input(format!(
            "invalid extension version `{version}`"
        )));
    }
    if !super::private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Private extension center is locked. Enter your PIN to unlock.",
        ));
    }
    REVIEW.replace(None)?;
    // 步骤 1-2：拉目录并解析条目（yanked 拒绝）。
    let (
        ValidatedCatalog {
            doc,
            revision,
            raw_json: _,
        },
        source,
        github_token,
    ) = fetch_registry(&app).await?;
    if missing_key(&source) {
        return Err(AppError::new(
            "MARKET_KEY_MISSING",
            "Configure a valid verification key before installation",
        ));
    }
    let entry: &RegistryEntry = doc
        .extensions
        .iter()
        .find(|e| e.id == extension_id)
        .ok_or_else(|| {
            AppError::not_found(format!("extension `{extension_id}` not found in registry"))
        })?;
    let version_entry: &RegistryVersion = entry
        .versions
        .iter()
        .find(|v| v.version == version)
        .ok_or_else(|| {
            AppError::not_found(format!(
                "extension `{extension_id}` version `{version}` not found in registry"
            ))
        })?;
    let official = official_channel(&source);
    let signer = if official {
        Some(records::digest(super::center::ROOT_KEY))
    } else if signature::dev_mode_enabled() {
        None
    } else {
        std::env::var(signature::REGISTRY_PUBKEY_ENV)
            .ok()
            .map(|k| records::digest(k.trim()))
    };
    let receipt = records::Receipt {
        source_id: source.id.clone(),
        location_hash: records::digest(&source.base),
        manifest_hash: None,
        official: false,
        plugin_id: extension_id.clone(),
        version: version.clone(),
        sha256: version_entry.sha256.clone(),
        signer,
        channel: if official { "encrypted-v2" } else { "market" }.into(),
    };
    let installed = installed_extension_dir(&app, &extension_id)
        .ok_or_else(|| AppError::invalid_input("Invalid extension path"))?;
    let claim_required = receipt.needs_claim(
        &app,
        installed
            .try_exists()
            .map_err(|e| AppError::io(e.to_string()))?,
    )?;
    let baseline = Baseline::capture(&app, &installed, &extension_id)?;
    let requirements = runtime_notice(entry, &version);
    if version_entry.yanked {
        return Err(AppError::invalid_input(format!(
            "extension `{extension_id}` version `{version}` has been yanked"
        )));
    }
    // 吊销通道（spec §5.3）必须在安装入口也生效：列表路径只做「已装插件强制禁用 +
    // 警示」，prepare 不看 revoke 的话，红色吊销说明旁边那颗按钮照样能把产物装进来。
    if let Some(reason) = registry::revoke_hit(&doc, &extension_id, &version) {
        return Err(AppError::new(
            "EXTENSION_REVOKED",
            format!("extension `{extension_id}` version `{version}` has been revoked: {reason}"),
        ));
    }
    if registry::validate_download_url(&version_entry.download_url).is_err() {
        return Err(AppError::forbidden_path(format!(
            "registry download url rejected: {}",
            version_entry.download_url
        )));
    }
    if entry.discovery().is_some_and(|d| d.excludes_host(&version)) {
        return Err(AppError::new(
            "MARKET_PLATFORM_UNSUPPORTED",
            "Unsupported release platform",
        ));
    }
    // registry 声明的 engines 预检（与产物 manifest 双重校验）。
    let host_version = app.package_info().version.to_string();
    let probe = ManifestEnginesProbe {
        bench: version_entry.engines.bench.clone(),
    };
    if !probe.satisfies(&host_version) {
        return Err(AppError::unsupported(format!(
            "extension `{extension_id}` requires bench {}, current host is {host_version}",
            version_entry.engines.bench
        )));
    }

    if requirements.is_none() {
        return Err(AppError::invalid_input("Runtime declaration required"));
    }
    {
        let _guard = SETTINGS_WRITE.lock().await;
        source.check(&current_source(&app)?)?;
        super::runtime::remember(entry)?;
    }
    super::runtime::require(&extension_id, &version).await?;
    let preview = preview::Preview::create(&cache_dir(&app)?)?;
    let staging_dir = preview.bundle();
    let zip_path = preview.archive();

    // 管线主体；任一步失败 → 清理 staging + 临时 zip（prepare 无审计事件）。
    let prepared = async {
        if version_entry.size == 0 || version_entry.size > MAX_DOWNLOAD_BYTES {
            return Err(AppError::invalid_input("Invalid declared package size"));
        }
        super::capacity::require(
            super::capacity::available(&staging_dir)?,
            version_entry.size,
        )?;
        // 步骤 3：下载（content-length 预检 + 流式上限，支持私有 GitHub Release 鉴权）。
        if official {
            let raw =
                super::center::bytes(&version_entry.sha256, "package", Some(&revision)).await?;
            fs::write(&zip_path, &*raw)?;
        } else {
            let mut response = download_market_asset_response(
                &version_entry.download_url,
                std::time::Duration::from_secs(300),
                github_token.as_deref().map(String::as_str),
            )
            .await?;
            if !response.status().is_success() {
                return Err(AppError::internal(format!(
                    "download {}: HTTP {}",
                    version_entry.download_url,
                    response.status()
                )));
            }
            if let Some(length) = response.content_length() {
                if length != version_entry.size {
                    return Err(AppError::forbidden_path(format!(
                        "download differs from declared size (content-length {length})"
                    )));
                }
            }
            let mut downloaded: u64 = 0;
            let mut zip_file = fs::File::create(&zip_path)
                .map_err(|e| AppError::io(format!("create temp zip: {e}")))?;
            use std::io::Write as _;
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|e| AppError::internal(format!("read download chunk: {e}")))?
            {
                downloaded += chunk.len() as u64;
                if downloaded > version_entry.size {
                    return Err(AppError::forbidden_path(
                        "download exceeds size limit (possible malicious archive)",
                    ));
                }
                zip_file
                    .write_all(&chunk)
                    .map_err(|e| AppError::io(format!("write temp zip: {e}")))?;
            }
            drop(zip_file);
        }

        // 步骤 4-9：整包校验 → 解压 → manifest/签名/完整性（可测核心）。
        let manifest = verify_staged_package(
            &zip_path,
            &staging_dir,
            &extension_id,
            &version,
            version_entry,
            &host_version,
            None,
            official,
        )?;
        source.check(&current_source(&app)?)?;
        Ok(manifest)
    }
    .await;

    // 收尾：清理（成功时 zip 可删；失败时预览目录一并清理）。
    let _ = fs::remove_file(&zip_path);
    match prepared {
        Ok(manifest) => {
            let _guard = SETTINGS_WRITE.lock().await;
            source.check(&current_source(&app)?)?;
            let review_id = preview.id.clone();
            let source_location = source.base.clone();
            let added_commands = baseline.added(&manifest.acl.commands);
            REVIEW.replace(Some((
                preview,
                InstallReview {
                    revision: revision.clone(),
                    baseline,
                    entry: entry.clone(),
                    claim_required,
                    receipt,
                    manifest: manifest.clone(),
                    id: extension_id.clone(),
                    version: version.clone(),
                    source,
                },
            )))?;
            Ok(MarketInstallPreview {
                added_commands,
                catalog_revision: revision,
                package_sha256: version_entry.sha256.clone(),
                platforms: manifest
                    .platforms
                    .clone()
                    .unwrap_or_else(|| vec!["macos".into(), "windows".into()]),
                host_requirement: manifest.engines.bench.clone(),
                payload_bytes: manifest.files.iter().map(|file| file.size).sum(),
                review_id,
                source_location,
                claim_required,
                requirements,
                id: manifest.id.clone(),
                version: manifest.version.clone(),
                display_en: manifest.display_name("en").to_string(),
                display_zh: manifest.display.zh.clone(),
                publisher_name: entry.publisher.as_ref().map(|p| p.name.clone()),
                size_bytes: version_entry.size,
                acl_commands: manifest.acl.commands.clone(),
            })
        }
        Err(error) => {
            audit::record(
                &app,
                AuditEvent::VerifyFail,
                &extension_id,
                Some(&version),
                Some(&error.message),
            );
            Err(error)
        }
    }
}

/// 安装第二步（spec §6.1 步骤 10-11，用户在信任弹窗确认后调用）：
/// 重新校验预览产物 → 版本单调性 → 原子落位 → 审计 install。
#[tauri::command]
pub async fn ext_market_commit(
    app: AppHandle,
    extension_id: String,
    version: String,
    requirements_accepted: bool,
    review_id: String,
    claim_accepted: bool,
) -> AppResult<()> {
    let _guard = super::mutation_guard()?;
    let (preview, mut review) = REVIEW
        .claim(&review_id)?
        .filter(|(_, r)| {
            requirements_accepted
                && (!r.claim_required || claim_accepted)
                && r.id == extension_id
                && r.version == version
        })
        .ok_or_else(|| AppError::invalid_input("Review runtime requirements before installing"))?;
    review.source.check(&current_source(&app)?)?;
    // Do not hold the settings lock over network I/O. Recheck the generation before promotion.
    let (latest, source, _) = fetch_registry(&app).await?;
    review.source.check(&source)?;
    check_review_entry(
        &latest.doc,
        &review.entry,
        &version,
        &review.revision,
        &latest.revision,
    )?;
    super::runtime::require(&extension_id, &version).await?;
    let _settings = SETTINGS_WRITE.lock().await;
    review.source.check(&current_source(&app)?)?;
    if !super::manifest::is_valid_extension_id(&extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    if !super::manifest::is_valid_semver(&version) {
        return Err(AppError::invalid_input(format!(
            "invalid extension version `{version}`"
        )));
    }
    let staging_dir = preview.bundle();
    let result = async {
        let manifest_path = staging_dir.join(MANIFEST_FILE);
        if !manifest_path.is_file() {
            return Err(AppError::not_found(
                "install preview expired — prepare again".to_string(),
            ));
        }
        let manifest_text = fs::read_to_string(&manifest_path)
            .map_err(|e| AppError::invalid_input(format!("read staged manifest: {e}")))?;
        let manifest = ExtensionManifest::parse(&manifest_text)?;
        if manifest != review.manifest || manifest.id != extension_id || manifest.version != version
        {
            return Err(AppError::forbidden_path(
                "staged manifest does not match the requested install",
            ));
        }
        manifest.ensure_supported_host()?;
        let host_version = app.package_info().version.to_string();
        if !manifest.satisfies_engines(&host_version) {
            return Err(AppError::unsupported(format!(
                "extension `{}` requires bench {}, current host is {host_version}",
                manifest.id, manifest.engines.bench
            )));
        }
        let canonical = signature::canonical_manifest_text(&manifest_text)?;
        review.receipt.manifest_hash = Some(records::digest(&canonical));
        review.receipt.verify_open(&manifest, &canonical)?;
        integrity::verify_bundle_integrity(&staging_dir, &manifest)?;
        records::check_version_monotonic(&app, &manifest.id, &manifest.version)?;

        let installed_dir = installed_extension_dir(&app, &extension_id).ok_or_else(|| {
            AppError::invalid_input(format!("invalid extension id `{extension_id}`"))
        })?;
        if Baseline::capture(&app, &installed_dir, &extension_id)? != review.baseline {
            return Err(AppError::new(
                "MARKET_ENTRY_CHANGED",
                "Installed state changed. Review again.",
            ));
        }
        if review.receipt.needs_claim(
            &app,
            installed_dir
                .try_exists()
                .map_err(|e| AppError::io(e.to_string()))?,
        )? != review.claim_required
        {
            return Err(AppError::new(
                "MARKET_BINDING_CONFLICT",
                "Installation changed after review.",
            ));
        }
        let extensions_root = installed_dir
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| AppError::internal("resolve extensions root failed"))?;
        let final_dir = extensions_root.join(&extension_id);
        let _activation = super::activation::guard()?;
        super::commands::stop_extension(&app, &extension_id)?;
        extraction::promote_staged_bundle(&staging_dir, &final_dir, || {
            review
                .receipt
                .persist_reviewed(&app, review.claim_required && claim_accepted)
        })?;
        super::activation::retired(&final_dir);
        if let Ok(marker) = records::removal_marker(&app, &extension_id) {
            let _ = fs::remove_file(marker);
        }
        audit::record(
            &app,
            AuditEvent::Install,
            &manifest.id,
            Some(&manifest.version),
            Some("market"),
        );
        Ok(())
    }
    .await;

    drop(preview);
    if let Err(error) = result {
        audit::record(
            &app,
            AuditEvent::VerifyFail,
            &extension_id,
            Some(&version),
            Some(&error.message),
        );
        return Err(error);
    }
    Ok(())
}

/// 诊断数据（插件中心诊断面板用）：审计日志 + 插件运行时诊断的最近条目。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionDiagnostics {
    pub audit: Vec<String>,
    pub runtime: Vec<String>,
}

/// 读取插件子系统诊断（宿主窗口专用；未加入 ext 网关白名单；返回前脱敏）。
#[tauri::command]
pub fn ext_diagnostics(app: AppHandle) -> AppResult<ExtensionDiagnostics> {
    let audit_lines = audit::read_recent(&app, 200)?
        .into_iter()
        .map(|line| super::lifecycle::sanitize_diagnostic_line(&line))
        .collect();
    let runtime_path = app
        .path()
        .app_data_dir()
        .map(|dir| dir.join(super::commands::POC_RESULT_FILE))
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    let runtime = match fs::read_to_string(&runtime_path) {
        Ok(text) => {
            let lines: Vec<String> = text
                .lines()
                .map(super::lifecycle::sanitize_diagnostic_line)
                .collect();
            let start = lines.len().saturating_sub(200);
            lines[start..].to_vec()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(AppError::io(format!("read diagnostics: {e}"))),
    };
    Ok(ExtensionDiagnostics {
        audit: audit_lines,
        runtime,
    })
}

/// 安装管线核心（步骤 4-9，纯文件系统 + 密码学，无 AppHandle —— 便于单测）：
///
/// 4. 整包 sha256 + size 与 registry 声明比对；
/// 5. 安全解压到 `staging_dir`（必须为空或不存在）；
/// 6. manifest v2 校验 + `id`/`version` 与请求绑定 + distribution=market；
/// 7. engines 兼容；
/// 8. market 签名（canonical 文本 + trusted comment）；
/// 9. 逐文件完整性。
///
/// 返回解析后的 manifest（供调用方做水位记录）。
#[allow(clippy::too_many_arguments)] // 校验管线参数均为必要上下文（registry 绑定 + 环境覆盖）
pub(super) fn verify_staged_package(
    zip_path: &Path,
    staging_dir: &Path,
    extension_id: &str,
    version: &str,
    version_entry: &RegistryVersion,
    host_version: &str,
    pubkey_override: Option<&str>,
    official_source: bool,
) -> AppResult<ExtensionManifest> {
    // 步骤 4：整包 sha256 + size。
    let (hash, size) = sha256_and_size(zip_path)?;
    if size != version_entry.size {
        return Err(AppError::invalid_input(format!(
            "downloaded package size mismatch (registry {}, got {size})",
            version_entry.size
        )));
    }
    if hash != version_entry.sha256 {
        return Err(AppError::forbidden_path(
            "downloaded package sha256 mismatch (corrupted or tampered)",
        ));
    }

    // 步骤 5：安全解压到 staging（目标必须为空 —— staging 全新创建）。
    extraction::extract_extension_zip(zip_path, staging_dir, &ExtractLimits::default())?;

    // 步骤 6：manifest v2 校验 + 与请求绑定。
    let manifest_text = fs::read_to_string(staging_dir.join(MANIFEST_FILE))
        .map_err(|e| AppError::invalid_input(format!("read staged manifest: {e}")))?;
    let manifest = ExtensionManifest::parse(&manifest_text)?;
    if manifest.id != extension_id {
        return Err(AppError::forbidden_path(format!(
            "staged manifest id `{}` does not match requested `{extension_id}`",
            manifest.id
        )));
    }
    if manifest.version != version {
        return Err(AppError::forbidden_path(format!(
            "staged manifest version `{}` does not match requested `{version}`",
            manifest.version
        )));
    }
    // registry 分发的产物必须是 market 形态（bundled 由应用包内分发）。
    if manifest.distribution != ExtensionDistribution::Market {
        return Err(AppError::forbidden_path(
            "registry package manifest must declare distribution `market`",
        ));
    }
    manifest.ensure_supported_host()?;

    // 步骤 7：engines。
    if !manifest.satisfies_engines(host_version) {
        return Err(AppError::unsupported(format!(
            "extension `{}` requires bench {}, current host is {host_version}",
            manifest.id, manifest.engines.bench
        )));
    }

    // 步骤 8：签名（canonical 文本 + trusted comment）。
    let canonical = signature::canonical_manifest_text(&manifest_text)?;
    match pubkey_override {
        // 测试 / selfhost 注入公钥路径。
        Some(pubkey) => {
            signature::verify_signature_with(&manifest, &canonical, Some(pubkey), false)?
        }
        // 官方默认源（P5）：registry.json 由官方 org 托管（https + sha256 + files
        // 清单双通道完整性），官方条目免 minisign；第三方 registry 一律强制验签。
        None if official_source => {}
        None => signature::verify_distribution_signature(&manifest, &canonical)?,
    }

    // 步骤 9：逐文件完整性。
    integrity::verify_bundle_integrity(staging_dir, &manifest)?;
    Ok(manifest)
}

/// 流式计算文件 sha256 + 大小（与 integrity 模块一致的 hex 规则）。
pub(super) fn sha256_and_size(path: &Path) -> AppResult<(String, u64)> {
    let mut file =
        fs::File::open(path).map_err(|e| AppError::io(format!("open {}: {e}", path.display())))?;
    use std::io::Read as _;
    let mut hasher = sha2::Sha256::new();
    let mut size: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| AppError::io(format!("read {}: {e}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += read as u64;
    }
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    Ok((hex, size))
}

#[cfg(test)]
mod release_checks;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    /// 与 signature.rs 同源的确定性测试公钥（seed 全 0x07，仅测试用）。
    const PIPELINE_PUBKEY: &str = "untrusted comment: bench test key\nRWQBAgMEBQYHCOpKbGPinFIKvvVQexMuxfmVR3auvr57kkIe6mkURtIs";

    /// market 产物 manifest（fixture 3：签名对象 = 删 signature 后键升序紧凑 JSON，
    /// files 指向内容为 "test" 的 index.html）。
    const PIPELINE_MANIFEST: &str = r#"{
  "id": "fake-ext",
  "version": "1.0.0",
  "schemaVersion": 2,
  "display": { "en": "Fake Ext" },
  "distribution": "market",
  "entry": { "index": "index.html" },
  "acl": { "commands": [] },
  "engines": { "bench": "*" },
  "files": [
    { "path": "index.html", "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08", "size": 4 }
  ],
  "signature": "untrusted comment: bench test sig\nRUQBAgMEBQYHCEBrRau//nbRO+afsKe966zXO5HvL25WTHSyPlEDVa9Xh2sPHyu0JPVvKeOG7jwpaSFImZHcUbJ8aRSauSXTvAo=\ntrusted comment: fake-ext@1.0.0\nIMRjs1pxhOrlYHZUrCJk+Ou6htk77gEwX66NzVZvR2RpyPQ/9VI8QCJ/8bET4l9qOprMMfeW2xDOHmI+9hCbCg==\n"
}"#;

    #[test]
    fn offline_cache_fallback_eligibility_and_snapshot_loading() {
        // Transient network / timeout / HTTP errors allow offline snapshot fallback.
        for code in ["EXTENSION_MARKET_TIMEOUT", "MARKET_INDEX_HTTP"] {
            assert!(
                is_offline_cache_fallback_eligible(code),
                "`{code}` should allow offline fallback"
            );
        }
        // Auth, vault lock, config, private-index, and source-change errors MUST NOT fall back.
        for code in [
            "INTERNAL",
            "MARKET_INDEX_MISSING",
            "INVALID_INPUT",
            "FORBIDDEN_PATH",
            "EXTENSION_REGISTRY_TOO_LARGE",
            "MARKET_REDIRECT",
            "VAULT_LOCKED",
            "VAULT_CONFIG_INVALID",
            "MARKET_SOURCE_CHANGED",
            "MARKET_INDEX_PRIVATE",
            "MARKET_AUTH_REQUIRED",
            "MARKET_AUTH_INVALID",
            "MARKET_AUTH_DENIED",
            "MARKET_AUTH_NOT_FOUND",
        ] {
            assert!(
                !is_offline_cache_fallback_eligible(code),
                "`{code}` must NOT fall back to offline cache"
            );
        }

        let cache_root = temp_root("offline-fallback");
        let public_source = MarketSource {
            id: "public-src".into(),
            builtin: false,
            base: "https://example.org/public-catalog".into(),
            generation: 1,
        };
        let location = records::digest(&public_source.base);
        let raw_v1 = r#"{
            "schemaVersion": 1,
            "updatedAt": "2026-09-08T00:00:00Z",
            "extensions": [{
                "id": "demo-ext",
                "display": { "en": "Demo" },
                "versions": [{
                    "version": "1.0.0",
                    "engines": { "bench": "*" },
                    "downloadUrl": "https://cdn.example.com/demo-1.0.0.zip",
                    "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
                    "size": 100
                }]
            }]
        }"#;
        let rev1 = records::digest(raw_v1);
        offline_cache::save_snapshot(
            &cache_root,
            &public_source.id,
            &location,
            &rev1,
            1_700_000_000,
            raw_v1,
            &["demo-ext"],
        )
        .unwrap();

        let (doc, fetched_at, stale, unread) =
            load_offline_fallback(&cache_root, &public_source, &location, 1_700_000_060)
                .expect("public fallback loads");
        assert_eq!(doc.extensions.len(), 1);
        assert_eq!(fetched_at, 1_700_000_000);
        assert!(!stale);
        assert!(unread.is_empty());

        let (_, _, stale_later, _) =
            load_offline_fallback(&cache_root, &public_source, &location, 1_700_002_000)
                .expect("stale snapshot still loads read-only");
        assert!(stale_later);

        // Built-in encrypted source must never use a plaintext snapshot.
        let private_source = MarketSource {
            id: "public-src".into(),
            builtin: true,
            base: registry::OFFICIAL_REGISTRY_URL.into(),
            generation: 1,
        };
        assert!(
            load_offline_fallback(&cache_root, &private_source, &location, 1_700_000_060).is_none()
        );
        let _ = fs::remove_dir_all(&cache_root);
    }

    #[test]
    fn custom_alias_cannot_claim_official_status_or_disable_legacy_installations() {
        let mut source = MarketSource {
            id: "custom".into(),
            builtin: false,
            base: registry::OFFICIAL_REGISTRY_URL.into(),
            generation: 1,
        };
        assert!(!official_channel(&source));
        assert!(!may_apply_revocation(&source, false));
        assert!(may_apply_revocation(&source, true));
        source.builtin = true;
        assert!(official_channel(&source));
        assert!(may_apply_revocation(&source, false));
    }

    #[test]
    fn custom_catalog_access_does_not_suggest_organization_credentials() {
        for (status, code) in [
            (401, "MARKET_INDEX_PRIVATE"),
            (403, "MARKET_INDEX_PRIVATE"),
            (404, "MARKET_INDEX_MISSING"),
            (503, "MARKET_INDEX_HTTP"),
        ] {
            assert_eq!(
                check_public_status(reqwest::StatusCode::from_u16(status).unwrap())
                    .unwrap_err()
                    .code,
                code
            );
        }
    }

    #[test]
    #[ignore = "requires a local official registry, matching release ZIP and fresh staging path"]
    fn verify_official_release_archive() {
        super::release_checks::verify_release();
    }

    #[test]
    fn review_rejects_changed_removed_duplicate_and_revoked_entries() {
        let mut doc: RegistryDoc = serde_json::from_value(serde_json::json!({
            "schemaVersion":1,"extensions":[{"id":"sample","display":{"en":"Sample"},
            "versions":[{"version":"1.0.0","size":124,"sha256":"a".repeat(64),
            "engines":{"bench":"*"},"downloadUrl":"https://example.org/plugin.zip"}]}]
        }))
        .unwrap();
        let entry = doc.extensions[0].clone();
        let valid = |doc: &RegistryDoc| check_review_entry(doc, &entry, "1.0.0", "a", "a").is_ok();
        assert_eq!(
            check_review_entry(&doc, &entry, "1.0.0", "a", "b")
                .unwrap_err()
                .code,
            "MARKET_ENTRY_CHANGED"
        );
        assert!(valid(&doc));
        doc.extensions[0].versions[0].sha256 = "b".repeat(64);
        assert!(!valid(&doc));
        doc.extensions.clear();
        assert!(!valid(&doc));
        doc.extensions.extend([entry.clone(), entry.clone()]);
        assert!(!valid(&doc));
        doc.extensions.pop();
        doc.revoked.push(
            serde_json::from_value(serde_json::json!({
                "id":"sample","versions":"*","reason":"withdrawn"
            }))
            .unwrap(),
        );
        assert!(!valid(&doc));
    }

    #[test]
    fn catalog_validator_is_bound_to_generation_endpoint_and_auth() {
        let source = MarketSource {
            id: "alpha".into(),
            builtin: false,
            base: "https://example.org".into(),
            generation: 2,
        };
        let endpoint = "https://example.org/registry.json";
        let cached = CatalogSnapshot {
            source: source.clone(),
            endpoint: endpoint.into(),
            authenticated: false,
            tag: reqwest::header::HeaderValue::from_static("\"revision-1\""),
            doc: ValidatedCatalog {
                revision: "sample".into(),
                raw_json: None,
                doc: RegistryDoc {
                    schema_version: 1,
                    updated_at: None,
                    extensions: vec![],
                    revoked: vec![],
                },
            },
        };
        assert!(cached.matches(&source, endpoint, false));
        assert!(!cached.matches(&source, endpoint, true));
        assert!(!cached.matches(&source, "https://example.net/registry.json", false));
        assert!(!cached.matches(
            &MarketSource {
                generation: 3,
                ..source.clone()
            },
            endpoint,
            false
        ));
        assert!(!cached.matches(
            &MarketSource {
                id: "beta".into(),
                ..source
            },
            endpoint,
            false
        ));
    }

    #[test]
    fn market_redirects_are_reparsed_and_revalidated() {
        let current = Url::parse("https://cdn.example.com/packages/extension.zip")
            .expect("valid current URL");
        assert_eq!(
            next_market_redirect_url(&current, "../releases/extension.zip")
                .expect("relative HTTPS redirect is allowed")
                .as_str(),
            "https://cdn.example.com/releases/extension.zip"
        );
        for location in [
            "http://cdn.example.com/insecure.zip",
            "https://127.0.0.1/private.zip",
            "https://user:secret@cdn.example.com/private.zip",
        ] {
            assert_eq!(
                next_market_redirect_url(&current, location)
                    .unwrap_err()
                    .code,
                "FORBIDDEN_PATH",
                "expected redirect to be refused: {location}"
            );
        }
    }

    #[test]
    fn market_proxy_routing_matches_system_proxy_rules() {
        let url = Url::parse("https://raw.githubusercontent.com/kindred-plugin-market/plugin-market/main/registry.json")
            .expect("valid market URL");
        let proxied = Matcher::builder().https("http://127.0.0.1:1082").build();
        let intercept = market_proxy_intercept(&url, &proxied)
            .expect("URL can be routed")
            .expect("system HTTPS proxy should be selected");
        assert!(intercept.uri().to_string().contains("127.0.0.1:1082"));
        assert!(reqwest_market_proxy(&intercept).is_ok());

        let bypassed = Matcher::builder()
            .https("http://127.0.0.1:1082")
            .no("raw.githubusercontent.com")
            .build();
        assert!(market_proxy_intercept(&url, &bypassed)
            .expect("URL can be routed")
            .is_none());

        let direct = Matcher::builder().build();
        assert!(market_proxy_intercept(&url, &direct)
            .expect("URL can be routed")
            .is_none());
    }

    #[test]
    fn market_proxy_preserves_socks_credentials_without_logging_them() {
        let url = Url::parse("https://cdn.example.com/extension.zip").expect("valid URL");
        let matcher = Matcher::builder()
            .https("socks5h://qa-user:qa-secret@127.0.0.1:1082")
            .build();
        let intercept = market_proxy_intercept(&url, &matcher)
            .expect("URL can be routed")
            .expect("configured SOCKS proxy should be selected");
        assert!(!format!("{intercept:?}").contains("qa-secret"));
        assert!(reqwest_market_proxy(&intercept).is_ok());
    }

    #[test]
    fn registry_body_limit_counts_across_chunks_and_rejects_before_append() {
        let mut body = Vec::new();
        append_registry_chunk(&mut body, b"abc", 4).expect("first chunk fits");
        assert_eq!(body, b"abc");
        assert_eq!(
            append_registry_chunk(&mut body, b"de", 4).unwrap_err().code,
            "EXTENSION_REGISTRY_TOO_LARGE"
        );
        assert_eq!(body, b"abc");
    }

    #[test]
    fn market_deadline_budget_decreases_and_expires() {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
        let first = remaining_market_timeout(deadline).expect("initial budget exists");
        std::thread::sleep(std::time::Duration::from_millis(10));
        let second = remaining_market_timeout(deadline).expect("remaining budget exists");
        assert!(
            second < first,
            "redirect hops must share one decreasing budget"
        );
        let expired_deadline = tokio::time::Instant::now();
        assert_eq!(
            remaining_market_timeout(expired_deadline).unwrap_err().code,
            "EXTENSION_MARKET_TIMEOUT"
        );
    }

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    pub(super) fn temp_root(tag: &str) -> PathBuf {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bench-ext-market-{tag}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    /// 组装插件 zip（manifest + index.html 内容可变，便于构造校验用例）。
    fn build_zip(tag: &str, index_html: &[u8]) -> (PathBuf, String, u64) {
        build_zip_with_manifest(tag, index_html, PIPELINE_MANIFEST)
    }

    fn build_zip_with_manifest(
        tag: &str,
        index_html: &[u8],
        manifest_json: &str,
    ) -> (PathBuf, String, u64) {
        let root = temp_root(tag);
        let zip_path = root.join("plugin.zip");
        {
            let file = fs::File::create(&zip_path).expect("create zip");
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("manifest.json", zip::write::SimpleFileOptions::default())
                .expect("start manifest");
            writer
                .write_all(manifest_json.as_bytes())
                .expect("write manifest");
            writer
                .start_file("index.html", zip::write::SimpleFileOptions::default())
                .expect("start index");
            writer.write_all(index_html).expect("write index");
            writer.finish().expect("finish zip");
        }
        let (hash, size) = sha256_and_size(&zip_path).expect("hash zip");
        (zip_path, hash, size)
    }

    #[test]
    fn require_complete_version_matched_notice() {
        let mut entry: RegistryEntry = serde_json::from_str(r#"{"id":"sample","display":{"en":"Sample"},"description":{"en":"Example","requirements":{"version":"1.0.0","zh":"无需依赖","en":"No dependencies"}}}"#).unwrap();
        assert!(runtime_notice(&entry, "1.0.0").is_some());
        assert!(runtime_notice(&entry, "1.0.1").is_none());
        entry
            .description
            .as_mut()
            .unwrap()
            .requirements
            .as_mut()
            .unwrap()
            .zh
            .clear();
        assert!(runtime_notice(&entry, "1.0.0").is_none());
        entry.description = None;
        assert!(runtime_notice(&entry, "1.0.0").is_none());
    }

    fn registry_version(hash: &str, size: u64) -> RegistryVersion {
        RegistryVersion {
            version: "1.0.0".into(),
            engines: super::super::registry::RegistryEngines { bench: "*".into() },
            download_url: "https://cdn.example.com/fake-ext-1.0.0.zip".into(),
            sha256: hash.into(),
            size,
            published_at: None,
            yanked: false,
        }
    }

    #[test]
    fn pipeline_rejects_package_for_another_host_platform() {
        let unsupported_platform = if super::super::manifest::host_platform() == "macos" {
            "windows"
        } else {
            "macos"
        };
        let manifest_json = PIPELINE_MANIFEST.replace(
            "\"engines\"",
            &format!("\"platforms\": [\"{unsupported_platform}\"], \"engines\""),
        );
        let (zip_path, hash, size) = build_zip_with_manifest("platform", b"test", &manifest_json);
        let entry = registry_version(&hash, size);
        let staging = temp_root("platform").join("staging");
        let err = verify_staged_package(
            &zip_path,
            &staging,
            "fake-ext",
            "1.0.0",
            &entry,
            "1.30.0",
            Some(PIPELINE_PUBKEY),
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "UNSUPPORTED");
        assert!(err
            .message
            .contains(super::super::manifest::host_platform()));
        fs::remove_dir_all(zip_path.parent().unwrap()).ok();
    }

    #[test]
    fn pipeline_accepts_valid_signed_package() {
        let (zip_path, hash, size) = build_zip("valid", b"test");
        let entry = registry_version(&hash, size);
        let staging = temp_root("valid").join("staging");
        let manifest = verify_staged_package(
            &zip_path,
            &staging,
            "fake-ext",
            "1.0.0",
            &entry,
            "1.30.0",
            Some(PIPELINE_PUBKEY),
            false,
        )
        .expect("valid package passes full pipeline");
        assert_eq!(manifest.id, "fake-ext");
        assert!(staging.join("index.html").is_file());
        fs::remove_dir_all(zip_path.parent().unwrap()).ok();
    }

    #[test]
    fn pipeline_rejects_whole_package_sha_mismatch() {
        let (zip_path, hash, size) = build_zip("sha", b"test");
        // registry 声明的整包哈希与实际不符（传输损坏 / 内容投喂）。
        let entry = registry_version(
            "1111111111111111111111111111111111111111111111111111111111111111",
            size,
        );
        let staging = temp_root("sha").join("staging");
        let err = verify_staged_package(
            &zip_path,
            &staging,
            "fake-ext",
            "1.0.0",
            &entry,
            "1.30.0",
            Some(PIPELINE_PUBKEY),
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "FORBIDDEN_PATH");
        assert!(err.message.contains("sha256 mismatch"));
        let _ = hash;
        fs::remove_dir_all(zip_path.parent().unwrap()).ok();
    }

    #[test]
    fn pipeline_rejects_tampered_content_despite_valid_signature() {
        // 同字节数篡改 index.html（"xxxx"）：整包哈希随 zip 重算一致，
        // 但 manifest.files 的逐文件 sha256 不再匹配 → 步骤 9 拒绝。
        let (zip_path, hash, size) = build_zip("tamper", b"xxxx");
        let entry = registry_version(&hash, size);
        let staging = temp_root("tamper").join("staging");
        let err = verify_staged_package(
            &zip_path,
            &staging,
            "fake-ext",
            "1.0.0",
            &entry,
            "1.30.0",
            Some(PIPELINE_PUBKEY),
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "FORBIDDEN_PATH");
        assert!(err.message.contains("sha256 mismatch"));
        fs::remove_dir_all(zip_path.parent().unwrap()).ok();
    }

    #[test]
    fn pipeline_rejects_version_binding_mismatch() {
        let (zip_path, hash, size) = build_zip("bind", b"test");
        let entry = registry_version(&hash, size);
        let staging = temp_root("bind").join("staging");
        // 请求版本与 manifest 版本不一致（防目录/条目错位投喂）。
        let err = verify_staged_package(
            &zip_path,
            &staging,
            "fake-ext",
            "0.9.0",
            &entry,
            "1.30.0",
            Some(PIPELINE_PUBKEY),
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "FORBIDDEN_PATH");
        assert!(err.message.contains("does not match requested"));
        fs::remove_dir_all(zip_path.parent().unwrap()).ok();
    }
}

#[cfg(test)]
mod github_access_tests {
    use super::*;
    #[test]
    fn only_official_org_can_receive_credentials() {
        assert_eq!(contents_api("https://raw.githubusercontent.com/kindred-plugin-market/plugin-market/main/registry.json").as_deref(),Some("https://api.github.com/repos/kindred-plugin-market/plugin-market/contents/registry.json?ref=main"));
        for url in [
            "https://raw.githubusercontent.com/other/plugin-market/main/registry.json",
            "https://example.org/kindred-plugin-market/plugin-market/main/registry.json",
            "https://raw.githubusercontent.com/kindred-plugin-market/plugin-market/main/file?key=1",
        ] {
            assert!(contents_api(url).is_none());
        }
        for url in [
            "https://api.github.com/repos/kindred-plugin-market-test/repo",
            "https://api.github.com:8888/repos/kindred-plugin-market/repo",
            "https://github.com/repos/kindred-plugin-market/repo",
        ] {
            assert!(!is_org_api(&Url::parse(url).unwrap()));
        }
        assert!(is_org_api(&Url::parse("https://api.github.com/repos/kindred-plugin-market/command-market/contents/rules.json").unwrap()));
        assert!(!needs_access(reqwest::StatusCode::OK));
        assert!(needs_access(reqwest::StatusCode::NOT_FOUND));
    }
}

#[cfg(test)]
mod anonymous_retry_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    #[test]
    fn retryable_status_codes_are_limited_to_transient_edge_errors() {
        for status in [
            reqwest::StatusCode::TOO_MANY_REQUESTS,
            reqwest::StatusCode::BAD_GATEWAY,
            reqwest::StatusCode::SERVICE_UNAVAILABLE,
            reqwest::StatusCode::GATEWAY_TIMEOUT,
        ] {
            assert!(is_retryable_anonymous_status(status));
        }
        for status in [
            reqwest::StatusCode::OK,
            reqwest::StatusCode::BAD_REQUEST,
            reqwest::StatusCode::UNAUTHORIZED,
            reqwest::StatusCode::FORBIDDEN,
            reqwest::StatusCode::NOT_FOUND,
            reqwest::StatusCode::INTERNAL_SERVER_ERROR,
        ] {
            assert!(!is_retryable_anonymous_status(status));
        }
    }

    #[test]
    fn retry_delay_clamps_retry_after_and_backs_off() {
        assert_eq!(
            anonymous_retry_delay(0, None),
            std::time::Duration::from_millis(300)
        );
        assert_eq!(
            anonymous_retry_delay(1, None),
            std::time::Duration::from_millis(900)
        );
        assert_eq!(
            anonymous_retry_delay(0, Some("0")),
            ANONYMOUS_RETRY_MIN_DELAY
        );
        assert_eq!(
            anonymous_retry_delay(0, Some("2")),
            std::time::Duration::from_secs(2)
        );
        assert_eq!(
            anonymous_retry_delay(0, Some("120")),
            ANONYMOUS_RETRY_MAX_DELAY
        );
        assert_eq!(
            anonymous_retry_delay(0, Some("not-a-number")),
            std::time::Duration::from_millis(300)
        );
    }

    #[tokio::test]
    async fn retries_transient_503_until_success() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = attempts.clone();
        let data =
            run_with_anonymous_retry(std::time::Duration::from_secs(5), 3, move |_timeout| {
                let n = attempts_ref.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    if n < 3 {
                        Err(AnonymousFetchAttemptError::Retryable {
                            error: AppError::new(
                                "V2_HTTP_ERROR",
                                "Encrypted source returned HTTP 503",
                            ),
                            retry_after: Some("0".to_string()),
                        })
                    } else {
                        Ok(b"ciphertext".to_vec())
                    }
                }
            })
            .await
            .expect("should recover on third attempt");
        assert_eq!(data, b"ciphertext");
        assert_eq!(attempts.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn does_not_retry_fatal_errors() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = attempts.clone();
        let err = run_with_anonymous_retry::<Vec<u8>, _, _>(
            std::time::Duration::from_secs(5),
            3,
            move |_timeout| {
                attempts_ref.fetch_add(1, Ordering::SeqCst);
                async {
                    Err(AnonymousFetchAttemptError::Fatal(AppError::new(
                        "V2_HTTP_ERROR",
                        "Encrypted source returned HTTP 404",
                    )))
                }
            },
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, "V2_HTTP_ERROR");
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn stops_after_max_attempts_or_exhausted_budget() {
        let attempts = Arc::new(AtomicUsize::new(0));
        let attempts_ref = attempts.clone();
        let err = run_with_anonymous_retry::<Vec<u8>, _, _>(
            std::time::Duration::from_secs(5),
            3,
            move |_timeout| {
                attempts_ref.fetch_add(1, Ordering::SeqCst);
                async {
                    Err(AnonymousFetchAttemptError::Retryable {
                        error: AppError::new("V2_HTTP_ERROR", "Encrypted source returned HTTP 503"),
                        retry_after: Some("0".to_string()),
                    })
                }
            },
        )
        .await
        .unwrap_err();
        assert_eq!(err.code, "V2_HTTP_ERROR");
        assert_eq!(attempts.load(Ordering::SeqCst), 3);

        // Remaining budget shorter than retry delay returns the upstream error without sleeping.
        let budget_attempts = Arc::new(AtomicUsize::new(0));
        let budget_ref = budget_attempts.clone();
        let budget_err = run_with_anonymous_retry::<Vec<u8>, _, _>(
            std::time::Duration::from_millis(50),
            3,
            move |_timeout| {
                budget_ref.fetch_add(1, Ordering::SeqCst);
                async {
                    Err(AnonymousFetchAttemptError::Retryable {
                        error: AppError::new("V2_HTTP_ERROR", "Encrypted source returned HTTP 503"),
                        retry_after: Some("1".to_string()),
                    })
                }
            },
        )
        .await
        .unwrap_err();
        assert_eq!(budget_err.code, "V2_HTTP_ERROR");
        assert_eq!(budget_attempts.load(Ordering::SeqCst), 1);
    }
}
