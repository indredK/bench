//! 私有插件市场源与本地 PIN 锁（Private Vault）。
//!
//! 安全边界：
//! - 真正的私有仓库访问控制依赖用户本机存入系统 Keychain 的 GitHub Fine-grained PAT，
//!   公开安装包绝不内置任何 Token 或私有索引地址；
//! - 本地 PIN 锁（正式版由 Actions 配置，加盐 SHA-256 哈希落盘）用于锁定本机私有插件中心入口，
//!   防止未解锁时加载私有源或展示私有插件；
//! - 所有命令仅允许主窗口调用，不加入 `EXTENSION_ALLOWED_COMMANDS`。

use std::{
    fs,
    path::PathBuf,
    sync::{OnceLock, RwLock},
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, Runtime};
use zeroize::Zeroizing;

use crate::error::{AppError, AppResult};

use super::registry;

const VAULT_CONFIG_FILE: &str = "extension-private-vault.json";
const VAULT_SCHEMA_VERSION: u32 = 1;
const DEFAULT_PIN: &str = "1111";
const PAT_KEYRING_ACCOUNT: &str = "github-pat.v1";
const MAX_FAILED_ATTEMPTS: u32 = 5;
const LOCKOUT_DURATION: Duration = Duration::from_secs(30);

/// 落盘配置（不含明文 PIN、不含 PAT）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistrySource {
    Default,
    Private,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrivateVaultConfig {
    schema_version: u32,
    pin_salt_b64: String,
    pin_hash_hex: String,
    #[serde(default)]
    has_custom_pin: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    registry_url: Option<String>,
    registry_source: Option<RegistrySource>,
    #[serde(default)]
    registry_urls: Vec<String>,
}

fn display_url(raw: &str) -> Option<String> {
    let parsed = url::Url::parse(raw).ok()?;
    (parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.query().is_none()
        && parsed.fragment().is_none())
    .then(|| raw.to_owned())
}

impl PrivateVaultConfig {
    fn source(&self) -> RegistrySource {
        self.registry_source
            .unwrap_or(if self.registry_url.is_some() {
                RegistrySource::Custom
            } else {
                RegistrySource::Default
            })
    }

    fn active_url(&self) -> AppResult<Option<String>> {
        match self.source() {
            RegistrySource::Default => Ok(None),
            RegistrySource::Private => Ok(Some(format!(
                "{}main",
                registry::OFFICIAL_PRIVATE_REGISTRY_PREFIX
            ))),
            RegistrySource::Custom => self
                .registry_url
                .clone()
                .map(Some)
                .ok_or_else(|| AppError::invalid_input("Missing custom registry URL")),
        }
    }
}

/// 运行时解锁状态（仅驻留内存，应用重启自动重新锁定）。
#[derive(Debug, Default)]
struct VaultRuntimeState {
    unlocked: bool,
    failed_attempts: u32,
    locked_until: Option<Instant>,
}

static RUNTIME_STATE: OnceLock<RwLock<VaultRuntimeState>> = OnceLock::new();

fn runtime_state() -> &'static RwLock<VaultRuntimeState> {
    RUNTIME_STATE.get_or_init(|| RwLock::new(VaultRuntimeState::default()))
}

/// 返回给前端的私有仓库状态（永不含 Token 明文）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateVaultStatus {
    pub unlocked: bool,
    pub has_token: bool,
    pub has_update_token: bool,
    pub registry_url: Option<String>,
    pub registry_source: RegistrySource,
    pub registry_urls: Vec<String>,
    pub default_registry: Option<String>,
    pub private_registry: Option<String>,
    pub has_custom_pin: bool,
}

fn config_path<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create app data dir: {e}")))?;
    Ok(dir.join(VAULT_CONFIG_FILE))
}

