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
const PIN_HASH_V2_PREFIX: &str = "$v2$";
const PIN_PBKDF2_ITERATIONS: u32 = 100_000;

/// 落盘配置（不含明文 PIN、不含 PAT）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistrySource {
    Default,
    Private,
    Custom,
}

/// 来源协议与访问适配器类型（M1.2 四类适配：官方公开、公开加密、私有 HTTPS、本地开发）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceAdapterKind {
    OfficialPublic,
    PublicEncrypted,
    PrivateHttps,
    LocalDev,
}

/// 按来源类型决定的凭据发送策略：公开与加密源绝不携带任何 PAT/组织令牌。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceCredentialPolicy {
    Anonymous,
    OfficialMarketPat,
    PerSourceKeyring,
}

pub(crate) fn infer_adapter_kind(kind: RegistrySource, location: &str) -> SourceAdapterKind {
    match kind {
        RegistrySource::Default => SourceAdapterKind::OfficialPublic,
        RegistrySource::Private => SourceAdapterKind::PrivateHttps,
        RegistrySource::Custom => {
            let lower = location.to_ascii_lowercase();
            if lower.starts_with("file://") || lower.starts_with("local://") {
                return SourceAdapterKind::LocalDev;
            }
            if let Ok(parsed) = url::Url::parse(&lower) {
                if let Some(mut segments) = parsed.path_segments() {
                    if segments.any(|seg| {
                        seg == "registry-v2"
                            || seg == "registry-v2.json"
                            || seg == "bench-registry-encrypted"
                            || seg.ends_with("-registry-encrypted")
                    }) {
                        return SourceAdapterKind::PublicEncrypted;
                    }
                }
            }
            SourceAdapterKind::PrivateHttps
        }
    }
}

pub(crate) fn credential_policy(
    kind: RegistrySource,
    adapter: SourceAdapterKind,
) -> SourceCredentialPolicy {
    match adapter {
        SourceAdapterKind::OfficialPublic
        | SourceAdapterKind::PublicEncrypted
        | SourceAdapterKind::LocalDev => SourceCredentialPolicy::Anonymous,
        SourceAdapterKind::PrivateHttps => match kind {
            RegistrySource::Private => SourceCredentialPolicy::OfficialMarketPat,
            RegistrySource::Custom => SourceCredentialPolicy::PerSourceKeyring,
            RegistrySource::Default => SourceCredentialPolicy::Anonymous,
        },
    }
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
    #[serde(default)]
    source_catalog: Option<SourceCatalog>,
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

/// 返回给前端的脱敏来源摘要（绝不含令牌或私钥明文）。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceSummaryDto {
    pub source_id: String,
    pub kind: RegistrySource,
    pub adapter_kind: SourceAdapterKind,
    pub location: String,
    pub enabled: bool,
    pub trust_anchor_ref: Option<String>,
    pub has_credential: bool,
    pub last_success_revision: Option<String>,
    pub last_error: Option<String>,
}

/// 返回给前端的私有仓库状态（永不含 Token 明文）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivateVaultStatus {
    pub market_scope: Option<String>,
    pub unlocked: bool,
    pub has_token: bool,
    pub has_update_token: bool,
    pub registry_url: Option<String>,
    pub registry_source: RegistrySource,
    pub registry_urls: Vec<String>,
    pub default_registry: Option<String>,
    pub private_registry: Option<String>,
    pub has_custom_pin: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceSummaryDto>,
}

fn config_path<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create app data dir: {e}")))?;
    Ok(dir.join(VAULT_CONFIG_FILE))
}

/// Legacy v1 PIN hash (preserved for build-time `BENCH_PIN_VERIFIER` and pre-existing vaults).
fn hash_pin_v1(salt: &[u8], pin: &str) -> String {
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

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256::digest(key);
        key_block[..32].copy_from_slice(&hashed);
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= key_block[i];
        opad[i] ^= key_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_digest = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_digest);
    let out = outer.finalize();
    let mut res = [0u8; 32];
    res.copy_from_slice(&out);
    res
}

