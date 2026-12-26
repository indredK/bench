//! Host-only IPC commands exposing M2 encrypted sources, M3 data accounting,
//! and M5 unified task queue & workflow DAG previews to the Bench frontend.
//! None of these commands are added to `EXTENSION_ALLOWED_COMMANDS`.

use std::{fs, path::PathBuf, sync::Mutex, time::Duration};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, Runtime};

use crate::app_manager::types::OperationResult;
use crate::error::{AppError, AppResult};

use super::{
    audit::{self, AuditEvent},
    encrypted_v2::{
        decrypt_blob_for_device, is_valid_resource_id, verify_outer_registry, DeviceKeypair,
        InnerCatalogV2, InnerRevocationV2, RevisionWatermarkStore,
    },
    extraction::{self, ExtractLimits},
    host_workflows::{
        topological_order, BackgroundTask, TaskLane, TaskQueue, WorkflowDag, WorkflowStep,
    },
    integrity,
    lifecycle::{
        acquire_plugin_tx_lock, compute_data_accounting, InstallJournal, InstallTransaction,
        PluginDataAccounting, TxStage,
    },
    manifest::{self, ExtensionDistribution, MANIFEST_FILE},
    market, private_vault, records, registry, EXT_DATA_DIR_NAME, EXT_DIR_NAME,
};

const V2_FETCH_TIMEOUT: Duration = Duration::from_secs(30);
const V2_PACKAGE_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_V2_BLOB_BYTES: usize = 64 * 1024 * 1024;
static TASK_QUEUE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceIdentityDto {
    pub device_id: String,
    pub public_key_b64: String,
    pub fingerprint_sha256: String,
    pub enroll_request_json: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedVersionDto {
    pub version: String,
    pub platforms: Vec<String>,
    pub engines_bench: String,
    pub plaintext_size: u64,
    pub yanked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedPluginDto {
    pub id: String,
    pub display_en: String,
    pub display_zh: Option<String>,
    pub versions: Vec<EncryptedVersionDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedCatalogViewDto {
    pub source_id: String,
    pub revision: u64,
    pub expires_at: String,
    pub plugins: Vec<EncryptedPluginDto>,
    pub revoked_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowPreviewDto {
    pub workflow_id: String,
    pub ordered_steps: Vec<String>,
    pub step_count: usize,
}

fn load_or_create_device<R: Runtime>(app: &AppHandle<R>) -> AppResult<DeviceKeypair> {
    let app_id = app.config().identifier.clone();
    if let Some(existing) = DeviceKeypair::load_from_keyring(&app_id)? {
        return Ok(existing);
    }
    let host_tag = std::env::consts::OS;
    let short_id = &uuid::Uuid::new_v4().to_string()[..8];
    let kp = DeviceKeypair::generate(format!("bench-{host_tag}-{short_id}"));
    kp.save_to_keyring(&app_id)?;
    Ok(kp)
}

fn validate_https_base(raw: &str) -> AppResult<String> {
    let base = registry::normalize_base(raw).ok_or_else(|| {
        AppError::invalid_input(
            "Encrypted source URL must use HTTPS without embedded credentials, query, or fragment.",
        )
    })?;
    registry::validate_download_url(&base)?;
    Ok(base)
}

fn validate_blob_url(base: &str, resource_id: &str) -> AppResult<String> {
    if !is_valid_resource_id(resource_id) {
        return Err(AppError::forbidden_path(
            "Encrypted blob resourceId contains invalid path characters.",
        ));
    }
    let url = format!("{base}/blobs/{resource_id}");
    registry::validate_download_url(&url)?;
    Ok(url)
}

fn v2_revocation_hit<'a>(
    revoked: &'a [InnerRevocationV2],
    plugin_id: &str,
    version: &str,
) -> Option<&'a str> {
    revoked.iter().find_map(|entry| {
        if entry.id != plugin_id {
            return None;
        }
        let matcher = registry::RevokedEntry {
            id: entry.id.clone(),
            versions: entry.version.clone(),
            reason: entry.reason.clone(),
            at: None,
        };
        matcher.matches(version).then_some(entry.reason.as_str())
    })
}

fn decode_root_pubkey(b64: &str) -> AppResult<[u8; 32]> {
    let bytes = BASE64
        .decode(b64.trim())
        .map_err(|_| AppError::invalid_input("Invalid Base64 root public key."))?;
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| AppError::invalid_input("Ed25519 root public key must be 32 bytes."))
}

async fn anonymous_get_bytes(url: &str, timeout: Duration, max_bytes: usize) -> AppResult<Vec<u8>> {
    market::fetch_anonymous_bytes(url, timeout, max_bytes).await
}

fn task_queue_path<R: Runtime>(app: &AppHandle<R>) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?;
    Ok(dir.join("extension-records").join("task-queue.json"))
}