fn hash_pin(salt: &[u8], pin: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(salt);
    hasher.update(b":bench-ext-vault-v1:");
    hasher.update(pin.as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn generate_default_config() -> PrivateVaultConfig {
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);
    let pin_hash_hex = hash_pin(&salt, DEFAULT_PIN);
    PrivateVaultConfig {
        schema_version: VAULT_SCHEMA_VERSION,
        pin_salt_b64: BASE64.encode(salt),
        pin_hash_hex,
        has_custom_pin: false,
        registry_url: None,
        registry_source: None,
        registry_urls: vec![],
    }
}

fn load_or_init_config<R: Runtime>(app: &AppHandle<R>) -> AppResult<PrivateVaultConfig> {
    let path = config_path(app)?;
    if path.exists() {
        let text = fs::read_to_string(&path)
            .map_err(|e| AppError::io(format!("read private vault config: {e}")))?;
        if let Ok(cfg) = serde_json::from_str::<PrivateVaultConfig>(&text) {
            if cfg.schema_version == VAULT_SCHEMA_VERSION {
                return Ok(cfg);
            }
        }
    }
    let cfg = generate_default_config();
    save_config(app, &cfg)?;
    Ok(cfg)
}

fn save_config<R: Runtime>(app: &AppHandle<R>, cfg: &PrivateVaultConfig) -> AppResult<()> {
    let path = config_path(app)?;
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::internal(format!("serialize private vault config: {e}")))?;
    fs::write(&path, text).map_err(|e| AppError::io(format!("write private vault config: {e}")))?;
    Ok(())
}

fn verify_pin(cfg: &PrivateVaultConfig, pin: &str) -> AppResult<bool> {
    verify_with_default(cfg, pin, option_env!("BENCH_PIN_VERIFIER"))
}

fn verify_with_default(
    cfg: &PrivateVaultConfig,
    pin: &str,
    verifier: Option<&str>,
) -> AppResult<bool> {
    // Existing default installations follow the signed build. Local overrides always win.
    let (encoded, expected) = if cfg.has_custom_pin {
        (cfg.pin_salt_b64.as_str(), cfg.pin_hash_hex.as_str())
    } else if let Some(value) = verifier {
        value
            .split_once(':')
            .ok_or_else(|| AppError::internal("Invalid build PIN verifier"))?
    } else {
        return Ok(constant_time_eq(pin, DEFAULT_PIN));
    };
    let salt = BASE64
        .decode(encoded)
        .map_err(|_| AppError::internal("corrupted private vault salt"))?;
    let candidate = hash_pin(&salt, pin);
    Ok(constant_time_eq(&candidate, expected))
}

fn pat_entry(app_identifier: &str) -> AppResult<keyring::Entry> {
    if app_identifier.is_empty()
        || app_identifier.len() > 128
        || !app_identifier
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
    {
        return Err(AppError::invalid_input("Invalid application identifier."));
    }
    keyring::Entry::new(
        &format!("bench.ext-private.{app_identifier}"),
        PAT_KEYRING_ACCOUNT,
    )
    .map_err(|_| AppError::internal("Unable to access secure token storage."))
}

fn read_pat_blocking(app_identifier: &str) -> AppResult<Option<Zeroizing<String>>> {
    let entry = pat_entry(app_identifier)?;
    match entry.get_password() {
        Ok(token) => Ok(Some(Zeroizing::new(token))),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(AppError::internal("Unable to access secure token storage.")),
    }
}

fn normalize_token(token: String) -> AppResult<Zeroizing<String>> {
    let mut token = Zeroizing::new(token);
    let trimmed_start = token.len() - token.trim_start().len();
    token.drain(..trimmed_start);
    let trimmed_len = token.trim_end().len();
    token.truncate(trimmed_len);
    if token.is_empty() || token.len() > 4096 || token.chars().any(char::is_control) {
        return Err(AppError::invalid_input("Invalid GitHub access token."));
    }
    Ok(token)
}