/// Cross-platform RFC 2898 PBKDF2-HMAC-SHA256 (100k iterations, 32-byte output) for local PINs.
fn hash_pin(salt: &[u8], pin: &str) -> String {
    let mut salt_block = Vec::with_capacity(salt.len() + 24);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(b":bench-ext-vault-v2:");
    salt_block.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256(pin.as_bytes(), &salt_block);
    let mut acc = u;
    for _ in 1..PIN_PBKDF2_ITERATIONS {
        u = hmac_sha256(pin.as_bytes(), &u);
        for (a, b) in acc.iter_mut().zip(u.iter()) {
            *a ^= *b;
        }
    }
    let mut hex = String::with_capacity(PIN_HASH_V2_PREFIX.len() + acc.len() * 2);
    hex.push_str(PIN_HASH_V2_PREFIX);
    for byte in acc {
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
    let salt: [u8; 16] = rand::random();
    let pin_hash_hex = hash_pin(&salt, DEFAULT_PIN);
    PrivateVaultConfig {
        schema_version: VAULT_SCHEMA_VERSION,
        pin_salt_b64: BASE64.encode(salt),
        pin_hash_hex,
        has_custom_pin: false,
        registry_url: None,
        registry_source: None,
        registry_urls: vec![],
        source_catalog: None,
    }
}

// Keep the v1 selectors readable by older clients. Only the selected row is active.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceCatalog {
    version: u32,
    records: Vec<SourceRecord>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    retired: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct SourceRecord {
    source_id: String,
    kind: RegistrySource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    adapter_kind: Option<SourceAdapterKind>,
    location: String,
    enabled: bool,
    priority: usize,
    trust_anchor_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trusted_pubkey: Option<String>,
    credential_ref: Option<String>,
    last_success_revision: Option<String>,
    last_error: Option<String>,
}

impl SourceRecord {
    fn resolved_adapter(&self) -> SourceAdapterKind {
        self.adapter_kind
            .unwrap_or_else(|| infer_adapter_kind(self.kind, &self.location))
    }

    fn to_summary(&self) -> SourceSummaryDto {
        SourceSummaryDto {
            source_id: self.source_id.clone(),
            kind: self.kind,
            adapter_kind: self.resolved_adapter(),
            location: self.location.clone(),
            enabled: self.enabled,
            trust_anchor_ref: self.trust_anchor_ref.clone(),
            has_credential: self.credential_ref.is_some(),
            last_success_revision: self.last_success_revision.clone(),
            last_error: self.last_error.clone(),
        }
    }
}

/// Bind a minisign public key as the trust anchor for a source.
/// Rejects silent replacement if the source is already pinned to a different key (M1.2).
#[allow(dead_code)] // Consumed by M2 encrypted source & per-source trust verification.
fn bind_source_trust_anchor(
    cfg: &mut PrivateVaultConfig,
    source_id: &str,
    pubkey_text: &str,
) -> AppResult<String> {
    let fingerprint = super::signature::validate_pubkey_text(pubkey_text)?;
    let row = cfg
        .source_catalog
        .as_mut()
        .and_then(|c| c.records.iter_mut().find(|r| r.source_id == source_id))
        .ok_or_else(config_error)?;
    if let Some(existing) = row.trust_anchor_ref.as_deref() {
        if existing != fingerprint {
            return Err(AppError::new(
                "TRUST_ANCHOR_CONFLICT",
                "Trust anchor changed for this source; remove and re-add as a new source.",
            ));
        }
        return Ok(fingerprint);
    }
    row.trust_anchor_ref = Some(fingerprint.clone());
    row.trusted_pubkey = Some(pubkey_text.trim().to_owned());
    Ok(fingerprint)
}

fn config_error() -> AppError {
    AppError::new(
        "VAULT_CONFIG_INVALID",
        "Invalid or unsupported vault configuration. Restore a compatible configuration.",
    )
}

fn reconcile_sources(cfg: &mut PrivateVaultConfig) -> AppResult<bool> {
    if cfg.schema_version != VAULT_SCHEMA_VERSION {
        return Err(config_error());
    }
    let mut changed = false;
    if let Some(url) = &mut cfg.registry_url {
        let clean = registry::normalize_base(url).ok_or_else(config_error)?;
        changed |= *url != clean;
        *url = clean;
    }
    let mut history = Vec::new();
    for url in &cfg.registry_urls {
        let clean = registry::normalize_base(url).ok_or_else(config_error)?;
        if !history.contains(&clean) {
            history.push(clean);
        }
    }
    changed |= history != cfg.registry_urls;
    cfg.registry_urls = history;
    if let Some(catalog) = &mut cfg.source_catalog {
        for row in &mut catalog.records {
            if row.kind == RegistrySource::Custom {
                let clean = registry::normalize_base(&row.location).ok_or_else(config_error)?;
                changed |= row.location != clean;
                row.location = clean;
            }
        }
    }
    let kind = cfg.source();
    let selected = cfg.active_url()?;
    let mut locations = vec![
        (
            RegistrySource::Default,
            registry::OFFICIAL_REGISTRY_URL.to_owned(),
        ),
        (
            RegistrySource::Private,
            format!("{}main", registry::OFFICIAL_PRIVATE_REGISTRY_PREFIX),
        ),
    ];
    for url in cfg.registry_url.iter().chain(&cfg.registry_urls) {
        let item = (RegistrySource::Custom, url.clone());
        if !locations.contains(&item) {
            locations.push(item);
        }
    }
    let old = cfg.source_catalog.as_ref();
    if let Some(catalog) = old {
        let mut ids = std::collections::HashSet::new();
        let mut keys = std::collections::HashSet::new();
        if catalog.version != 1
            || catalog.records.iter().any(|r| {
                uuid::Uuid::parse_str(&r.source_id).map_or(true, |id| id.is_nil())
                    || !ids.insert(&r.source_id)
                    || !keys.insert((r.kind as u8, &r.location))
            })
        {
            return Err(config_error());
        }
    }
    let mut retired = old.map(|c| c.retired.clone()).unwrap_or_default();
    let mut known = old
        .into_iter()
        .flat_map(|c| &c.records)
        .map(|r| r.source_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    for (hash, id) in &retired {
        if !super::manifest::is_valid_sha256_hex(hash)
            || uuid::Uuid::parse_str(id).map_or(true, |value| value.is_nil())
            || !known.insert(id)
        {
            return Err(config_error());
        }
    }
    let mut records = Vec::new();
    for (priority, (source, location)) in locations.into_iter().enumerate() {
        let mut record = old
            .and_then(|c| {
                c.records
                    .iter()
                    .find(|r| r.kind == source && r.location == location)
            })
            .cloned()
            .unwrap_or_else(|| SourceRecord {
                source_id: (source == RegistrySource::Custom)
                    .then(|| retired.remove(&super::records::digest(&location)))
                    .flatten()
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
                kind: source,
                adapter_kind: None,
                location,
                enabled: false,
                priority,
                trust_anchor_ref: None,
                trusted_pubkey: None,
                credential_ref: None,
                last_success_revision: None,
                last_error: None,
            });
        record.priority = priority;
        record.enabled = source == kind
            && (source != RegistrySource::Custom || selected.as_ref() == Some(&record.location));
        records.push(record);
    }
    if old.is_some_and(|c| c.records == records) {
        return Ok(changed);
    }
    cfg.source_catalog = Some(SourceCatalog {
        version: 1,
        records,
        retired,
    });
    Ok(true)
}

pub(super) static SETTINGS_WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

static CACHE_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static SOURCE_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn invalidate_market(keep_snapshots: bool) {
    if let Ok(mut probe) = PROBE.lock() {
        probe.reset();
    }
    if !keep_snapshots {
        CACHE_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    let old = SOURCE_GENERATION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    super::market::forget_catalog(keep_snapshots.then_some(old.wrapping_add(1)));
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MarketSource {
    pub id: String,
    pub builtin: bool,
    pub base: String,
    pub(super) generation: u64,
}

pub(super) fn current_source<R: Runtime>(app: &AppHandle<R>) -> AppResult<MarketSource> {
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let generation = SOURCE_GENERATION.load(std::sync::atomic::Ordering::SeqCst);
    let cfg = load_or_init_config(app)?;
    let row = cfg
        .source_catalog
        .as_ref()
        .and_then(|c| c.records.iter().find(|r| r.enabled))
        .ok_or_else(config_error)?;
    let base = match cfg.active_url()? {
        Some(url) => url,
        None => registry::registry_base_url()?,
    };
    let base = registry::normalize_base(&base).ok_or_else(config_error)?;
    Ok(MarketSource {
        id: row.source_id.clone(),
        builtin: row.kind != RegistrySource::Custom,
        base,
        generation,
    })
}

impl MarketSource {
    pub fn check(&self, current: &Self) -> AppResult<()> {
        if self != current {
            return Err(AppError::new(
                "MARKET_SOURCE_CHANGED",
                "Source changed. Refresh the catalog.",
            ));
        }
        Ok(())
    }
}

fn load_or_init_config<R: Runtime>(app: &AppHandle<R>) -> AppResult<PrivateVaultConfig> {
    static INIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = INIT.lock().map_err(|_| config_error())?;
    let path = config_path(app)?;
    let raw = match fs::read(&path) {
        Ok(raw) => Some(raw),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(AppError::io(format!("read private vault config: {e}"))),
    };
    migrate_config(raw.as_deref(), |cfg| write_config(&path, cfg))
}

fn migrate_config(
    raw: Option<&[u8]>,
    write: impl FnOnce(&PrivateVaultConfig) -> AppResult<()>,
) -> AppResult<PrivateVaultConfig> {
    let mut cfg = match raw {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|_| config_error())?,
        None => generate_default_config(),
    };
    if reconcile_sources(&mut cfg)? {
        write(&cfg)?;
    }
    Ok(cfg)
}

fn write_config(path: &std::path::Path, cfg: &PrivateVaultConfig) -> AppResult<()> {
    let data = serde_json::to_vec_pretty(cfg).map_err(|_| config_error())?;
    crate::persistence::atomic_write(path, &data)
        .map_err(|e| AppError::io(format!("write private vault config: {e}")))
}

fn save_config<R: Runtime>(app: &AppHandle<R>, cfg: &PrivateVaultConfig) -> AppResult<()> {
    let mut candidate = cfg.clone();
    reconcile_sources(&mut candidate)?;
    write_config(&config_path(app)?, &candidate)
}

// The caller holds SETTINGS_WRITE and rechecks the source generation after fetching.
// Never store the response body, request URL, exception message or credential data.
pub(super) fn record_refresh<R: Runtime>(
    app: &AppHandle<R>,
    source: &MarketSource,
    result: Result<&str, &str>,
) -> AppResult<()> {
    let mut cfg = load_or_init_config(app)?;
    if apply_refresh(&mut cfg, source, result)? {
        save_config(app, &cfg)?;
    }
    Ok(())
}

fn apply_refresh(
    cfg: &mut PrivateVaultConfig,
    source: &MarketSource,
    result: Result<&str, &str>,
) -> AppResult<bool> {
    let row = cfg
        .source_catalog
        .as_mut()
        .and_then(|c| {
            c.records
                .iter_mut()
                .find(|r| r.enabled && r.source_id == source.id)
        })
        .ok_or_else(config_error)?;
    if row.location != source.base {
        // A process-only default URL override must not annotate the built-in origin.
        return if row.kind == RegistrySource::Default {
            Ok(false)
        } else {
            Err(config_error())
        };
    }
    match result {
        Ok(revision) => {
            if !super::manifest::is_valid_sha256_hex(revision) {
                return Err(config_error());
            }
            if row.last_success_revision.as_deref() == Some(revision) && row.last_error.is_none() {
                return Ok(false);
            }
            row.last_success_revision = Some(revision.to_owned());
            row.last_error = None;
        }
        Err(code) => {
            let category = match code {
                "EXTENSION_MARKET_TIMEOUT"
                | "EXTENSION_REGISTRY_TOO_LARGE"
                | "MARKET_AUTH_DENIED"
                | "MARKET_AUTH_INVALID"
                | "MARKET_AUTH_REQUIRED"
                | "MARKET_AUTH_NOT_FOUND"
                | "MARKET_REDIRECT"
                | "MARKET_INDEX_PRIVATE"
                | "MARKET_INDEX_MISSING"
                | "MARKET_INDEX_FORMAT"
                | "MARKET_INDEX_HTTP" => code,
                _ => "MARKET_REFRESH_FAILED",
            };
            if row.last_error.as_deref() == Some(category) {
                return Ok(false);
            }
            row.last_error = Some(category.to_owned());
        }
    }
    Ok(true)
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
    let candidate = if expected.starts_with(PIN_HASH_V2_PREFIX) {
        hash_pin(&salt, pin)
    } else {
        hash_pin_v1(&salt, pin)
    };
    Ok(constant_time_eq(&candidate, expected))
}

fn source_pat_entry(app_identifier: &str, source_id: &str) -> AppResult<keyring::Entry> {
    if app_identifier.is_empty()
        || app_identifier.len() > 128
        || !app_identifier
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
        || uuid::Uuid::parse_str(source_id).map_or(true, |id| id.is_nil())
    {
        return Err(AppError::invalid_input(
            "Invalid application or source identifier.",
        ));
    }
    keyring::Entry::new(
        &format!("bench.ext-source.{app_identifier}"),
        &format!("source.{source_id}.v1"),
    )
    .map_err(|_| AppError::internal("Unable to access secure source credential storage."))
}

async fn read_source_token(
    app_identifier: String,
    source_id: String,
) -> AppResult<Option<Zeroizing<String>>> {
    tokio::task::spawn_blocking(move || {
        let entry = source_pat_entry(&app_identifier, &source_id)?;
        match entry.get_password() {
            Ok(token) => Ok(Some(Zeroizing::new(token))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(AppError::internal(
                "Unable to access secure source credential storage.",
            )),
        }
    })
    .await
    .map_err(|_| AppError::task_failed("Secure source credential task failed."))?
}

async fn clear_source_token(app_identifier: String, source_id: String) -> AppResult<()> {
    tokio::task::spawn_blocking(move || {
        let entry = source_pat_entry(&app_identifier, &source_id)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err(AppError::internal(
                "Unable to remove source token from secure storage.",
            )),
        }
    })
    .await
    .map_err(|_| AppError::task_failed("Secure source credential task failed."))?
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
/// 严格按来源适配器策略隔离凭据：官方公开、公开加密与本地开发源绝不携带任何 PAT。
pub async fn resolve_active_market_credentials<R: Runtime>(
    app: &AppHandle<R>,
) -> AppResult<(Option<String>, Option<Zeroizing<String>>)> {
    if !is_unlocked() {
        return Ok((None, None));
    }
    let cfg = load_or_init_config(app)?;
    let url = cfg.active_url()?;
    let active_row = cfg
        .source_catalog
        .as_ref()
        .and_then(|c| c.records.iter().find(|r| r.enabled));
    let policy = active_row
        .map(|row| credential_policy(row.kind, row.resolved_adapter()))
        .unwrap_or(SourceCredentialPolicy::Anonymous);
    let token = match policy {
        SourceCredentialPolicy::Anonymous => None,
        SourceCredentialPolicy::OfficialMarketPat => {
            read_saved_github_pat(app).await.unwrap_or_default()
        }
        SourceCredentialPolicy::PerSourceKeyring => match active_row {
            Some(row) if row.credential_ref.is_some() => {
                read_source_token(app.config().identifier.clone(), row.source_id.clone())
                    .await
                    .unwrap_or_default()
            }
            _ => None,
        },
    };
    Ok((url, token))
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
    let has_token = has_saved_token(app.config().identifier.clone())
        .await
        .unwrap_or(false);
    let has_update_token = has_saved_token(update_service(app)).await.unwrap_or(false);
    let unlocked = is_unlocked();
    let market_scope = if unlocked {
        let source = current_source(app)?;
        let epoch = CACHE_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
        Some(format!("{epoch}:{}:{}", source.id, source.generation))
    } else {
        None
    };
    Ok(PrivateVaultStatus {
        market_scope,
        unlocked,
        has_token,
        has_update_token,
        registry_urls: if unlocked {
            cfg.registry_urls
                .iter()
                .filter_map(|s| registry::normalize_base(s))
                .take(20)
                .collect()
        } else {
            vec![]
        },
        default_registry: if unlocked {
            registry::registry_base_url()
                .ok()
                .and_then(|s| registry::normalize_base(&s))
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
            cfg.registry_url
                .as_deref()
                .and_then(registry::normalize_base)
        } else {
            None
        },
        has_custom_pin: cfg.has_custom_pin,
        sources: if unlocked {
            cfg.source_catalog
                .as_ref()
                .map(|c| c.records.iter().map(SourceRecord::to_summary).collect())
                .unwrap_or_default()
        } else {
            vec![]
        },
    })
}

/// 查询私有插件中心解锁状态。
#[tauri::command]
pub async fn ext_private_vault_status(app: AppHandle) -> AppResult<PrivateVaultStatus> {
    let _guard = SETTINGS_WRITE.lock().await;
    let cfg = load_or_init_config(&app)?;
    build_status(&app, &cfg).await
}

/// 使用 PIN 解锁私有插件中心（正式版由 Actions 配置）。
#[tauri::command]
pub async fn ext_private_vault_unlock(
    app: AppHandle,
    pin: String,
) -> AppResult<PrivateVaultStatus> {
    let pin = Zeroizing::new(pin);
    let _guard = SETTINGS_WRITE.lock().await;
    let now = Instant::now();
    {
        let state = runtime_state()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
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

    let mut cfg = load_or_init_config(&app)?;
    let matched = verify_pin(&cfg, pin.trim())?;
    {
        let mut state = runtime_state()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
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
    // Transparently upgrade legacy single-round SHA-256 custom PINs to PBKDF2-HMAC-SHA256.
    if cfg.has_custom_pin && !cfg.pin_hash_hex.starts_with(PIN_HASH_V2_PREFIX) {
        let salt: [u8; 16] = rand::random();
        cfg.pin_salt_b64 = BASE64.encode(salt);
        cfg.pin_hash_hex = hash_pin(&salt, pin.trim());
        let _ = save_config(&app, &cfg);
    }
    build_status(&app, &cfg).await
}

/// 立即锁定私有插件中心（M2.8：停止受保护 Sidecar、清空内存索引与预览）。
#[tauri::command]
pub async fn ext_private_vault_lock(app: AppHandle) -> AppResult<PrivateVaultStatus> {
    let _writer = SETTINGS_WRITE.lock().await;
    super::sidecar::stop_all_services();
    invalidate_market(false);
    {
        let mut state = runtime_state()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.unlocked = false;
    }
    let cfg = load_or_init_config(&app)?;
    build_status(&app, &cfg).await
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRemoval {
    source_id: String,
    location: String,
    plugins: Vec<String>,
    generation: u64,
}

fn removal_preview(
    app: &AppHandle,
    cfg: &PrivateVaultConfig,
    location: &str,
) -> AppResult<SourceRemoval> {
    let row = cfg
        .source_catalog
        .as_ref()
        .and_then(|c| {
            c.records
                .iter()
                .find(|r| r.kind == RegistrySource::Custom && r.location == location)
        })
        .ok_or_else(config_error)?;
    let mut plugins = Vec::new();
    for entry in super::commands::ext_list_installed(app.clone())? {
        if super::records::Receipt::read(app, &entry.id)?
            .is_some_and(|r| r.source_id == row.source_id)
        {
            plugins.push(entry.id);
        }
    }
    plugins.sort();
    Ok(SourceRemoval {
        source_id: row.source_id.clone(),
        location: location.to_owned(),
        plugins,
        generation: SOURCE_GENERATION.load(std::sync::atomic::Ordering::SeqCst),
    })
}

fn retire_source(
    cfg: &mut PrivateVaultConfig,
    current: &SourceRemoval,
    reviewed: &SourceRemoval,
) -> AppResult<()> {
    if current != reviewed {
        return Err(AppError::new(
            "MARKET_SOURCE_CHANGED",
            "Review source removal again",
        ));
    }
    let catalog = cfg.source_catalog.as_mut().ok_or_else(config_error)?;
    let index = catalog
        .records
        .iter()
        .position(|row| {
            row.kind == RegistrySource::Custom
                && row.source_id == current.source_id
                && row.location == current.location
        })
        .ok_or_else(config_error)?;
    let removed = catalog.records.remove(index);
    catalog
        .retired
        .insert(super::records::digest(&removed.location), removed.source_id);
    cfg.registry_urls.retain(|url| *url != current.location);
    if cfg.registry_url.as_ref() == Some(&current.location) {
        cfg.registry_url = None;
        if removed.enabled {
            cfg.registry_source = Some(RegistrySource::Default);
        }
    }
    reconcile_sources(cfg)?;
    Ok(())
}

#[tauri::command]
pub async fn ext_private_vault_removal_preview(
    app: AppHandle,
    location: String,
) -> AppResult<SourceRemoval> {
    let _mutation = super::mutation_guard()?;
    let _writer = SETTINGS_WRITE.lock().await;
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock before reviewing sources",
        ));
    }
    removal_preview(&app, &load_or_init_config(&app)?, &location)
}

#[tauri::command]
pub async fn ext_private_vault_remove_source(
    app: AppHandle,
    reviewed: SourceRemoval,
    clear_credential: Option<bool>,
) -> AppResult<PrivateVaultStatus> {
    let _mutation = super::mutation_guard()?;
    let _writer = SETTINGS_WRITE.lock().await;
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock before removing sources",
        ));
    }
    let mut cfg = load_or_init_config(&app)?;
    let current = removal_preview(&app, &cfg, &reviewed.location)?;
    let removed_source_id = current.source_id.clone();
    retire_source(&mut cfg, &current, &reviewed)?;
    if clear_credential.unwrap_or(false) {
        let _ =
            clear_source_token(app.config().identifier.clone(), removed_source_id.clone()).await;
    }
    if let Ok(app_data) = app.path().app_data_dir() {
        let _ = super::market::offline_cache::purge_source(
            &app_data.join("extension-cache"),
            &removed_source_id,
        );
    }
    save_config(&app, &cfg)?;
    invalidate_market(false);
    build_status(&app, &cfg).await
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceProbe {
    review_id: String,
    location: String,
    schema_version: u32,
    plugin_count: usize,
    catalog_revision: String,
    publisher_sample: Vec<String>,
    publisher_count: usize,
    unattributed_count: usize,
    configured_key_digest: Option<String>,
}

fn publisher_summary<'a>(
    names: impl Iterator<Item = Option<&'a str>>,
) -> (Vec<String>, usize, usize) {
    let mut unique = std::collections::BTreeSet::new();
    let mut unattributed = 0;
    for name in names {
        match name.map(str::trim).filter(|name| !name.is_empty()) {
            Some(name) => {
                unique.insert(name);
            }
            None => unattributed += 1,
        }
    }
    let count = unique.len();
    let sample = unique
        .into_iter()
        .take(5)
        .map(|name| {
            let mut chars = name.chars();
            let mut label: String = chars.by_ref().take(80).collect();
            if chars.next().is_some() {
                label.push('…');
            }
            label
        })
        .collect();
    (sample, count, unattributed)
}

struct PendingProbe {
    preview: SourceProbe,
    generation: u64,
    checked: Instant,
}

impl PendingProbe {
    fn approves(&self, id: Option<&str>, location: &str, generation: u64) -> bool {
        id == Some(self.preview.review_id.as_str())
            && self.preview.location == location
            && self.generation == generation
            && self.checked.elapsed() < Duration::from_secs(300)
            && self.preview.configured_key_digest == super::signature::configured_key_digest()
    }
}

struct ProbeState {
    request: u64,
    pending: Option<PendingProbe>,
}

impl ProbeState {
    const fn new() -> Self {
        Self {
            request: 0,
            pending: None,
        }
    }

    fn reset(&mut self) -> u64 {
        self.request = self.request.wrapping_add(1);
        self.pending = None;
        self.request
    }

    fn publish(&mut self, request: u64, review: PendingProbe) -> AppResult<()> {
        if self.request != request {
            return Err(probe_required());
        }
        self.pending = Some(review);
        Ok(())
    }
}

static PROBE: std::sync::Mutex<ProbeState> = std::sync::Mutex::new(ProbeState::new());

#[tauri::command]
pub async fn ext_private_vault_probe_source(
    app: AppHandle,
    location: String,
) -> AppResult<SourceProbe> {
    let before = current_source(&app)?;
    let base = registry::normalize_base(&location)
        .ok_or_else(|| AppError::new("MARKET_BAD_URL", "Invalid catalog URL"))?;
    registry::validate_download_url(&base)?;
    if registry::is_official_registry(&base) {
        return Err(AppError::new("MARKET_BUILTIN", "Use the built-in source"));
    }
    let request = {
        let _writer = SETTINGS_WRITE.lock().await;
        before.check(&current_source(&app)?)?;
        PROBE.lock().map_err(|_| config_error())?.reset()
    };
    let (doc, catalog_revision) = super::market::probe_public_catalog(&base).await?;
    let (publisher_sample, publisher_count, unattributed_count) = publisher_summary(
        doc.extensions
            .iter()
            .map(|entry| entry.publisher.as_ref().map(|p| p.name.as_str())),
    );
    let _writer = SETTINGS_WRITE.lock().await;
    before.check(&current_source(&app)?)?;
    let preview = SourceProbe {
        review_id: uuid::Uuid::new_v4().to_string(),
        location: base,
        schema_version: doc.schema_version,
        plugin_count: doc.extensions.len(),
        catalog_revision,
        publisher_sample,
        publisher_count,
        unattributed_count,
        configured_key_digest: super::signature::configured_key_digest(),
    };
    PROBE.lock().map_err(|_| config_error())?.publish(
        request,
        PendingProbe {
            preview: preview.clone(),
            generation: before.generation,
            checked: Instant::now(),
        },
    )?;
    Ok(preview)
}

fn probe_required() -> AppError {
    AppError::new("MARKET_PROBE_REQUIRED", "Check the new catalog first")
}

fn approved_revision(id: &str, location: &str) -> AppResult<String> {
    let pending = PROBE.lock().map_err(|_| config_error())?;
    let generation = SOURCE_GENERATION.load(std::sync::atomic::Ordering::SeqCst);
    pending
        .pending
        .as_ref()
        .filter(|p| p.approves(Some(id), location, generation))
        .map(|p| p.preview.catalog_revision.clone())
        .ok_or_else(probe_required)
}

async fn recheck_probe(id: &str, url: Option<&str>) -> AppResult<(String, String)> {
    let location = url
        .and_then(registry::normalize_base)
        .ok_or_else(probe_required)?;
    let revision = approved_revision(id, &location)?;
    let (_, fresh) = super::market::probe_public_catalog(&location).await?;
    check_probe_revision(&revision, &fresh)?;
    Ok((location, fresh))
}

fn check_probe_revision(revision: &str, fresh: &str) -> AppResult<()> {
    if fresh != revision {
        return Err(AppError::new(
            "MARKET_PROBE_CHANGED",
            "Catalog changed since review",
        ));
    }
    Ok(())
}

/// 配置私有市场源 URL 与 GitHub Fine-grained PAT（需已解锁）。
#[allow(clippy::too_many_arguments)] // Preserve the existing IPC shape for saved sources.
#[tauri::command]
pub async fn ext_private_vault_configure(
    app: AppHandle,
    registry_url: Option<String>,
    registry_source: Option<RegistrySource>,
    source_review: Option<String>,
    token: Option<String>,
    clear_token_flag: Option<bool>,
    update_token: Option<String>,
    clear_update_token: Option<bool>,
) -> AppResult<PrivateVaultStatus> {
    // Only a previously reviewed anonymous URL can trigger network I/O.
    // Check again under the write lock after I/O, before any credential changes.
    let checked = if let Some(id) = source_review.as_deref() {
        if !is_unlocked() {
            return Err(probe_required());
        }
        Some(recheck_probe(id, registry_url.as_deref()).await?)
    } else {
        None
    };
    let _writer = SETTINGS_WRITE.lock().await;
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the private extension vault before changing settings.",
        ));
    }
    if let Some((location, revision)) = &checked {
        let id = source_review.as_deref().ok_or_else(probe_required)?;
        if approved_revision(id, location)? != *revision {
            return Err(probe_required());
        }
    }
    let mut cfg = load_or_init_config(&app)?;
    let editing_url = registry_url.is_some();
    if let Some(raw_url) = registry_url {
        let trimmed = raw_url.trim();
        if let Some(old) = cfg
            .registry_url
            .as_deref()
            .and_then(registry::normalize_base)
        {
            cfg.registry_urls.retain(|v| v != &old);
            cfg.registry_urls.insert(0, old);
        }
        if trimmed.is_empty() {
            if cfg.registry_url.is_some() {
                return Err(AppError::new(
                    "MARKET_REMOVE_REVIEW",
                    "Review affected plugins first",
                ));
            }
        } else {
            let clean = registry::normalize_base(trimmed).ok_or_else(|| {
                AppError::invalid_input(
                    "Use an HTTPS registry base without credentials, query or fragment",
                )
            })?;
            registry::validate_download_url(&clean)?;
            if !cfg.registry_urls.contains(&clean) && checked.is_none() {
                return Err(probe_required());
            }
            cfg.registry_urls.retain(|v| v != &clean);
            cfg.registry_urls.insert(0, clean.clone());
            if cfg.registry_urls.len() > 20 {
                return Err(AppError::new(
                    "MARKET_HISTORY_FULL",
                    "Remove an unused registry first",
                ));
            }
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
    let changing_credentials =
        clear_token_flag.unwrap_or(false) || token.as_deref().is_some_and(|s| !s.trim().is_empty());
    invalidate_market(!changing_credentials);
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

/// 修改本地解锁 PIN（需校验当前 PIN，并受与解锁相同的暴力尝试速率限制）。
#[tauri::command]
pub async fn ext_private_vault_change_pin(
    app: AppHandle,
    current_pin: String,
    new_pin: String,
) -> AppResult<PrivateVaultStatus> {
    let current_pin = Zeroizing::new(current_pin);
    let new_pin = Zeroizing::new(new_pin);
    let _writer = SETTINGS_WRITE.lock().await;
    if !is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the private extension vault before changing PIN.",
        ));
    }
    let now = Instant::now();
    {
        let state = runtime_state()
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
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
    let trimmed_new = new_pin.trim();
    if trimmed_new.len() < 4 || trimmed_new.len() > 32 {
        return Err(AppError::invalid_input(
            "PIN must be between 4 and 32 characters.",
        ));
    }
    let mut cfg = load_or_init_config(&app)?;
    if !verify_pin(&cfg, current_pin.trim())? {
        let mut state = runtime_state()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.failed_attempts = state.failed_attempts.saturating_add(1);
        if state.failed_attempts >= MAX_FAILED_ATTEMPTS {
            state.locked_until = Some(Instant::now() + LOCKOUT_DURATION);
            state.failed_attempts = 0;
        }
        return Err(AppError::new(
            "VAULT_INVALID_PIN",
            "Current PIN is incorrect.",
        ));
    }
    {
        let mut state = runtime_state()
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.failed_attempts = 0;
        state.locked_until = None;
    }
    let salt: [u8; 16] = rand::random();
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
        let salt: [u8; 16] = rand::random();
        let verifier = format!("{}:{}", BASE64.encode(salt), hash_pin_v1(&salt, "4321"));
        assert!(verify_with_default(&cfg, "4321", Some(&verifier)).unwrap());
        assert!(!verify_with_default(&cfg, "1111", Some(&verifier)).unwrap());
        cfg.has_custom_pin = true;
        assert!(cfg.pin_hash_hex.starts_with(PIN_HASH_V2_PREFIX));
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

    #[test]
    fn publisher_labels_are_bounded_and_unattributed_entries_are_counted() {
        let long = "名".repeat(81);
        let (sample, count, missing) = publisher_summary(
            [
                Some(" b "),
                Some("b"),
                None,
                Some(" "),
                Some("a"),
                Some("c"),
                Some("d"),
                Some("e"),
                Some(&long),
            ]
            .into_iter(),
        );
        assert_eq!(sample, ["a", "b", "c", "d", "e"]);
        assert_eq!((count, missing), (6, 2));
        let (sample, _, _) = publisher_summary([Some(long.as_str())].into_iter());
        assert_eq!(sample[0], format!("{}…", "名".repeat(80)));
    }

    #[test]
    fn probe_is_bound_to_review_location_generation_and_time() {
        let location = "https://example.org";
        let mut probe = PendingProbe {
            generation: 2,
            checked: Instant::now(),
            preview: SourceProbe {
                review_id: "a".into(),
                location: location.into(),
                schema_version: 1,
                plugin_count: 1,
                catalog_revision: "a".repeat(64),
                publisher_sample: vec![],
                publisher_count: 0,
                unattributed_count: 1,
                configured_key_digest: super::super::signature::configured_key_digest(),
            },
        };
        assert!(probe.approves(Some("a"), location, 2));
        assert!(!probe.approves(None, location, 2));
        assert!(!probe.approves(Some("a"), "https://example.net", 2));
        assert!(!probe.approves(Some("a"), location, 3));
        probe.checked -= Duration::from_secs(301);
        assert!(!probe.approves(Some("a"), location, 2));
        let mut state = ProbeState::new();
        let first = state.reset();
        let latest = state.reset();
        assert!(state.publish(first, probe).is_err());
        assert_eq!(state.request, latest);
        assert!(state.pending.is_none());
    }

    #[test]
    fn source_save_rejects_a_changed_catalog_even_with_same_location() {
        assert!(check_probe_revision("first", "first").is_ok());
        assert_eq!(
            check_probe_revision("first", "second").unwrap_err().code,
            "MARKET_PROBE_CHANGED"
        );
    }

    #[test]
    fn removal_rechecks_impact_and_reuses_only_the_same_custom_identity() {
        let mut cfg = generate_default_config();
        let url = "https://example.org/catalog".to_owned();
        cfg.registry_url = Some(url.clone());
        cfg.registry_urls = vec![url.clone(), "https://other.example.org".into()];
        cfg.registry_source = Some(RegistrySource::Custom);
        reconcile_sources(&mut cfg).unwrap();
        let id = cfg.source_catalog.as_ref().unwrap().records[2]
            .source_id
            .clone();
        let current = SourceRemoval {
            source_id: id.clone(),
            location: url.clone(),
            plugins: vec!["demo".into()],
            generation: 4,
        };
        for stale in [
            SourceRemoval {
                plugins: vec![],
                ..current.clone()
            },
            SourceRemoval {
                generation: 3,
                ..current.clone()
            },
        ] {
            assert!(retire_source(&mut cfg, &current, &stale).is_err());
        }
        retire_source(&mut cfg, &current, &current).unwrap();
        assert_eq!(cfg.source(), RegistrySource::Default);
        assert!(!serde_json::to_string(&cfg).unwrap().contains(&url));
        assert!(!reconcile_sources(&mut cfg).unwrap());
        cfg.registry_url = Some(url);
        reconcile_sources(&mut cfg).unwrap();
        assert_eq!(cfg.source_catalog.unwrap().records[2].source_id, id);
    }

    #[test]
    fn refresh_metadata_survives_restart_without_rewrites_or_foreign_errors() {
        let mut cfg = migrate_config(None, |_| Ok(())).unwrap();
        let rows = &cfg.source_catalog.as_ref().unwrap().records;
        let current = MarketSource {
            id: rows[0].source_id.clone(),
            base: rows[0].location.clone(),
            builtin: true,
            generation: 1,
        };
        let other = MarketSource {
            id: rows[1].source_id.clone(),
            ..current.clone()
        };
        let revision = "b".repeat(64);
        assert!(apply_refresh(&mut cfg, &other, Err("MARKET_AUTH_DENIED")).is_err());
        assert!(apply_refresh(&mut cfg, &current, Ok("broken")).is_err());
        assert!(apply_refresh(&mut cfg, &current, Ok(&revision)).unwrap());
        assert!(!apply_refresh(&mut cfg, &current, Ok(&revision)).unwrap());
        assert!(apply_refresh(&mut cfg, &current, Err("private detail")).unwrap());
        assert!(!apply_refresh(&mut cfg, &current, Err("other detail")).unwrap());
        let raw = serde_json::to_vec(&cfg).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("private detail"));
        let mut restored = migrate_config(Some(&raw), |_| panic!("unexpected migration")).unwrap();
        let rows = &restored.source_catalog.as_ref().unwrap().records;
        assert_eq!(rows[0].last_success_revision.as_ref(), Some(&revision));
        assert_eq!(rows[0].last_error.as_deref(), Some("MARKET_REFRESH_FAILED"));
        assert!(rows[1].last_error.is_none());
        assert!(apply_refresh(&mut restored, &current, Ok(&revision)).unwrap());
        assert!(restored.source_catalog.unwrap().records[0]
            .last_error
            .is_none());
    }

    #[test]
    fn source_migration_is_stable_and_single_active() {
        for kind in [
            RegistrySource::Default,
            RegistrySource::Private,
            RegistrySource::Custom,
        ] {
            let mut legacy = generate_default_config();
            legacy.registry_source = Some(kind);
            let url = "https://example.org/catalog".to_owned();
            legacy.registry_urls = vec![
                url.clone(),
                "https://EXAMPLE.org:443/catalog/registry.json".into(),
            ];
            legacy.registry_url = Some(url);
            let raw = serde_json::to_vec(&legacy).unwrap();
            let first = migrate_config(Some(&raw), |_| Ok(())).unwrap();
            let encoded = serde_json::to_vec(&first).unwrap();
            let second = migrate_config(Some(&encoded), |_| panic!("unexpected rewrite")).unwrap();
            assert_eq!(serde_json::to_vec(&second).unwrap(), encoded);
            assert_eq!(second.registry_urls, vec!["https://example.org/catalog"]);
            let rows = second.source_catalog.unwrap().records;
            assert_eq!(rows.len(), 3);
            assert_eq!(
                rows.iter()
                    .filter(|r| r.enabled)
                    .map(|r| r.kind)
                    .collect::<Vec<_>>(),
                vec![kind]
            );
        }
    }

    #[test]
    fn source_migration_preserves_invalid_data_and_retries_failed_write() {
        assert!(migrate_config(Some(b"{"), |_| panic!("invalid data rewritten")).is_err());
        let mut cfg = generate_default_config();
        cfg.schema_version += 1;
        let raw = serde_json::to_vec(&cfg).unwrap();
        assert!(migrate_config(Some(&raw), |_| panic!("future version rewritten")).is_err());
        assert!(migrate_config(None, |_| Err(config_error())).is_err());
        let first = migrate_config(None, |_| Ok(())).unwrap();
        let raw = serde_json::to_vec(&first).unwrap();
        assert!(migrate_config(Some(&raw), |_| panic!("unexpected rewrite")).is_ok());
    }

    #[test]
    fn stale_market_snapshot_is_rejected_even_after_switching_back() {
        let start = MarketSource {
            id: "a".into(),
            builtin: false,
            base: "https://example.org".into(),
            generation: 1,
        };
        assert!(start.check(&start).is_ok());
        assert!(start
            .check(&MarketSource {
                generation: 3,
                ..start.clone()
            })
            .is_err());
        assert!(start
            .check(&MarketSource {
                id: "b".into(),
                ..start.clone()
            })
            .is_err());
        assert!(start
            .check(&MarketSource {
                base: "https://example.net".into(),
                ..start.clone()
            })
            .is_err());
    }

    #[test]
    fn adapter_credential_policy_keeps_public_and_encrypted_sources_anonymous() {
        assert_eq!(
            infer_adapter_kind(RegistrySource::Default, "https://example.org"),
            SourceAdapterKind::OfficialPublic
        );
        assert_eq!(
            infer_adapter_kind(
                RegistrySource::Custom,
                "https://github.com/org/bench-registry-encrypted"
            ),
            SourceAdapterKind::PublicEncrypted
        );
        assert_eq!(
            infer_adapter_kind(RegistrySource::Custom, "file:///tmp/dev-catalog"),
            SourceAdapterKind::LocalDev
        );
        assert_eq!(
            credential_policy(RegistrySource::Default, SourceAdapterKind::OfficialPublic),
            SourceCredentialPolicy::Anonymous
        );
        assert_eq!(
            credential_policy(RegistrySource::Custom, SourceAdapterKind::PublicEncrypted),
            SourceCredentialPolicy::Anonymous
        );
        assert_eq!(
            credential_policy(RegistrySource::Custom, SourceAdapterKind::LocalDev),
            SourceCredentialPolicy::Anonymous
        );
        assert_eq!(
            credential_policy(RegistrySource::Private, SourceAdapterKind::PrivateHttps),
            SourceCredentialPolicy::OfficialMarketPat
        );
        assert_eq!(
            credential_policy(RegistrySource::Custom, SourceAdapterKind::PrivateHttps),
            SourceCredentialPolicy::PerSourceKeyring
        );
    }

    #[test]
    fn trust_anchor_binds_once_and_rejects_silent_replacement() {
        let mut cfg = migrate_config(None, |_| Ok(())).unwrap();
        let source_id = cfg.source_catalog.as_ref().unwrap().records[0]
            .source_id
            .clone();
        // Valid minisign test public keys (ed25519 deterministic test fixtures).
        let pk_a = "untrusted comment: test key A\nRWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
        let pk_b = "untrusted comment: test key B\nRWTx5Zr1tiHQLwG9keckT0c45M3AGeHD6IvimQHpyRywVWGbP1aVSGav";

        let fp_a = bind_source_trust_anchor(&mut cfg, &source_id, pk_a).unwrap();
        assert_eq!(
            bind_source_trust_anchor(&mut cfg, &source_id, pk_a).unwrap(),
            fp_a
        );
        let err = bind_source_trust_anchor(&mut cfg, &source_id, pk_b).unwrap_err();
        assert_eq!(err.code, "TRUST_ANCHOR_CONFLICT");

        let summary = cfg.source_catalog.as_ref().unwrap().records[0].to_summary();
        assert_eq!(summary.trust_anchor_ref.as_deref(), Some(fp_a.as_str()));
        assert!(!summary.has_credential);
    }
}
