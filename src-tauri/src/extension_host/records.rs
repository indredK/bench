//! Extension 版本单调性记录（P3.1 A2，spec §3.4 步骤 7 / §8）。
//!
//! minisign 签名本身无版本与有效期概念；trusted comment 只把签名绑定到
//! 签发时的 `<id>@<version>`，**无法阻止整套旧 bundle（签名合法）重放**。
//! 宿主按插件持久化**已验证版本水位**：
//!
//! - 凡完整通过 manifest + 签名 + 完整性校验的版本，抬升水位至 `max(已记录, 当前)`；
//! - 安装/更新路径（P4 market install，spec §6.1 步骤 7）必须先调
//!   [`check_version_monotonic`]：`new < recorded` 即判定重放/降级并拒绝；
//! - 卸载清理水位（重装旧版本不受历史水位卡死）。
//!
//! 存储位置：`$APPDATA/extension-records/<id>/version`（宿主独占；**不是**
//! 插件数据目录 `extension-data/`，后者归插件所有、宿主不解析）。
//!
//! 范围说明（spec §8）：版本单调性**仅约束 market 安装/更新路径**；bundled
//! 版本由应用发版控制，`ext_open` 只抬升水位、不做拒绝，避免应用整体回退
//! 安装时 bundled 插件被水位误伤。

use std::{
    fs,
    path::{Path, PathBuf},
};

use tauri::{AppHandle, Manager, Runtime};

use crate::error::{AppError, AppResult};

use super::manifest::{is_valid_extension_id, is_valid_semver, semver_at_least};

/// 宿主侧插件记录根目录名（`$APPDATA/extension-records`）。
pub const EXT_RECORDS_DIR_NAME: &str = "extension-records";

/// `$APPDATA/extension-records`（经 `AppHandle`）。
fn records_root<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    Ok(dir.join(EXT_RECORDS_DIR_NAME))
}

/// 单条记录文件路径（`<root>/<id>/version`）；id 必须合法（防路径穿越）。
fn record_path(root: &Path, extension_id: &str) -> AppResult<PathBuf> {
    if !is_valid_extension_id(extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    Ok(root.join(extension_id).join("version"))
}

/// 读取已记录版本水位（纯文件系统核心，便于测试）。
fn read_record_at(root: &Path, extension_id: &str) -> AppResult<Option<String>> {
    let path = record_path(root, extension_id)?;
    match fs::read_to_string(&path) {
        Ok(text) => {
            let version = text.trim().to_string();
            if !is_valid_semver(&version) {
                return Err(AppError::new(
                    "MARKET_BINDING_CONFLICT",
                    "Invalid version record",
                ));
            }
            Ok(Some(version))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AppError::io(format!(
            "read extension version record {}: {e}",
            path.display()
        ))),
    }
}

/// 抬升版本水位至 `max(已记录, version)`（纯文件系统核心）。
fn record_at(root: &Path, extension_id: &str, version: &str) -> AppResult<()> {
    if !is_valid_semver(version) {
        return Err(AppError::invalid_input(format!(
            "invalid extension version `{version}`"
        )));
    }
    if let Some(installed) = read_record_at(root, extension_id)? {
        if !semver_at_least(version, &installed) {
            return Ok(()); // 已记录版本更高：水位只升不降。
        }
        if version == installed {
            return Ok(()); // 幂等：同版本无需重写。
        }
    }
    let path = record_path(root, extension_id)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::io(format!("create extension records dir: {e}")))?;
    }
    crate::persistence::atomic_write(&path, version.as_bytes())
        .map_err(|e| AppError::io(format!("write extension version record: {e}")))
}

/// 版本单调性检查（纯文件系统核心）：`version < 已记录` → 重放/降级，拒绝。
pub(super) fn check_monotonic_at(root: &Path, extension_id: &str, version: &str) -> AppResult<()> {
    let Some(installed) = read_record_at(root, extension_id)? else {
        return Ok(());
    };
    if !semver_at_least(version, &installed) {
        return Err(AppError::forbidden_path(format!(
            "extension `{extension_id}` version {version} is not newer than installed \
             {installed} (replay/rollback rejected)"
        )));
    }
    Ok(())
}