/// M2.3: Read or lazily generate this device's X25519 identity stored in OS Keychain.
#[tauri::command]
pub async fn ext_v2_device_status(app: AppHandle) -> AppResult<DeviceIdentityDto> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let app_clone = app.clone();
    let kp = tokio::task::spawn_blocking(move || load_or_create_device(&app_clone))
        .await
        .map_err(|_| AppError::task_failed("Device identity task failed."))??;
    let req = kp.export_enroll_request(7 * 86_400);
    let enroll_request_json = serde_json::to_string_pretty(&req)
        .map_err(|e| AppError::internal(format!("serialize enroll request: {e}")))?;
    Ok(DeviceIdentityDto {
        device_id: kp.device_id.clone(),
        public_key_b64: kp.public_key_b64(),
        fingerprint_sha256: kp.fingerprint_sha256(),
        enroll_request_json,
    })
}

/// M2.1/M2.7: Anonymously fetch, verify Ed25519 signature + anti-rollback watermark,
/// and decrypt the inner catalog using this device's Keychain X25519 key.
#[tauri::command]
pub async fn ext_v2_fetch_catalog(
    app: AppHandle,
    base_url: String,
    root_pubkey_b64: String,
) -> AppResult<EncryptedCatalogViewDto> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let base = validate_https_base(&base_url)?;
    let root_pk = decode_root_pubkey(&root_pubkey_b64)?;
    let app_clone = app.clone();
    let device = tokio::task::spawn_blocking(move || load_or_create_device(&app_clone))
        .await
        .map_err(|_| AppError::task_failed("Device identity task failed."))??;

    let outer_bytes = anonymous_get_bytes(
        &format!("{base}/registry-v2.json"),
        V2_FETCH_TIMEOUT,
        super::encrypted_v2::MAX_OUTER_REGISTRY_BYTES,
    )
    .await?;
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?;
    let records_root = app_data.join("extension-records");
    let wm_store = RevisionWatermarkStore::new(&records_root);
    let preliminary: serde_json::Value = serde_json::from_slice(&outer_bytes)
        .map_err(|_| AppError::new("V2_SCHEMA_INVALID", "Invalid outer registry JSON."))?;
    let src_id = preliminary
        .get("sourceId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::new("V2_SCHEMA_INVALID", "Missing sourceId in outer registry."))?;
    let highest = wm_store.highest_for(src_id)?;

    let (outer, _active_pk) = verify_outer_registry(&outer_bytes, &root_pk, highest, Utc::now())?;
    if outer.source_id != src_id {
        return Err(AppError::new(
            "V2_SCHEMA_INVALID",
            "Outer registry sourceId mismatch.",
        ));
    }
    let blob_url = validate_blob_url(&base, &outer.catalog_blob.resource_id)?;
    let catalog_ct = anonymous_get_bytes(&blob_url, V2_FETCH_TIMEOUT, MAX_V2_BLOB_BYTES).await?;
    let inner_plain = decrypt_blob_for_device(
        &catalog_ct,
        &outer.catalog_blob,
        &outer.source_id,
        outer.revision,
        "catalog",
        &device,
    )?;
    let inner: InnerCatalogV2 = serde_json::from_slice(&inner_plain).map_err(|_| {
        AppError::new(
            "V2_INNER_SCHEMA_INVALID",
            "Decrypted inner catalog failed schema validation.",
        )
    })?;
    if inner.source_id != outer.source_id || inner.revision != outer.revision {
        return Err(AppError::new(
            "V2_INNER_SCHEMA_INVALID",
            "Inner catalog sourceId or revision does not match signed outer header.",
        ));
    }
    wm_store.advance(&outer.source_id, outer.revision)?;

    // Enforce encrypted-v2 revocations on installed plugins bound to this v2 source.
    if !inner.revoked.is_empty() {
        let location_hash = records::digest(&base);
        if let Ok(installed) = super::commands::ext_list_installed(app.clone()) {
            let _activation = super::activation::guard()?;
            for summary in &installed {
                let bound = records::Receipt::read(&app, &summary.id)?.is_some_and(|r| {
                    r.channel == "encrypted-v2"
                        && r.source_id == outer.source_id
                        && r.location_hash == location_hash
                });
                if !bound {
                    continue;
                }
                if let Some(reason) =
                    v2_revocation_hit(&inner.revoked, &summary.id, &summary.version)
                {
                    let dir = app_data.join(EXT_DIR_NAME).join(&summary.id);
                    let disabled = super::activation::revoke(&dir);
                    let stopped = super::commands::stop_extension(&app, &summary.id);
                    if disabled.and(stopped).is_ok() && !summary.revoked {
                        audit::record(
                            &app,
                            AuditEvent::RevokeHit,
                            &summary.id,
                            Some(&summary.version),
                            Some(reason),
                        );
                    }
                }
            }
        }
    }

    Ok(EncryptedCatalogViewDto {
        source_id: outer.source_id,
        revision: outer.revision,
        expires_at: outer.expires_at,
        revoked_count: inner.revoked.len(),
        plugins: inner
            .plugins
            .into_iter()
            .map(|p| EncryptedPluginDto {
                id: p.id,
                display_en: p.display_en,
                display_zh: p.display_zh,
                versions: p
                    .versions
                    .into_iter()
                    .map(|v| EncryptedVersionDto {
                        version: v.version,
                        platforms: v.platforms,
                        engines_bench: v.engines_bench,
                        plaintext_size: v.plaintext_size,
                        yanked: v.yanked,
                    })
                    .collect(),
            })
            .collect(),
    })
}