async fn has_saved_token(app_identifier: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || read_pat_blocking(&app_identifier).map(|t| t.is_some()))
        .await
        .map_err(|_| AppError::task_failed("Secure token storage task failed."))?
}

async fn save_token(app_identifier: String, token: String) -> AppResult<()> {
    let token = normalize_token(token)?;
    tokio::task::spawn_blocking(move || {
        let entry = pat_entry(&app_identifier)?;
        entry
            .set_password(token.as_str())
            .map_err(|_| AppError::internal("Unable to save token to secure storage."))
    })
    .await
    .map_err(|_| AppError::task_failed("Secure token storage task failed."))?
}

async fn clear_token(app_identifier: String) -> AppResult<()> {
    tokio::task::spawn_blocking(move || {
        let entry = pat_entry(&app_identifier)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError::internal(
                "Unable to remove token from secure storage.",
            )),
        }
    })
    .await
    .map_err(|_| AppError::task_failed("Secure token storage task failed."))?
}

/// 当前会话是否已解锁私有插件中心。
pub fn is_unlocked() -> bool {
    runtime_state()
        .read()
        .map(|state| state.unlocked)
        .unwrap_or(false)
}

/// 已解锁时返回 `(Option<custom_registry_url>, Option<github_pat>)`；未解锁返回 `(None, None)`。
pub async fn resolve_active_market_credentials<R: Runtime>(
    app: &AppHandle<R>,
) -> AppResult<(Option<String>, Option<Zeroizing<String>>)> {
    if !is_unlocked() {
        return Ok((None, None));
    }
    let cfg = load_or_init_config(app)?;
    let token = read_saved_github_pat(app).await.unwrap_or_default();
    Ok((cfg.active_url()?, token))
}

/// 读取系统钥匙串中已保存的 GitHub PAT（组织市场专用）。
pub async fn read_saved_github_pat<R: Runtime>(
    app: &AppHandle<R>,
) -> AppResult<Option<Zeroizing<String>>> {
    let app_id = app.config().identifier.clone();
    tokio::task::spawn_blocking(move || read_pat_blocking(&app_id))
        .await
        .map_err(|_| AppError::task_failed("Secure token storage task failed."))?
}

fn update_service<R: Runtime>(app: &AppHandle<R>) -> String {
    format!("{}.app-updates", app.config().identifier)
}

pub async fn read_update_pat<R: Runtime>(
    app: &AppHandle<R>,
) -> AppResult<Option<Zeroizing<String>>> {
    let id = update_service(app);
    tokio::task::spawn_blocking(move || read_pat_blocking(&id))
        .await
        .map_err(|_| AppError::task_failed("Secure token storage task failed."))?
}

async fn build_status<R: Runtime>(
    app: &AppHandle<R>,
    cfg: &PrivateVaultConfig,
) -> AppResult<PrivateVaultStatus> {
    let unlocked = is_unlocked();
    let has_token = has_saved_token(app.config().identifier.clone())
        .await
        .unwrap_or(false);
    Ok(PrivateVaultStatus {
        unlocked,
        has_token,
        has_update_token: has_saved_token(update_service(app)).await.unwrap_or(false),
        registry_urls: if unlocked {
            cfg.registry_urls
                .iter()
                .filter_map(|s| display_url(s))
                .take(20)
                .collect()
        } else {
            vec![]
        },
        default_registry: if unlocked {
            registry::registry_base_url()
                .ok()
                .and_then(|s| display_url(&s))
        } else {
            None
        },
        private_registry: unlocked
            .then(|| format!("{}main", registry::OFFICIAL_PRIVATE_REGISTRY_PREFIX)),
        registry_source: if unlocked {
            cfg.source()
        } else {
            RegistrySource::Default
        },
        registry_url: if unlocked {
            cfg.registry_url.as_deref().and_then(display_url)
        } else {
            None
        },
        has_custom_pin: cfg.has_custom_pin,
    })
}

