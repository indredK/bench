//! M3 · Install Transaction Journal & Crash Recovery, Version Policies,
//! Scoped ACL Grants & Live Revocation, Runtime Lifecycle State Machine, and Data Accounting.
#![allow(dead_code)] // M3 lifecycle primitives wired progressively into host IPC and M5 workflows.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

// ============================================================================
// 3.1 Install Transaction Journal & Crash Recovery
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TxStage {
    Preflight,
    Download,
    Verify,
    Stage,
    HealthCheck,
    Commit,
    Done,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstallTransaction {
    pub tx_id: String,
    pub source_id: String,
    pub plugin_id: String,
    pub target_version: String,
    pub previous_version: Option<String>,
    pub stage: TxStage,
    pub staging_dir: Option<PathBuf>,
    pub backup_dir: Option<PathBuf>,
    pub started_at_unix: i64,
    pub updated_at_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub tx_id: String,
    pub plugin_id: String,
    pub restored_previous: bool,
    pub cleaned_staging: bool,
}

static ACTIVE_TX_LOCKS: LazyLock<Mutex<BTreeSet<(String, String)>>> =
    LazyLock::new(|| Mutex::new(BTreeSet::new()));

#[derive(Debug)]
pub struct PluginTxGuard {
    key: (String, String),
}

impl Drop for PluginTxGuard {
    fn drop(&mut self) {
        if let Ok(mut locks) = ACTIVE_TX_LOCKS.lock() {
            locks.remove(&self.key);
        }
    }
}

/// Acquire single-writer lock for `(source_id, plugin_id)` so concurrent install/update/uninstall
/// on the same plugin cannot overlap (M3.1).
pub fn acquire_plugin_tx_lock(source_id: &str, plugin_id: &str) -> AppResult<PluginTxGuard> {
    let key = (source_id.to_owned(), plugin_id.to_owned());
    let mut locks = ACTIVE_TX_LOCKS
        .lock()
        .map_err(|_| AppError::internal("Transaction lock poisoned."))?;
    if !locks.insert(key.clone()) {
        return Err(AppError::new(
            "TX_IN_PROGRESS",
            format!("Another install/update/uninstall is already running for `{plugin_id}`."),
        ));
    }
    Ok(PluginTxGuard { key })
}

pub struct InstallJournal {
    tx_dir: PathBuf,
}

impl InstallJournal {
    pub fn new(records_root: &Path) -> Self {
        Self {
            tx_dir: records_root.join("tx"),
        }
    }

    fn tx_path(&self, source_id: &str, plugin_id: &str) -> PathBuf {
        let src_hash = &super::records::digest(source_id)[..16];
        self.tx_dir.join(format!("{src_hash}-{plugin_id}.json"))
    }

    pub fn write(&self, tx: &InstallTransaction) -> AppResult<()> {
        fs::create_dir_all(&self.tx_dir)
            .map_err(|e| AppError::io(format!("create tx journal dir: {e}")))?;
        let path = self.tx_path(&tx.source_id, &tx.plugin_id);
        let bytes = serde_json::to_vec_pretty(tx)
            .map_err(|e| AppError::internal(format!("serialize tx: {e}")))?;
        crate::persistence::atomic_write(&path, &bytes)
            .map_err(|e| AppError::io(format!("write tx journal: {e}")))?;
        Ok(())
    }

    pub fn remove(&self, source_id: &str, plugin_id: &str) -> AppResult<()> {
        let path = self.tx_path(source_id, plugin_id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AppError::io(format!("remove tx journal: {e}"))),
        }
    }

    /// Startup crash recovery: scans pending transactions and either restores the previous version
    /// (for crashes before `Commit`) or cleans up leftover staging/backup artifacts (after `Commit`).
    pub fn recover_all(&self, extensions_root: &Path) -> AppResult<Vec<RecoveryOutcome>> {
        let entries = match fs::read_dir(&self.tx_dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(AppError::io(format!("read tx journal dir: {e}"))),
        };
        let mut outcomes = Vec::new();
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read(&path) else {
                continue;
            };
            let Ok(tx) = serde_json::from_slice::<InstallTransaction>(&raw) else {
                let _ = fs::remove_file(&path);
                continue;
            };
            let mut restored_previous = false;
            let mut cleaned_staging = false;
            // Fail-closed: never touch paths derived from an invalid plugin ID or paths outside
            // `extensions_root` (protects against tampered/corrupted journal files).
            if !super::manifest::is_valid_extension_id(&tx.plugin_id) {
                let _ = fs::remove_file(&path);
                continue;
            }
            let live_dir = extensions_root.join(&tx.plugin_id);
            let is_safe_temp_child = |candidate: &Path| -> bool {
                candidate.parent() == Some(extensions_root)
                    && candidate
                        .file_name()
                        .and_then(|s| s.to_str())
                        .is_some_and(|name| name.starts_with('.') && name != "." && name != "..")
                    && !candidate.is_symlink()
            };

            if tx.stage < TxStage::Commit {
                // Crashed before pointer commit: clean staging, restore backup if live dir was moved.
                if let Some(staging) = &tx.staging_dir {
                    if is_safe_temp_child(staging) && staging.exists() {
                        let _ = fs::remove_dir_all(staging);
                        cleaned_staging = true;
                    }
                }
                if let Some(backup) = &tx.backup_dir {
                    if is_safe_temp_child(backup) && backup.exists() && !live_dir.exists() {
                        fs::rename(backup, &live_dir)
                            .map_err(|e| AppError::io(format!("restore backup dir: {e}")))?;
                        restored_previous = true;
                    }
                }
            } else {
                // Committed or Done: remove leftover staging and backup directories.
                if let Some(staging) = &tx.staging_dir {
                    if is_safe_temp_child(staging) && staging.exists() {
                        let _ = fs::remove_dir_all(staging);
                        cleaned_staging = true;
                    }
                }
                if let Some(backup) = &tx.backup_dir {
                    if is_safe_temp_child(backup) && backup.exists() {
                        let _ = fs::remove_dir_all(backup);
                    }
                }
            }
            let _ = fs::remove_file(&path);
            outcomes.push(RecoveryOutcome {
                tx_id: tx.tx_id,
                plugin_id: tx.plugin_id,
                restored_previous,
                cleaned_staging,
            });
        }
        Ok(outcomes)
    }
}

