//! Host-only IPC commands exposing M2 encrypted sources, M3 data accounting,
//! and M5 unified task queue & workflow DAG previews to the Bench frontend.
//! None of these commands are added to `EXTENSION_ALLOWED_COMMANDS`.

use std::{fs, path::PathBuf, time::Duration};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::Utc;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, Runtime};

use crate::app_manager::types::OperationResult;
use crate::error::{AppError, AppResult};

use super::{
    encrypted_v2::{
        decrypt_blob_for_device, verify_outer_registry, DeviceKeypair, InnerCatalogV2,
        RevisionWatermarkStore,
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
    manifest::{self, MANIFEST_FILE},
    private_vault, records, EXT_DATA_DIR_NAME, EXT_DIR_NAME,
};

const V2_FETCH_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_V2_BLOB_BYTES: usize = 64 * 1024 * 1024;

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
    let trimmed = raw.trim().trim_end_matches('/');
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| AppError::invalid_input("Encrypted source URL must be a valid HTTPS URL."))?;
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::invalid_input(
            "Encrypted source URL must use HTTPS without embedded credentials.",
        ));
    }
    Ok(trimmed.to_owned())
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

async fn anonymous_get_bytes(url: &str, max_bytes: usize) -> AppResult<Vec<u8>> {
    let client = reqwest::Client::builder()
        .timeout(V2_FETCH_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| AppError::internal(format!("HTTP client init failed: {e}")))?;
    // Strictly anonymous request: ZERO Authorization / PAT headers.
    let resp =
        client.get(url).send().await.map_err(|e| {
            AppError::new("V2_NETWORK_ERROR", format!("Anonymous fetch failed: {e}"))
        })?;
    if !resp.status().is_success() {
        return Err(AppError::new(
            "V2_HTTP_ERROR",
            format!("Encrypted source returned HTTP {}", resp.status().as_u16()),
        ));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::new("V2_NETWORK_ERROR", format!("Read response failed: {e}")))?;
    if bytes.len() > max_bytes {
        return Err(AppError::new(
            "V2_BLOB_TOO_LARGE",
            "Encrypted resource exceeded maximum allowed size.",
        ));
    }
    Ok(bytes.to_vec())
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
        super::encrypted_v2::MAX_OUTER_REGISTRY_BYTES,
    )
    .await?;
    let records_root = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?
        .join("extension-records");
    let wm_store = RevisionWatermarkStore::new(&records_root);
    let preliminary: serde_json::Value = serde_json::from_slice(&outer_bytes)
        .map_err(|_| AppError::new("V2_SCHEMA_INVALID", "Invalid outer registry JSON."))?;
    let src_id = preliminary
        .get("sourceId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::new("V2_SCHEMA_INVALID", "Missing sourceId in outer registry."))?;
    let highest = wm_store.highest_for(src_id)?;

    let (outer, _active_pk) = verify_outer_registry(&outer_bytes, &root_pk, highest, Utc::now())?;
    let blob_url = format!("{base}/blobs/{}", outer.catalog_blob.resource_id);
    let catalog_ct = anonymous_get_bytes(&blob_url, MAX_V2_BLOB_BYTES).await?;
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

    let app_data = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir: {e}")))?;
    let records_root = app_data.join("extension-records");
    let exts_root = app_data.join(EXT_DIR_NAME);
    fs::create_dir_all(&exts_root).map_err(|e| AppError::io(format!("create exts dir: {e}")))?;

    let outer_bytes = anonymous_get_bytes(
        &format!("{base}/registry-v2.json"),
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
    let (outer, _) = verify_outer_registry(&outer_bytes, &root_pk, highest, Utc::now())?;

    let _tx_lock = acquire_plugin_tx_lock(&outer.source_id, &plugin_id)?;
    let journal = InstallJournal::new(&records_root);
    let staging_dir = exts_root.join(format!(".v2-stage-{plugin_id}-{}", uuid::Uuid::new_v4()));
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

    let catalog_ct = anonymous_get_bytes(
        &format!("{base}/blobs/{}", outer.catalog_blob.resource_id),
        MAX_V2_BLOB_BYTES,
    )
    .await?;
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

    if inner
        .revoked
        .iter()
        .any(|r| r.id == plugin_id && r.version == version)
    {
        let _ = journal.remove(&outer.source_id, &plugin_id);
        return Err(AppError::new(
            "V2_VERSION_REVOKED",
            "This plugin version has been revoked.",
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
        .ok_or_else(|| AppError::invalid_input("Requested plugin version not found or yanked."))?;

    let pkg_ct = anonymous_get_bytes(
        &format!("{base}/blobs/{}", ver_entry.package_blob.resource_id),
        MAX_V2_BLOB_BYTES,
    )
    .await?;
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
    if pkg_zip.len() as u64 != ver_entry.plaintext_size || actual_sha != ver_entry.plaintext_sha256
    {
        let _ = journal.remove(&outer.source_id, &plugin_id);
        return Err(AppError::new(
            "V2_PLAINTEXT_MISMATCH",
            "Decrypted package digest does not match signed inner catalog.",
        ));
    }

    tx.stage = TxStage::Stage;
    tx.updated_at_unix = Utc::now().timestamp();
    journal.write(&tx)?;

    let tmp_zip = staging_dir.with_extension("zip");
    fs::create_dir_all(&staging_dir)
        .map_err(|e| AppError::io(format!("create v2 staging dir: {e}")))?;
    fs::write(&tmp_zip, &*pkg_zip).map_err(|e| AppError::io(format!("write tmp zip: {e}")))?;
    let extract_res =
        extraction::extract_extension_zip(&tmp_zip, &staging_dir, &ExtractLimits::default());
    let _ = fs::remove_file(&tmp_zip);
    if let Err(e) = extract_res {
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = journal.remove(&outer.source_id, &plugin_id);
        return Err(e);
    }

    // Validate manifest & per-file integrity before promoting.
    let manifest_raw = fs::read_to_string(staging_dir.join(MANIFEST_FILE))
        .map_err(|e| AppError::io(format!("read staged manifest: {e}")))?;
    let parsed_manifest = manifest::ExtensionManifest::parse(&manifest_raw)?;
    parsed_manifest.validate()?;
    if parsed_manifest.id != plugin_id || parsed_manifest.version != version {
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = journal.remove(&outer.source_id, &plugin_id);
        return Err(AppError::invalid_input(
            "Staged manifest id/version does not match requested encrypted package.",
        ));
    }
    integrity::verify_bundle_integrity(&staging_dir, &parsed_manifest)?;

    tx.stage = TxStage::Commit;
    tx.updated_at_unix = Utc::now().timestamp();
    journal.write(&tx)?;

    let live_dir = exts_root.join(&plugin_id);
    extraction::promote_staged_bundle(&staging_dir, &live_dir, || {
        records::record_verified_version(&app, &plugin_id, &version)?;
        Ok(())
    })?;
    wm_store.advance(&outer.source_id, outer.revision)?;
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
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    let _ = queue.reconcile_after_restart()?;
    let raw = match fs::read(task_queue_path(&app)?) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(AppError::io(format!("read tasks: {e}"))),
    };
    let map: std::collections::BTreeMap<String, BackgroundTask> =
        serde_json::from_slice(&raw).unwrap_or_default();
    Ok(map.into_values().collect())
}

/// M5.2: Submit an idempotent background task.
#[tauri::command]
pub fn ext_tasks_submit(
    app: AppHandle,
    owner: String,
    idempotency_key: String,
    lane: TaskLane,
) -> AppResult<BackgroundTask> {
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    let (task, _) = queue.submit(owner, idempotency_key, lane)?;
    Ok(task)
}

/// M5.2: Cancel a queued/running background task.
#[tauri::command]
pub fn ext_tasks_cancel(app: AppHandle, task_id: String) -> AppResult<bool> {
    let path = task_queue_path(&app)?;
    let mut queue = TaskQueue::open(path)?;
    queue.cancel(&task_id)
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