/// 查询私有插件中心解锁状态。
#[tauri::command]
pub async fn ext_private_vault_status(app: AppHandle) -> AppResult<PrivateVaultStatus> {
    let cfg = load_or_init_config(&app)?;
    build_status(&app, &cfg).await
}

/// 使用 PIN 解锁私有插件中心（正式版由 Actions 配置）。
#[tauri::command]
pub async fn ext_private_vault_unlock(
    app: AppHandle,
    pin: String,
) -> AppResult<PrivateVaultStatus> {
    let now = Instant::now();
    {
        let state = runtime_state()
            .read()
            .map_err(|_| AppError::internal("vault state lock poisoned"))?;
        if let Some(until) = state.locked_until {
            if now < until {
                let secs = (until - now).as_secs().max(1);
                return Err(AppError::new(
                    "VAULT_RATE_LIMITED",
                    format!("Too many failed attempts. Try again in {secs}s."),
                ));
            }
        }
    }

    let cfg = load_or_init_config(&app)?;
    let matched = verify_pin(&cfg, pin.trim())?;
    {
        let mut state = runtime_state()
            .write()
            .map_err(|_| AppError::internal("vault state lock poisoned"))?;
        if matched {
            state.unlocked = true;
            state.failed_attempts = 0;
            state.locked_until = None;
        } else {
            state.failed_attempts = state.failed_attempts.saturating_add(1);
            if state.failed_attempts >= MAX_FAILED_ATTEMPTS {
                state.locked_until = Some(Instant::now() + LOCKOUT_DURATION);
                state.failed_attempts = 0;
            }
            return Err(AppError::new(
                "VAULT_INVALID_PIN",
                "Invalid extension vault PIN.",
            ));
        }
    }
    build_status(&app, &cfg).await
}

/// 立即锁定私有插件中心。
#[tauri::command]
pub async fn ext_private_vault_lock(app: AppHandle) -> AppResult<PrivateVaultStatus> {
    if let Ok(mut state) = runtime_state().write() {
        state.unlocked = false;
    }
    let cfg = load_or_init_config(&app)?;
    build_status(&app, &cfg).await
}

/// 配置私有市场源 URL 与 GitHub Fine-grained PAT（需已解锁）。
#[tauri::command]
pub async fn ext_private_vault_configure(
    app: AppHandle,
    registry_url: Option<String>,
    registry_source: Option<RegistrySource>,
    token: Option<String>,
    clear_token_flag: Option<bool>,
    update_token: Option<String>,
    clear_update_token: Option<bool>,
) -> AppResult<PrivateVaultStatus> {
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the private extension vault before changing settings.",
        ));
    }
    let mut cfg = load_or_init_config(&app)?;
    let editing_url = registry_url.is_some();
    if let Some(raw_url) = registry_url {
        let trimmed = raw_url
            .trim()
            .trim_end_matches('/')
            .trim_end_matches("/registry.json")
            .trim_end_matches('/')
            .to_string();
        if let Some(old) = cfg.registry_url.as_deref().and_then(display_url) {
            cfg.registry_urls.retain(|v| v != &old);
            cfg.registry_urls.insert(0, old);
        }
        if trimmed.is_empty() {
            if let Some(old) = cfg.registry_url.take() {
                cfg.registry_urls.retain(|v| v != &old);
            }
        } else {
            registry::validate_download_url(&trimmed).map_err(|e| {
                AppError::invalid_input(format!("Invalid private registry URL: {}", e.message))
            })?;
            let clean = display_url(&trimmed).ok_or_else(|| {
                AppError::invalid_input(
                    "Use an HTTPS registry base without credentials, query or fragment",
                )
            })?;
            cfg.registry_urls.retain(|v| v != &clean);
            cfg.registry_urls.insert(0, clean.clone());
            cfg.registry_urls.truncate(20);
            cfg.registry_url = Some(clean);
        }
        if cfg.registry_url.is_none() && cfg.source() == RegistrySource::Custom {
            cfg.registry_source = Some(RegistrySource::Default);
        }
    }
    if editing_url || registry_source.is_some() {
        if registry_source.is_some() {
            cfg.registry_source = registry_source;
        }
        cfg.active_url()?;
    }

    let app_id = app.config().identifier.clone();
    if clear_token_flag.unwrap_or(false) {
        clear_token(app_id).await?;
    } else if let Some(raw_token) = token {
        if !raw_token.trim().is_empty() {
            save_token(app_id, raw_token).await?;
        }
    }

    if clear_update_token.unwrap_or(false) {
        clear_token(update_service(&app)).await?;
    } else if let Some(value) = update_token.filter(|v| !v.trim().is_empty()) {
        save_token(update_service(&app), value).await?;
    }
    // A failed Keychain write must not silently switch the active registry.
    if editing_url || registry_source.is_some() {
        save_config(&app, &cfg)?;
    }
    build_status(&app, &cfg).await
}