/// M2.7 + M3.1: Anonymously download, decrypt, verify, and atomically install a plugin
/// from an encrypted v2 source with persistent transaction journal protection.
#[tauri::command]
pub async fn ext_v2_install_plugin(
    app: AppHandle,
    base_url: String,
    root_pubkey_b64: String,
    plugin_id: String,
    version: String,
) -> AppResult<OperationResult> {
    let _mutation = super::mutation_guard()?;
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    if !manifest::is_valid_extension_id(&plugin_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{plugin_id}`"
        )));
    }
    if !manifest::is_valid_semver(&version) {
        return Err(AppError::invalid_input(format!(
            "invalid extension version `{version}`"
        )));
    }
    let base = validate_https_base(&base_url)?;
    let root_pk = decode_root_pubkey(&root_pubkey_b64)?;
    let app_clone = app.clone();
    let device = tokio::task::spawn_blocking(move || load_or_create_device(&app_clone))
        .await
        .map_err(|_| AppError::task_failed("Device identity task failed."))??;

    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?;
    let records_root = app_data.join("extension-records");
    let exts_root = app_data.join(EXT_DIR_NAME);
    fs::create_dir_all(&exts_root).map_err(|e| AppError::io(format!("create exts dir: {e}")))?;

    let outer_bytes = anonymous_get_bytes(
        &format!("{base}/registry-v2.json"),
        V2_FETCH_TIMEOUT,
        super::encrypted_v2::MAX_OUTER_REGISTRY_BYTES,
    )
    .await?;
    let wm_store = RevisionWatermarkStore::new(&records_root);
    let preliminary: serde_json::Value = serde_json::from_slice(&outer_bytes)
        .map_err(|_| AppError::new("V2_SCHEMA_INVALID", "Invalid outer registry JSON."))?;
    let src_id = preliminary
        .get("sourceId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::new("V2_SCHEMA_INVALID", "Missing sourceId."))?;
    let highest = wm_store.highest_for(src_id)?;
    let (outer, active_pk) = verify_outer_registry(&outer_bytes, &root_pk, highest, Utc::now())?;
    if outer.source_id != src_id {
        return Err(AppError::new(
            "V2_SCHEMA_INVALID",
            "Outer registry sourceId mismatch.",
        ));
    }

    let _tx_lock = acquire_plugin_tx_lock(&outer.source_id, &plugin_id)?;
    let journal = InstallJournal::new(&records_root);
    let staging_dir = exts_root.join(format!(".v2-stage-{plugin_id}-{}", uuid::Uuid::new_v4()));
    let tmp_zip = exts_root.join(format!(".v2-dl-{plugin_id}-{}.zip", uuid::Uuid::new_v4()));
    let now_unix = Utc::now().timestamp();
    let mut tx = InstallTransaction {
        tx_id: uuid::Uuid::new_v4().to_string(),
        source_id: outer.source_id.clone(),
        plugin_id: plugin_id.clone(),
        target_version: version.clone(),
        previous_version: None,
        stage: TxStage::Download,
        staging_dir: Some(staging_dir.clone()),
        backup_dir: None,
        started_at_unix: now_unix,
        updated_at_unix: now_unix,
    };
    journal.write(&tx)?;

    let outcome: AppResult<()> = async {
        let catalog_url = validate_blob_url(&base, &outer.catalog_blob.resource_id)?;
        let catalog_ct =
            anonymous_get_bytes(&catalog_url, V2_FETCH_TIMEOUT, MAX_V2_BLOB_BYTES).await?;
        let inner_plain = decrypt_blob_for_device(
            &catalog_ct,
            &outer.catalog_blob,
            &outer.source_id,
            outer.revision,
            "catalog",
            &device,
        )?;
        let inner: InnerCatalogV2 = serde_json::from_slice(&inner_plain)
            .map_err(|_| AppError::new("V2_INNER_SCHEMA_INVALID", "Invalid inner catalog."))?;
        if inner.source_id != outer.source_id || inner.revision != outer.revision {
            return Err(AppError::new(
                "V2_INNER_SCHEMA_INVALID",
                "Inner catalog sourceId or revision does not match signed outer header.",
            ));
        }

        if let Some(reason) = v2_revocation_hit(&inner.revoked, &plugin_id, &version) {
            return Err(AppError::new(
                "V2_VERSION_REVOKED",
                format!("This plugin version has been revoked: {reason}"),
            ));
        }

        let ver_entry = inner
            .plugins
            .iter()
            .find(|p| p.id == plugin_id)
            .and_then(|p| {
                p.versions
                    .iter()
                    .find(|v| v.version == version && !v.yanked)
            })
            .ok_or_else(|| {
                AppError::invalid_input("Requested plugin version not found or yanked.")
            })?;

        let pkg_url = validate_blob_url(&base, &ver_entry.package_blob.resource_id)?;
        let pkg_ct = anonymous_get_bytes(&pkg_url, V2_PACKAGE_TIMEOUT, MAX_V2_BLOB_BYTES).await?;
        let pkg_zip = decrypt_blob_for_device(
            &pkg_ct,
            &ver_entry.package_blob,
            &outer.source_id,
            outer.revision,
            "package",
            &device,
        )?;

        // Verify plaintext ZIP size & SHA-256.
        let digest_bytes = Sha256::digest(&*pkg_zip);
        let mut actual_sha = String::with_capacity(digest_bytes.len() * 2);
        for b in digest_bytes {
            use std::fmt::Write as _;
            let _ = write!(&mut actual_sha, "{b:02x}");
        }
        if pkg_zip.len() as u64 != ver_entry.plaintext_size
            || actual_sha != ver_entry.plaintext_sha256
        {
            return Err(AppError::new(
                "V2_PLAINTEXT_MISMATCH",
                "Decrypted package digest does not match signed inner catalog.",
            ));
        }

        tx.stage = TxStage::Stage;
        tx.updated_at_unix = Utc::now().timestamp();
        journal.write(&tx)?;

        fs::create_dir_all(&staging_dir)
            .map_err(|e| AppError::io(format!("create v2 staging dir: {e}")))?;
        fs::write(&tmp_zip, &*pkg_zip).map_err(|e| AppError::io(format!("write tmp zip: {e}")))?;
        extraction::extract_extension_zip(&tmp_zip, &staging_dir, &ExtractLimits::default())?;
        let _ = fs::remove_file(&tmp_zip);

        // Validate manifest v2, platform, engines, distribution, monotonicity & per-file integrity.
        let manifest_raw = fs::read_to_string(staging_dir.join(MANIFEST_FILE))
            .map_err(|e| AppError::io(format!("read staged manifest: {e}")))?;
        let parsed_manifest = manifest::ExtensionManifest::parse(&manifest_raw)?;
        if parsed_manifest.id != plugin_id || parsed_manifest.version != version {
            return Err(AppError::forbidden_path(
                "Staged manifest id/version does not match requested encrypted package.",
            ));
        }
        if parsed_manifest.distribution != ExtensionDistribution::Market {
            return Err(AppError::forbidden_path(
                "Encrypted package manifest must declare distribution `market`.",
            ));
        }
        parsed_manifest.ensure_supported_host()?;
        let host_version = app.package_info().version.to_string();
        if !parsed_manifest.satisfies_engines(&host_version) {
            return Err(AppError::unsupported(format!(
                "extension `{}` requires bench {}, current host is {host_version}",
                parsed_manifest.id, parsed_manifest.engines.bench
            )));
        }
        integrity::verify_bundle_integrity(&staging_dir, &parsed_manifest)?;
        records::check_version_monotonic(&app, &plugin_id, &version)?;

        let canonical = super::signature::canonical_manifest_text(&manifest_raw)?;
        let receipt = records::Receipt {
            source_id: outer.source_id.clone(),
            location_hash: records::digest(&base),
            manifest_hash: Some(records::digest(&canonical)),
            official: false,
            plugin_id: plugin_id.clone(),
            version: version.clone(),
            sha256: ver_entry.plaintext_sha256.clone(),
            signer: Some(records::digest(&BASE64.encode(active_pk))),
            channel: "encrypted-v2".into(),
        };

        tx.stage = TxStage::Commit;
        tx.updated_at_unix = Utc::now().timestamp();
        journal.write(&tx)?;

        let live_dir = exts_root.join(&plugin_id);
        let _activation = super::activation::guard()?;
        super::commands::stop_extension(&app, &plugin_id)?;
        extraction::promote_staged_bundle(&staging_dir, &live_dir, || receipt.persist(&app))?;
        super::activation::retired(&live_dir);
        if let Ok(marker) = records::removal_marker(&app, &plugin_id) {
            let _ = fs::remove_file(marker);
        }
        wm_store.advance(&outer.source_id, outer.revision)?;
        audit::record(
            &app,
            AuditEvent::Install,
            &plugin_id,
            Some(&version),
            Some("encrypted-v2"),
        );
        Ok(())
    }
    .await;

    let _ = fs::remove_file(&tmp_zip);
    if let Err(error) = outcome {
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = journal.remove(&outer.source_id, &plugin_id);
        audit::record(
            &app,
            AuditEvent::VerifyFail,
            &plugin_id,
            Some(&version),
            Some(&error.message),
        );
        return Err(error);
    }
    let _ = journal.remove(&outer.source_id, &plugin_id);

    Ok(OperationResult {
        success: true,
        message: format!("Installed {plugin_id} v{version} from encrypted source."),
        exit_code: None,
        error_code: None,
        permission_issue: false,
    })
}

/// M3.6: Return code/config/user-data/cache byte breakdown for an installed plugin.
#[tauri::command]
pub fn ext_data_accounting(app: AppHandle, plugin_id: String) -> AppResult<PluginDataAccounting> {
    if !manifest::is_valid_extension_id(&plugin_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{plugin_id}`"
        )));
    }
    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?;
    Ok(compute_data_accounting(
        &app_data.join(EXT_DIR_NAME),
        &app_data.join(EXT_DATA_DIR_NAME),
        &app_data.join("extension-cache"),
        &plugin_id,
        0,
    ))
}