/// 清除版本水位（卸载时调用，避免重装旧版本被历史水位卡死）。
fn clear_record_at(root: &Path, extension_id: &str) -> AppResult<()> {
    let path = record_path(root, extension_id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError::io(format!(
            "remove extension version record {}: {e}",
            path.display()
        ))),
    }
}

/// 抬升已验证版本水位（`ext_open` / bundled 部署通过全量校验后调用）。
pub fn record_verified_version<R: Runtime>(
    app: &AppHandle<R>,
    extension_id: &str,
    version: &str,
) -> AppResult<()> {
    record_at(&records_root(app)?, extension_id, version)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Receipt {
    pub source_id: String,
    pub location_hash: String,
    #[serde(default)]
    pub manifest_hash: Option<String>,
    #[serde(default)]
    pub official: bool,
    pub plugin_id: String,
    pub version: String,
    pub sha256: String,
    pub signer: Option<String>,
    pub channel: String,
}

pub(super) fn digest(value: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(value.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Receipt {
    fn check_manifest(&self, version: &str, canonical: &str) -> AppResult<()> {
        if self.version != version
            || !matches!(self.channel.as_str(), "market" | "encrypted-v2")
            || self
                .manifest_hash
                .as_ref()
                .is_some_and(|hash| *hash != digest(canonical))
        {
            return Err(AppError::new(
                "MARKET_BINDING_CONFLICT",
                "Manifest differs from receipt",
            ));
        }
        Ok(())
    }

    pub(super) fn verify_open(
        &self,
        manifest: &super::manifest::ExtensionManifest,
        canonical: &str,
    ) -> AppResult<()> {
        use super::{manifest::ExtensionDistribution, signature};
        self.check_manifest(&manifest.version, canonical)?;
        if self.plugin_id != manifest.id || manifest.distribution != ExtensionDistribution::Market {
            return Err(AppError::new(
                "MARKET_BINDING_CONFLICT",
                "Plugin does not match receipt",
            ));
        }
        if self.channel == "encrypted-v2" {
            if self.manifest_hash.is_none() || self.signer.is_none() || self.official {
                return Err(AppError::new(
                    "MARKET_BINDING_CONFLICT",
                    "Invalid encrypted-v2 installation receipt",
                ));
            }
            return Ok(());
        }
        if self.official && self.signer.is_none() && self.manifest_hash.is_some() {
            return Ok(());
        }
        if let Some(signer) = &self.signer {
            let key = std::env::var(signature::REGISTRY_PUBKEY_ENV).ok();
            if key.as_ref().is_none_or(|key| digest(key.trim()) != *signer) {
                return Err(AppError::new(
                    "MARKET_BINDING_CONFLICT",
                    "Publisher key changed",
                ));
            }
            return signature::verify_signature_with(manifest, canonical, key.as_deref(), false);
        }
        signature::verify_distribution_signature(manifest, canonical)
    }

    fn path(&self, root: &Path) -> AppResult<PathBuf> {
        Ok(record_path(root, &self.plugin_id)?.with_file_name("installation.json"))
    }

    pub(super) fn legacy_official(&self) -> bool {
        self.channel == "market"
            && self.official
            && self.signer.is_none()
            && self.location_hash
                == "a2c1aa67e2fa96e89886a92ed62175c2bdf217b7f23a9ac05c9bd999e527841c"
    }

    fn can_migrate(&self, previous: &Receipt) -> bool {
        previous.legacy_official()
            && self.channel == "encrypted-v2"
            && self.plugin_id == previous.plugin_id
            && self.location_hash == digest(super::registry::OFFICIAL_REGISTRY_URL)
            && self.signer.as_deref() == Some(&digest(super::center::ROOT_KEY))
            && semver_at_least(&self.version, &previous.version)
            && !semver_at_least(&previous.version, &self.version)
    }
    pub(super) fn persist_reviewed<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        accepted: bool,
    ) -> AppResult<()> {
        if accepted && Self::read(app, &self.plugin_id)?.is_some_and(|p| self.can_migrate(&p)) {
            let root = records_root(app)?;
            self.validate(&self.plugin_id)?;
            check_monotonic_at(&root, &self.plugin_id, &self.version)?;
            return self.write_pair(&root, &self.path(&root)?);
        }
        self.persist(app)
    }
    fn check_previous(&self, previous: &Receipt) -> AppResult<()> {
        if self.plugin_id != previous.plugin_id
            || self.source_id != previous.source_id
            || self.location_hash != previous.location_hash
            || self.official != previous.official
            || self.signer != previous.signer
            || self.channel != previous.channel
            || (self.version == previous.version && self.sha256 != previous.sha256)
        {
            return Err(AppError::new(
                "MARKET_BINDING_CONFLICT",
                "Installation source or digest differs.",
            ));
        }
        Ok(())
    }

    pub(super) fn read<R: Runtime>(app: &AppHandle<R>, id: &str) -> AppResult<Option<Self>> {
        Self::read_at(&records_root(app)?, id)
    }

    fn validate(&self, id: &str) -> AppResult<()> {
        use super::manifest::is_valid_sha256_hex;
        let source_id_ok = match self.channel.as_str() {
            "market" => uuid::Uuid::parse_str(&self.source_id).is_ok_and(|value| !value.is_nil()),
            "encrypted-v2" => {
                !self.source_id.is_empty()
                    && self.source_id.len() <= 128
                    && self
                        .source_id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                    && self.manifest_hash.is_some()
                    && self.signer.is_some()
                    && !self.official
            }
            _ => false,
        };
        if self.plugin_id != id
            || !is_valid_semver(&self.version)
            || !is_valid_sha256_hex(&self.sha256)
            || !is_valid_sha256_hex(&self.location_hash)
            || self
                .manifest_hash
                .as_deref()
                .is_some_and(|h| !is_valid_sha256_hex(h))
            || self
                .signer
                .as_deref()
                .is_some_and(|h| !is_valid_sha256_hex(h))
            || (self.official && self.signer.is_some())
            || !source_id_ok
        {
            return Err(AppError::new(
                "MARKET_BINDING_CONFLICT",
                "Invalid installation receipt.",
            ));
        }
        Ok(())
    }

    pub(super) fn read_at(root: &Path, id: &str) -> AppResult<Option<Self>> {
        let path = record_path(root, id)?.with_file_name("installation.json");
        match fs::read(path) {
            Ok(bytes) => {
                let receipt: Self = serde_json::from_slice(&bytes).map_err(|_| {
                    AppError::new("MARKET_BINDING_CONFLICT", "Invalid installation receipt.")
                })?;
                receipt.validate(id)?;
                Ok(Some(receipt))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AppError::io(format!("read installation receipt: {e}"))),
        }
    }

    pub fn needs_claim<R: Runtime>(&self, app: &AppHandle<R>, installed: bool) -> AppResult<bool> {
        if let Some(previous) = Self::read(app, &self.plugin_id)? {
            if self.can_migrate(&previous) {
                return Ok(true);
            }
            self.check_previous(&previous)?;
            Ok(false)
        } else {
            Ok(installed)
        }
    }

    pub fn persist<R: Runtime>(&self, app: &AppHandle<R>) -> AppResult<()> {
        self.persist_at(&records_root(app)?)
    }

    pub(super) fn persist_at(&self, root: &Path) -> AppResult<()> {
        self.validate(&self.plugin_id)?;
        if let Some(previous) = Self::read_at(root, &self.plugin_id)? {
            self.check_previous(&previous)?;
        }
        check_monotonic_at(root, &self.plugin_id, &self.version)?;
        self.write_pair(root, &self.path(root)?)
    }

    #[cfg(test)]
    pub(super) fn verify_failed_write(&self, root: &Path, blocked: &Path) -> AppResult<()> {
        assert!(blocked.is_dir());
        self.write_pair(root, blocked)
    }

    fn write_pair(&self, root: &Path, path: &Path) -> AppResult<()> {
        let previous = read_record_at(root, &self.plugin_id)?;
        let raw = serde_json::to_vec(self)
            .map_err(|_| AppError::internal("serialize installation receipt"))?;
        record_at(root, &self.plugin_id, &self.version)?;
        if let Err(error) = crate::persistence::atomic_write(path, &raw) {
            if let Some(old) = previous {
                crate::persistence::atomic_write(
                    &record_path(root, &self.plugin_id)?,
                    old.as_bytes(),
                )
                .map_err(|e| AppError::io(format!("restore watermark: {e}")))?;
            } else {
                clear_record_at(root, &self.plugin_id)?;
            }
            return Err(AppError::io(format!("store installation receipt: {error}")));
        }
        Ok(())
    }
}

/// 版本单调性检查（P4 market 安装/更新路径调用；spec §6.1 步骤 7）。
pub fn check_version_monotonic<R: Runtime>(
    app: &AppHandle<R>,
    extension_id: &str,
    version: &str,
) -> AppResult<()> {
    check_monotonic_at(&records_root(app)?, extension_id, version)
}

pub fn removal_marker<R: Runtime>(app: &AppHandle<R>, id: &str) -> AppResult<PathBuf> {
    Ok(record_path(&records_root(app)?, id)?.with_file_name("uninstalled"))
}

/// 清除版本水位（`ext_uninstall` 调用）。
pub fn clear_record<R: Runtime>(app: &AppHandle<R>, extension_id: &str) -> AppResult<()> {
    let root = records_root(app)?;
    let receipt = record_path(&root, extension_id)?.with_file_name("installation.json");
    match fs::remove_file(receipt) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(AppError::io(format!("clear installation receipt: {e}"))),
    }
    clear_record_at(&root, extension_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_root(tag: &str) -> PathBuf {
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "bench-ext-records-{tag}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn only_pinned_newer_channel_may_migrate_an_official_receipt() {
        let previous = Receipt {
            source_id: uuid::Uuid::new_v4().to_string(),
            location_hash: "a2c1aa67e2fa96e89886a92ed62175c2bdf217b7f23a9ac05c9bd999e527841c"
                .into(),
            manifest_hash: Some(digest("manifest")),
            official: true,
            plugin_id: "example".into(),
            version: "1.0.0".into(),
            sha256: digest("package"),
            signer: None,
            channel: "market".into(),
        };
        let mut next = Receipt {
            channel: "encrypted-v2".into(),
            official: false,
            signer: Some(digest(super::super::center::ROOT_KEY)),
            location_hash: digest(super::super::registry::OFFICIAL_REGISTRY_URL),
            ..previous.clone()
        };
        assert!(!next.can_migrate(&previous));
        next.version = "1.0.1".into();
        assert!(next.can_migrate(&previous));
        next.signer = Some(digest("other"));
        assert!(!next.can_migrate(&previous));
    }

    #[test]
    fn records_and_reads_watermark() {
        let root = temp_root("basic");
        assert_eq!(read_record_at(&root, "fake-ext").expect("empty"), None);
        record_at(&root, "fake-ext", "1.2.0").expect("record");
        assert_eq!(
            read_record_at(&root, "fake-ext").expect("recorded"),
            Some("1.2.0".to_string())
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn watermark_only_rises() {
        let root = temp_root("rise");
        record_at(&root, "fake-ext", "2.0.0").expect("record high");
        // 更低版本不降水位。
        record_at(&root, "fake-ext", "1.0.0").expect("ignored");
        assert_eq!(
            read_record_at(&root, "fake-ext").expect("recorded"),
            Some("2.0.0".to_string())
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn replay_of_older_version_rejected() {
        let root = temp_root("replay");
        record_at(&root, "fake-ext", "1.0.0").expect("record");
        // 旧版本（签名合法）重放必须被拒。
        let err = check_monotonic_at(&root, "fake-ext", "0.9.0").unwrap_err();
        assert_eq!(err.code, "FORBIDDEN_PATH");
        assert!(err.message.contains("replay/rollback"));
        // 同版本与更新版本允许。
        check_monotonic_at(&root, "fake-ext", "1.0.0").expect("same version ok");
        check_monotonic_at(&root, "fake-ext", "1.1.0").expect("newer ok");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn first_install_has_no_monotonic_barrier() {
        let root = temp_root("first");
        check_monotonic_at(&root, "fake-ext", "0.1.0").expect("no record yet");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn clear_record_allows_reinstall_of_older_version() {
        let root = temp_root("clear");
        record_at(&root, "fake-ext", "2.0.0").expect("record");
        clear_record_at(&root, "fake-ext").expect("clear");
        assert_eq!(read_record_at(&root, "fake-ext").expect("empty"), None);
        check_monotonic_at(&root, "fake-ext", "1.0.0").expect("older install now allowed");
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn rejects_invalid_id_and_version() {
        let root = temp_root("invalid");
        assert_eq!(
            record_path(&root, "../evil").unwrap_err().code,
            "INVALID_INPUT"
        );
        assert_eq!(
            record_at(&root, "fake-ext", "not-semver").unwrap_err().code,
            "INVALID_INPUT"
        );
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn persisted_binding_rejects_same_id_from_another_source_and_corrupt_records() {
        let root = temp_root("binding");
        let receipt = Receipt {
            source_id: uuid::Uuid::new_v4().to_string(),
            location_hash: digest("location"),
            manifest_hash: Some(digest("manifest")),
            official: true,
            plugin_id: "example".into(),
            version: "1.0.0".into(),
            sha256: digest("package"),
            signer: None,
            channel: "market".into(),
        };
        let blocked = root.join("blocked");
        fs::create_dir(&blocked).unwrap();
        assert!(receipt.verify_failed_write(&root, &blocked).is_err());
        assert!(read_record_at(&root, "example").unwrap().is_none());
        receipt.persist_at(&root).unwrap();
        let mut next = receipt.clone();
        next.version = "2.0.0".into();
        next.source_id = uuid::Uuid::new_v4().to_string();
        assert!(next.persist_at(&root).is_err());
        next.source_id = receipt.source_id.clone();
        next.official = false;
        assert!(next.persist_at(&root).is_err());
        next.official = true;
        assert!(next.verify_failed_write(&root, &blocked).is_err());
        assert_eq!(
            Receipt::read_at(&root, "example").unwrap().as_ref(),
            Some(&receipt)
        );
        assert_eq!(
            read_record_at(&root, "example").unwrap().as_deref(),
            Some("1.0.0")
        );
        next.persist_at(&root).unwrap();
        assert!(receipt.persist_at(&root).is_err());
        let path = record_path(&root, "example").unwrap();
        fs::write(&path, b"truncated").unwrap();
        assert!(next.persist_at(&root).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"truncated");
        next.sha256.clear();
        fs::write(
            next.path(&root).unwrap(),
            serde_json::to_vec(&next).unwrap(),
        )
        .unwrap();
        assert!(Receipt::read_at(&root, "example").is_err());
    }

    #[test]
    fn receipt_blocks_other_sources_and_mutable_releases() {
        let sample = || Receipt {
            source_id: "first".into(),
            location_hash: "loc".into(),
            manifest_hash: Some(digest("sample")),
            official: true,
            plugin_id: "example".into(),
            version: "1.0.0".into(),
            sha256: "digest".into(),
            signer: None,
            channel: "market".into(),
        };
        let old = sample();
        assert!(old.check_manifest("1.0.0", "sample").is_ok());
        assert!(old.check_manifest("1.0.1", "sample").is_err());
        assert!(old.check_manifest("1.0.0", "other").is_err());
        let mut next = sample();
        assert!(next.check_previous(&old).is_ok());
        next.sha256 = "changed".into();
        assert!(next.check_previous(&old).is_err());
        next.version = "2.0.0".into();
        assert!(next.check_previous(&old).is_ok());
        next.source_id = "second".into();
        assert!(next.check_previous(&old).is_err());
    }

    #[test]
    fn encrypted_v2_receipt_persists_and_verifies_manifest_hash() {
        let root = temp_root("enc-v2-receipt");
        let canonical = r#"{"id":"demo"}"#;
        let receipt = Receipt {
            source_id: "src-private-1".into(),
            location_hash: digest("https://example.org/registry-v2"),
            manifest_hash: Some(digest(canonical)),
            official: false,
            plugin_id: "demo".into(),
            version: "1.0.0".into(),
            sha256: digest("zip-bytes"),
            signer: Some(digest("ed25519-active-pk")),
            channel: "encrypted-v2".into(),
        };
        receipt.persist_at(&root).expect("persist v2 receipt");
        let loaded = Receipt::read_at(&root, "demo")
            .expect("read v2 receipt")
            .expect("present");
        assert_eq!(loaded, receipt);
        assert!(loaded.check_manifest("1.0.0", canonical).is_ok());
        assert!(loaded.check_manifest("1.0.0", "tampered").is_err());
        fs::remove_dir_all(&root).ok();
    }
}