/// 修改本地解锁 PIN（需校验当前 PIN）。
#[tauri::command]
pub async fn ext_private_vault_change_pin(
    app: AppHandle,
    current_pin: String,
    new_pin: String,
) -> AppResult<PrivateVaultStatus> {
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the private extension vault before changing PIN.",
        ));
    }
    let trimmed_new = new_pin.trim();
    if trimmed_new.len() < 4 || trimmed_new.len() > 32 {
        return Err(AppError::invalid_input(
            "PIN must be between 4 and 32 characters.",
        ));
    }
    let mut cfg = load_or_init_config(&app)?;
    if !verify_pin(&cfg, current_pin.trim())? {
        return Err(AppError::new(
            "VAULT_INVALID_PIN",
            "Current PIN is incorrect.",
        ));
    }
    let mut salt = [0u8; 16];
    rand::rng().fill_bytes(&mut salt);
    cfg.pin_salt_b64 = BASE64.encode(salt);
    cfg.pin_hash_hex = hash_pin(&salt, trimmed_new);
    cfg.has_custom_pin = true;
    save_config(&app, &cfg)?;
    build_status(&app, &cfg).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_respects_local_override() {
        let mut cfg = generate_default_config();
        let verifier = format!("{}:{}", BASE64.encode([1; 16]), hash_pin(&[1; 16], "4321"));
        assert!(verify_with_default(&cfg, "4321", Some(&verifier)).unwrap());
        assert!(!verify_with_default(&cfg, "1111", Some(&verifier)).unwrap());
        cfg.has_custom_pin = true;
        assert!(verify_with_default(&cfg, "1111", Some(&verifier)).unwrap());
        assert!(!verify_with_default(&cfg, "4321", Some(&verifier)).unwrap());
    }

    #[test]
    fn default_pin_1111_verifies_and_rejects_wrong_pin() {
        let cfg = generate_default_config();
        assert!(verify_with_default(&cfg, "1111", None).unwrap());
        assert!(!verify_with_default(&cfg, "0000", None).unwrap());
        assert!(!verify_with_default(&cfg, "1112", None).unwrap());
    }

    #[test]
    fn registry_switch_preserves_legacy_custom_url() {
        let mut cfg = generate_default_config();
        assert_eq!(cfg.active_url().unwrap(), None);
        cfg.registry_url = Some("https://example.org/catalog".into());
        assert_eq!(cfg.source(), RegistrySource::Custom);
        cfg.registry_source = Some(RegistrySource::Private);
        assert!(cfg
            .active_url()
            .unwrap()
            .unwrap()
            .ends_with("/plugin-market-private/main"));
        cfg.registry_source = Some(RegistrySource::Default);
        assert_eq!(cfg.active_url().unwrap(), None);
        cfg.registry_source = Some(RegistrySource::Custom);
        assert_eq!(cfg.active_url().unwrap(), cfg.registry_url);
        cfg.registry_url = None;
        assert!(cfg.active_url().is_err());
    }
}