/// M5.2: List persisted background tasks.
#[tauri::command]
pub fn ext_tasks_list(app: AppHandle) -> AppResult<Vec<BackgroundTask>> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let _lock = TASK_QUEUE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    let _ = queue.reconcile_after_restart()?;
    Ok(queue.list())
}

/// M5.2: Submit an idempotent background task.
#[tauri::command]
pub fn ext_tasks_submit(
    app: AppHandle,
    owner: String,
    idempotency_key: String,
    lane: TaskLane,
) -> AppResult<BackgroundTask> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let owner = owner.trim();
    let idempotency_key = idempotency_key.trim();
    if owner.is_empty() || owner.len() > 128 || owner.chars().any(char::is_control) {
        return Err(AppError::invalid_input("Invalid task owner."));
    }
    if idempotency_key.is_empty()
        || idempotency_key.len() > 256
        || idempotency_key.chars().any(char::is_control)
    {
        return Err(AppError::invalid_input("Invalid task idempotency key."));
    }
    let _lock = TASK_QUEUE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    let (task, _) = queue.submit(owner.to_owned(), idempotency_key.to_owned(), lane)?;
    Ok(task)
}

/// M5.2: Cancel a queued/running background task.
#[tauri::command]
pub fn ext_tasks_cancel(app: AppHandle, task_id: String) -> AppResult<bool> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    let task_id = task_id.trim();
    if task_id.is_empty() || task_id.len() > 128 || task_id.chars().any(char::is_control) {
        return Err(AppError::invalid_input("Invalid task ID."));
    }
    let _lock = TASK_QUEUE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    queue.cancel(task_id)
}