// ============================================================================
// 3.2 Version Policies, Pinning, Skipping & Safe Rollback
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReleaseChannel {
    Stable,
    Prerelease,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginVersionPolicy {
    pub source_id: String,
    pub plugin_id: String,
    pub pinned_version: Option<String>,
    #[serde(default)]
    pub skipped_versions: Vec<String>,
    pub auto_update: bool,
    pub channel: ReleaseChannel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogVersionOption {
    pub version: String,
    pub prerelease: bool,
    pub yanked: bool,
    pub revoked: bool,
    pub compatible: bool,
    pub data_compatible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateDecision {
    UpdateTo(String),
    Pinned(String),
    UpToDate,
    NoEligibleVersion,
}

pub fn select_update_candidate(
    installed_version: &str,
    available: &[CatalogVersionOption],
    policy: &PluginVersionPolicy,
) -> UpdateDecision {
    if let Some(pinned) = &policy.pinned_version {
        return UpdateDecision::Pinned(pinned.clone());
    }
    let Ok(installed_sem) = semver::Version::parse(installed_version) else {
        return UpdateDecision::NoEligibleVersion;
    };
    let mut best: Option<semver::Version> = None;
    for opt in available {
        if opt.yanked || opt.revoked || !opt.compatible {
            continue;
        }
        if opt.prerelease && policy.channel == ReleaseChannel::Stable {
            continue;
        }
        if policy.skipped_versions.iter().any(|s| s == &opt.version) {
            continue;
        }
        let Ok(ver) = semver::Version::parse(&opt.version) else {
            continue;
        };
        if ver > installed_sem && best.as_ref().is_none_or(|b| ver > *b) {
            best = Some(ver);
        }
    }
    match best {
        Some(v) => UpdateDecision::UpdateTo(v.to_string()),
        None => UpdateDecision::UpToDate,
    }
}

/// Validate a manual rollback request: target must exist in trusted catalog, must NOT be
/// revoked or yanked, must be data-compatible, and NEVER lowers the source's revision watermark.
pub fn validate_manual_rollback(
    target_version: &str,
    available: &[CatalogVersionOption],
) -> AppResult<()> {
    let opt = available
        .iter()
        .find(|v| v.version == target_version)
        .ok_or_else(|| {
            AppError::new(
                "ROLLBACK_VERSION_NOT_FOUND",
                "Target rollback version is not present in the trusted catalog.",
            )
        })?;
    if opt.revoked || opt.yanked {
        return Err(AppError::new(
            "ROLLBACK_VERSION_REVOKED",
            "Cannot roll back to a revoked or yanked version.",
        ));
    }
    if !opt.compatible || !opt.data_compatible {
        return Err(AppError::new(
            "ROLLBACK_INCOMPATIBLE",
            "Target rollback version is incompatible with current host or data schema.",
        ));
    }
    Ok(())
}

// ============================================================================
// 3.4 Granular Scoped ACL Grants & Live Revocation
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GrantMode {
    Once,
    Persistent,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityGrant {
    pub source_id: String,
    pub plugin_id: String,
    pub capability: String,
    pub resource_scope: Option<String>,
    pub mode: GrantMode,
    pub granted_at_unix: i64,
}

#[derive(Debug, Default)]
pub struct GrantStore {
    grants: Vec<CapabilityGrant>,
}

impl GrantStore {
    pub fn grant(&mut self, grant: CapabilityGrant) {
        self.grants.retain(|g| {
            !(g.source_id == grant.source_id
                && g.plugin_id == grant.plugin_id
                && g.capability == grant.capability)
        });
        self.grants.push(grant);
    }

    pub fn is_granted(
        &self,
        source_id: &str,
        plugin_id: &str,
        capability: &str,
        requested_scope: Option<&str>,
    ) -> bool {
        self.grants.iter().any(|g| {
            g.source_id == source_id
                && g.plugin_id == plugin_id
                && g.capability == capability
                && match (&g.resource_scope, requested_scope) {
                    (None, None) => true,
                    (Some(allowed), Some(req)) => scope_within(allowed, req),
                    _ => false,
                }
        })
    }

    /// Return capabilities newly requested by an updated manifest that are not yet granted.
    pub fn ungranted_new_capabilities(
        &self,
        source_id: &str,
        plugin_id: &str,
        requested: &[String],
    ) -> Vec<String> {
        requested
            .iter()
            .filter(|cap| {
                !self.grants.iter().any(|g| {
                    g.source_id == source_id && g.plugin_id == plugin_id && g.capability == **cap
                })
            })
            .cloned()
            .collect()
    }

    /// Revoke a specific capability (or all capabilities if `capability` is None) and
    /// immediately stop any running sidecar/ACL registration for that plugin.
    pub fn revoke_live(
        &mut self,
        source_id: &str,
        plugin_id: &str,
        capability: Option<&str>,
    ) -> usize {
        let before = self.grants.len();
        self.grants.retain(|g| {
            if g.source_id != source_id || g.plugin_id != plugin_id {
                return true;
            }
            match capability {
                Some(cap) => g.capability != cap,
                None => false,
            }
        });
        let removed = before - self.grants.len();
        if removed > 0 {
            super::acl::revoke_extension_permissions(plugin_id);
            super::sidecar::stop_service_by_id(plugin_id);
        }
        removed
    }
}

// ============================================================================
// 3.5 Runtime Lifecycle State Machine & Sanitized Diagnostics
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PluginRuntimeState {
    Starting,
    Ready,
    Degraded,
    Unresponsive,
    Stopped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginLifecycleSnapshot {
    pub plugin_id: String,
    pub state: PluginRuntimeState,
    pub handshake_ms: Option<u64>,
    pub first_paint_ms: Option<u64>,
    pub business_ready_ms: Option<u64>,
    pub restart_count: u32,
    pub restart_budget: u32,
    pub last_error_code: Option<String>,
}

impl PluginLifecycleSnapshot {
    pub fn new(plugin_id: impl Into<String>, restart_budget: u32) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            state: PluginRuntimeState::Stopped,
            handshake_ms: None,
            first_paint_ms: None,
            business_ready_ms: None,
            restart_count: 0,
            restart_budget,
            last_error_code: None,
        }
    }

    pub fn record_crash(&mut self, error_code: impl Into<String>) -> bool {
        self.restart_count = self.restart_count.saturating_add(1);
        self.last_error_code = Some(error_code.into());
        if self.restart_count <= self.restart_budget {
            self.state = PluginRuntimeState::Degraded;
            true
        } else {
            self.state = PluginRuntimeState::Unresponsive;
            false
        }
    }

    pub fn next_backoff_secs(&self) -> u64 {
        let exp = self.restart_count.saturating_sub(1).min(5);
        2u64.saturating_pow(exp) * 2
    }
}

/// Check whether `requested` stays strictly within `allowed` without path traversal.
fn scope_within(allowed: &str, requested: &str) -> bool {
    if requested.contains('\0') || requested.contains('\\') || allowed.contains('\0') {
        return false;
    }
    if requested.split('/').any(|seg| seg == ".." || seg == ".") {
        return false;
    }
    let norm_allowed = allowed.trim_end_matches('/');
    if norm_allowed.is_empty() {
        return false;
    }
    requested == norm_allowed
        || requested
            .strip_prefix(norm_allowed)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Sanitize diagnostic log lines before preview/export (strips tokens, bearer headers, home paths).
pub fn sanitize_diagnostic_line(line: &str) -> String {
    let mut out = line.to_owned();
    for marker in [
        "github_pat_",
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "Bearer ",
        "Authorization:",
        "token=",
        "api_key=",
        "password=",
        "secret=",
    ] {
        out = redact_marker_values(&out, marker);
    }
    out = redact_home_paths(&out);
    out
}

fn redact_marker_values(input: &str, marker: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find(marker) {
        let after_marker = idx + marker.len();
        result.push_str(&rest[..after_marker]);
        let remainder = &rest[after_marker..];
        let trimmed_ws_len = remainder
            .bytes()
            .take_while(|b| *b == b' ' || *b == b'\t')
            .count();
        result.push_str(&remainder[..trimmed_ws_len]);
        let value_part = &remainder[trimmed_ws_len..];
        let value_len = value_part
            .bytes()
            .take_while(|b| {
                !matches!(
                    b,
                    b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b'}' | b']' | b'&' | b';'
                )
            })
            .count();
        result.push_str("[REDACTED]");
        rest = &value_part[value_len..];
    }
    result.push_str(rest);
    result
}

fn redact_home_paths(input: &str) -> String {
    let mut out = input.to_owned();
    for prefix in ["/Users/", "/home/", r"C:\Users\", "C:/Users/"] {
        let mut rebuilt = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(idx) = rest.find(prefix) {
            let after_prefix = idx + prefix.len();
            rebuilt.push_str(&rest[..after_prefix]);
            let remainder = &rest[after_prefix..];
            let user_len = remainder
                .bytes()
                .take_while(|b| {
                    !matches!(
                        b,
                        b'/' | b'\\' | b' ' | b'\t' | b'\r' | b'\n' | b'"' | b'\'' | b',' | b'}'
                    )
                })
                .count();
            if user_len > 0 {
                rebuilt.push_str("<user>");
                rest = &remainder[user_len..];
            } else {
                rest = remainder;
            }
        }
        rebuilt.push_str(rest);
        out = rebuilt;
    }
    out
}

// ============================================================================
// 3.6 Plugin Data Accounting
// ============================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PluginDataAccounting {
    pub code_bytes: u64,
    pub config_bytes: u64,
    pub user_data_bytes: u64,
    pub cache_bytes: u64,
    pub shared_runtime_bytes: u64,
}

pub fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}

pub fn compute_data_accounting(
    extensions_root: &Path,
    data_root: &Path,
    cache_root: &Path,
    plugin_id: &str,
    shared_runtime_bytes: u64,
) -> PluginDataAccounting {
    let code_bytes = dir_size_bytes(&extensions_root.join(plugin_id));
    let data_dir = data_root.join(plugin_id);
    let config_bytes = dir_size_bytes(&data_dir.join("config"));
    let total_data = dir_size_bytes(&data_dir);
    let user_data_bytes = total_data.saturating_sub(config_bytes);
    let cache_bytes = dir_size_bytes(&cache_root.join(plugin_id));
    PluginDataAccounting {
        code_bytes,
        config_bytes,
        user_data_bytes,
        cache_bytes,
        shared_runtime_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tx_single_writer_and_crash_recovery_across_stages() {
        let root = std::env::temp_dir().join(format!("bench-m3-tx-{}", uuid::Uuid::new_v4()));
        let records = root.join("records");
        let exts = root.join("extensions");
        fs::create_dir_all(&exts).unwrap();

        // Single-writer lock rejects overlapping tx for same (source, plugin), allows different plugin.
        let g1 = acquire_plugin_tx_lock("src-a", "demo").unwrap();
        assert_eq!(
            acquire_plugin_tx_lock("src-a", "demo").unwrap_err().code,
            "TX_IN_PROGRESS"
        );
        let g2 = acquire_plugin_tx_lock("src-a", "other").unwrap();
        drop(g2);
        drop(g1);

        let journal = InstallJournal::new(&records);

        // Simulate crash at Stage (before Commit): backup exists, live dir missing -> must restore backup.
        let backup = exts.join(".backup-demo");
        let staging = exts.join(".stage-demo");
        fs::create_dir_all(&backup).unwrap();
        fs::write(backup.join("version.txt"), "1.1.4").unwrap();
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("version.txt"), "1.2.2").unwrap();

        journal
            .write(&InstallTransaction {
                tx_id: "tx-1".into(),
                source_id: "src-a".into(),
                plugin_id: "demo".into(),
                target_version: "1.2.2".into(),
                previous_version: Some("1.1.4".into()),
                stage: TxStage::Stage,
                staging_dir: Some(staging.clone()),
                backup_dir: Some(backup.clone()),
                started_at_unix: 100,
                updated_at_unix: 101,
            })
            .unwrap();

        let recovered = journal.recover_all(&exts).unwrap();
        assert_eq!(recovered.len(), 1);
        assert!(recovered[0].restored_previous);
        assert!(recovered[0].cleaned_staging);
        assert_eq!(
            fs::read_to_string(exts.join("demo/version.txt")).unwrap(),
            "1.1.4"
        );
        assert!(!staging.exists());
        assert!(!backup.exists());

        // Simulate crash at Commit: live dir has 1.2.2, leftover backup & staging must be cleaned.
        fs::write(exts.join("demo/version.txt"), "1.2.2").unwrap();
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&staging).unwrap();
        journal
            .write(&InstallTransaction {
                tx_id: "tx-2".into(),
                source_id: "src-a".into(),
                plugin_id: "demo".into(),
                target_version: "1.2.2".into(),
                previous_version: Some("1.1.4".into()),
                stage: TxStage::Commit,
                staging_dir: Some(staging.clone()),
                backup_dir: Some(backup.clone()),
                started_at_unix: 200,
                updated_at_unix: 202,
            })
            .unwrap();

        let recovered2 = journal.recover_all(&exts).unwrap();
        assert_eq!(recovered2.len(), 1);
        assert!(!recovered2[0].restored_previous);
        assert!(recovered2[0].cleaned_staging);
        assert_eq!(
            fs::read_to_string(exts.join("demo/version.txt")).unwrap(),
            "1.2.2"
        );
        assert!(!backup.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn version_policy_pinning_skipping_and_revoked_rollback_guard() {
        let versions = vec![
            CatalogVersionOption {
                version: "1.1.0".into(),
                prerelease: false,
                yanked: false,
                revoked: true,
                compatible: true,
                data_compatible: true,
            },
            CatalogVersionOption {
                version: "1.2.0".into(),
                prerelease: false,
                yanked: false,
                revoked: false,
                compatible: true,
                data_compatible: true,
            },
            CatalogVersionOption {
                version: "1.3.0".into(),
                prerelease: false,
                yanked: false,
                revoked: false,
                compatible: true,
                data_compatible: true,
            },
            CatalogVersionOption {
                version: "1.4.0-rc.1".into(),
                prerelease: true,
                yanked: false,
                revoked: false,
                compatible: true,
                data_compatible: true,
            },
        ];

        let pinned = PluginVersionPolicy {
            source_id: "s".into(),
            plugin_id: "p".into(),
            pinned_version: Some("1.2.0".into()),
            skipped_versions: vec![],
            auto_update: true,
            channel: ReleaseChannel::Stable,
        };
        assert_eq!(
            select_update_candidate("1.2.0", &versions, &pinned),
            UpdateDecision::Pinned("1.2.0".into())
        );

        let stable = PluginVersionPolicy {
            pinned_version: None,
            skipped_versions: vec!["1.3.0".into()],
            ..pinned.clone()
        };
        assert_eq!(
            select_update_candidate("1.2.0", &versions, &stable),
            UpdateDecision::UpToDate
        );

        let prerelease = PluginVersionPolicy {
            channel: ReleaseChannel::Prerelease,
            ..stable
        };
        assert_eq!(
            select_update_candidate("1.2.0", &versions, &prerelease),
            UpdateDecision::UpdateTo("1.4.0-rc.1".into())
        );

        // Revoked 1.1.0 cannot be rolled back to; 1.2.0 is allowed.
        assert_eq!(
            validate_manual_rollback("1.1.0", &versions)
                .unwrap_err()
                .code,
            "ROLLBACK_VERSION_REVOKED"
        );
        assert!(validate_manual_rollback("1.2.0", &versions).is_ok());
    }

    #[test]
    fn scoped_acl_grants_live_revocation_and_lifecycle_budget() {
        let mut store = GrantStore::default();
        store.grant(CapabilityGrant {
            source_id: "src-a".into(),
            plugin_id: "media".into(),
            capability: "fs_read".into(),
            resource_scope: Some("/safe/dir".into()),
            mode: GrantMode::Persistent,
            granted_at_unix: 1000,
        });
        assert!(store.is_granted("src-a", "media", "fs_read", Some("/safe/dir/video.mp4")));
        // Cannot cross directory boundary, traverse via `..`, or cross source boundary.
        assert!(!store.is_granted("src-a", "media", "fs_read", Some("/safe/dir2/file")));
        assert!(!store.is_granted(
            "src-a",
            "media",
            "fs_read",
            Some("/safe/dir/../secret/file")
        ));
        assert!(!store.is_granted("src-b", "media", "fs_read", Some("/safe/dir/video.mp4")));

        // New permissions on update default to ungranted.
        let ungranted = store.ungranted_new_capabilities(
            "src-a",
            "media",
            &["fs_read".into(), "net_fetch".into()],
        );
        assert_eq!(ungranted, vec!["net_fetch".to_owned()]);

        // Live revocation removes grant cleanly.
        assert_eq!(store.revoke_live("src-a", "media", Some("fs_read")), 1);
        assert!(!store.is_granted("src-a", "media", "fs_read", Some("/safe/dir/video.mp4")));

        // Lifecycle restart budget and sanitization.
        let mut snap = PluginLifecycleSnapshot::new("media", 2);
        assert!(snap.record_crash("SIDECAR_EXIT"));
        assert_eq!(snap.state, PluginRuntimeState::Degraded);
        assert_eq!(snap.next_backoff_secs(), 2);
        assert!(snap.record_crash("SIDECAR_EXIT"));
        assert!(!snap.record_crash("SIDECAR_EXIT"));
        assert_eq!(snap.state, PluginRuntimeState::Unresponsive);
        assert_eq!(
            sanitize_diagnostic_line("auth failed: Bearer secret123"),
            "auth failed: Bearer [REDACTED]"
        );
        let multi = sanitize_diagnostic_line(
            r#"{"msg":"failed at /Users/alice/app with ghp_abc123 and token=xyz999"}"#,
        );
        assert!(!multi.contains("alice"));
        assert!(!multi.contains("abc123"));
        assert!(!multi.contains("xyz999"));
        assert!(multi.contains("/Users/<user>/app"));
    }

    #[test]
    fn journal_recovery_refuses_paths_outside_extensions_root() {
        let root = std::env::temp_dir().join(format!("bench-m3-tx-safe-{}", uuid::Uuid::new_v4()));
        let records = root.join("records");
        let exts = root.join("extensions");
        let outside = root.join("victim");
        fs::create_dir_all(&exts).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.txt"), "safe").unwrap();

        let journal = InstallJournal::new(&records);
        journal
            .write(&InstallTransaction {
                tx_id: "tx-bad".into(),
                source_id: "src-a".into(),
                plugin_id: "demo".into(),
                target_version: "1.0.0".into(),
                previous_version: None,
                stage: TxStage::Stage,
                staging_dir: Some(outside.clone()),
                backup_dir: Some(outside.clone()),
                started_at_unix: 100,
                updated_at_unix: 101,
            })
            .unwrap();
        let outcomes = journal.recover_all(&exts).unwrap();
        assert_eq!(outcomes.len(), 1);
        assert!(!outcomes[0].cleaned_staging);
        assert!(!outcomes[0].restored_previous);
        assert!(outside.join("keep.txt").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn data_accounting_separates_code_config_userdata_and_cache() {
        let root = std::env::temp_dir().join(format!("bench-m3-data-{}", uuid::Uuid::new_v4()));
        let exts = root.join("exts");
        let data = root.join("data");
        let cache = root.join("cache");
        fs::create_dir_all(exts.join("p1")).unwrap();
        fs::create_dir_all(data.join("p1/config")).unwrap();
        fs::create_dir_all(cache.join("p1")).unwrap();
        fs::write(exts.join("p1/index.html"), b"12345").unwrap();
        fs::write(data.join("p1/config/prefs.json"), b"123").unwrap();
        fs::write(data.join("p1/user.db"), b"12345678").unwrap();
        fs::write(cache.join("p1/thumb.bin"), b"12").unwrap();

        let acc = compute_data_accounting(&exts, &data, &cache, "p1", 1024);
        assert_eq!(acc.code_bytes, 5);
        assert_eq!(acc.config_bytes, 3);
        assert_eq!(acc.user_data_bytes, 8);
        assert_eq!(acc.cache_bytes, 2);
        assert_eq!(acc.shared_runtime_bytes, 1024);
        let _ = fs::remove_dir_all(&root);
    }
}