/// M5.6: Validate and return the topological execution plan for built-in workflow DAGs.
#[tauri::command]
pub fn ext_workflows_preview(workflow_id: String) -> AppResult<WorkflowPreviewDto> {
    let dag = match workflow_id.as_str() {
        "media-ingest" => WorkflowDag {
            workflow_id: "media-ingest".into(),
            steps: vec![
                WorkflowStep {
                    id: "download".into(),
                    action: "video-download.fetch".into(),
                    depends_on: vec![],
                    required_permission: Some("net_download".into()),
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "extract".into(),
                    action: "ffmpeg.extract_audio".into(),
                    depends_on: vec!["download".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "transcribe".into(),
                    action: "whisper.transcribe".into(),
                    depends_on: vec!["extract".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "summarize".into(),
                    action: "ai.summarize".into(),
                    depends_on: vec!["transcribe".into()],
                    required_permission: None,
                    optional_fallback: true,
                },
                WorkflowStep {
                    id: "vault_write".into(),
                    action: "obsidian.atomic_write".into(),
                    depends_on: vec!["summarize".into()],
                    required_permission: Some("vault_write".into()),
                    optional_fallback: false,
                },
            ],
        },
        "work-briefing" => WorkflowDag {
            workflow_id: "work-briefing".into(),
            steps: vec![
                WorkflowStep {
                    id: "check_updates".into(),
                    action: "app-manager.check_updates".into(),
                    depends_on: vec![],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "github_status".into(),
                    action: "github-workbench.fetch_status".into(),
                    depends_on: vec![],
                    required_permission: Some("github_read".into()),
                    optional_fallback: true,
                },
                WorkflowStep {
                    id: "compose_briefing".into(),
                    action: "host.compose_briefing".into(),
                    depends_on: vec!["check_updates".into(), "github_status".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
                WorkflowStep {
                    id: "notify".into(),
                    action: "host.notify".into(),
                    depends_on: vec!["compose_briefing".into()],
                    required_permission: None,
                    optional_fallback: false,
                },
            ],
        },
        _ => return Err(AppError::invalid_input("Unknown workflow template ID.")),
    };
    let ordered = topological_order(&dag)?;
    let step_count = ordered.len();
    Ok(WorkflowPreviewDto {
        workflow_id: dag.workflow_id,
        ordered_steps: ordered,
        step_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_base_url_blocks_ssrf_and_credentials() {
        assert_eq!(
            validate_https_base("https://raw.githubusercontent.com/org/repo/main/").unwrap(),
            "https://raw.githubusercontent.com/org/repo/main"
        );
        for bad in [
            "http://example.org/repo",
            "https://127.0.0.1/repo",
            "https://localhost/repo",
            "https://169.254.169.254/latest/meta-data",
            "https://10.0.0.1/repo",
            "https://user:pass@example.org/repo",
            "https://example.org/repo?foo=1",
            "https://example.org/repo#frag",
        ] {
            assert!(
                validate_https_base(bad).is_err(),
                "expected `{bad}` to be rejected"
            );
        }
    }

    #[test]
    fn v2_blob_url_rejects_resource_id_traversal() {
        let base = "https://raw.githubusercontent.com/org/repo/main";
        assert_eq!(
            validate_blob_url(base, "blob-cat_001.enc").unwrap(),
            "https://raw.githubusercontent.com/org/repo/main/blobs/blob-cat_001.enc"
        );
        for bad in ["../secret", "a/b", "a\\b", "blob?x=1", "blob#1", ""] {
            assert_eq!(
                validate_blob_url(base, bad).unwrap_err().code,
                "FORBIDDEN_PATH",
                "expected resource_id `{bad}` to be rejected"
            );
        }
    }

    #[test]
    fn v2_revocation_hit_supports_wildcard_ranges_and_fail_closed() {
        let revoked = vec![
            InnerRevocationV2 {
                id: "evil".into(),
                version: "*".into(),
                reason: "malware".into(),
            },
            InnerRevocationV2 {
                id: "buggy".into(),
                version: "<=1.2.0".into(),
                reason: "vuln".into(),
            },
        ];
        assert_eq!(
            v2_revocation_hit(&revoked, "evil", "9.9.9"),
            Some("malware")
        );
        assert_eq!(v2_revocation_hit(&revoked, "buggy", "1.2.0"), Some("vuln"));
        assert_eq!(v2_revocation_hit(&revoked, "buggy", "1.2.1"), None);
    }
}
