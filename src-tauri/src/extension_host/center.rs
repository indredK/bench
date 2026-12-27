//! Built-in center. Only the signed pointer and opaque ciphertext are public.
use super::{
    encrypted_v2::{self, DeviceKeypair, EncryptedBlobRef, RevisionWatermarkStore},
    manifest::is_valid_sha256_hex,
    market::fetch_anonymous_bytes,
    private_vault, registry, runtime,
};
use crate::error::{AppError, AppResult};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use chrono::{DateTime, Utc};
use serde::Deserialize;

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{Arc, RwLock},
    time::Duration,
};
use zeroize::Zeroizing;

pub(super) const ROOT_KEY: &str = "/p0YZ+BuJqHR57WaAa72qE04YZ2E51wQfoVk1b1IKdo=";
const SOURCE: &str = "bench-center-v1";
const URL:&str="https://raw.githubusercontent.com/kindred-plugin-market/bench-registry-encrypted/main/channel.json";
const RELEASE: &str =
    "https://github.com/kindred-plugin-market/bench-registry-encrypted/releases/download";
pub(crate) const DOCUMENTS:&str="https://raw.githubusercontent.com/kindred-plugin-market/bench-registry-encrypted/main/documents/";
const LIMIT: u64 = 256 * 1024 * 1024;
const INDEX_LIMIT: u64 = 4 * 1024 * 1024;
const WAIT: Duration = Duration::from_secs(45);
static REFRESH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static ACTIVE: RwLock<Option<Arc<Snapshot>>> = RwLock::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Inner {
    source_id: String,
    revision: u64,
    registry: registry::RegistryDoc,
    runtime: runtime::Catalog,
    docs: BTreeMap<String, String>,
    files: BTreeMap<String, EncryptedBlobRef>,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    local_blob: EncryptedBlobRef,
}
pub(super) struct Snapshot {
    inner: Inner,
    tag: String,
    expires: DateTime<Utc>,
    device: DeviceKeypair,
}
fn invalid() -> AppError {
    AppError::new("V2_SCHEMA_INVALID", "Invalid encrypted center release")
}
fn unlocked() -> AppResult<()> {
    if !private_vault::is_unlocked() {
        return Err(AppError::new(
            "VAULT_LOCKED",
            "Unlock the extension center first.",
        ));
    }
    Ok(())
}
pub(super) fn root_key() -> AppResult<[u8; 32]> {
    STANDARD
        .decode(ROOT_KEY)
        .map_err(|_| invalid())?
        .try_into()
        .map_err(|_| invalid())
}
fn object_url(tag: &str, id: &str) -> AppResult<String> {
    if !is_valid_sha256_hex(tag) || !is_valid_sha256_hex(id) {
        return Err(invalid());
    }
    Ok(format!("{RELEASE}/r-{tag}/{id}"))
}
fn check_blob(blob: &EncryptedBlobRef, limit: u64) -> AppResult<()> {
    if !(17..=limit + 16).contains(&blob.size)
        || !is_valid_sha256_hex(&blob.resource_id)
        || !is_valid_sha256_hex(&blob.sha256)
        || blob.envelopes.len() != 1
    {
        return Err(invalid());
    }
    Ok(())
}
pub(super) fn clear() {
    *ACTIVE.write().unwrap_or_else(|e| e.into_inner()) = None;
}
pub(super) fn current() -> AppResult<Arc<Snapshot>> {
    unlocked()?;
    ACTIVE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .filter(|s| s.expires > Utc::now())
        .ok_or_else(|| AppError::new("V2_REFRESH_REQUIRED", "Refresh the encrypted center first."))
}
fn storage() -> AppResult<PathBuf> {
    Ok(runtime::ROOT
        .get()
        .ok_or_else(invalid)?
        .with_file_name("center"))
}
fn device() -> AppResult<DeviceKeypair> {
    let device = DeviceKeypair::load_from_keyring("com.bench.app.center")?
        .ok_or_else(|| AppError::new("V2_DEVICE_NOT_AUTHORIZED", "This device is not enrolled."))?;
    if device.device_id != device.fingerprint_sha256() {
        return Err(invalid());
    }
    Ok(device)
}
fn read_limited(path: &std::path::Path, limit: u64) -> AppResult<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    use std::io::Read;
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != meta.len() {
        return Err(invalid());
    }
    Ok(bytes)
}
fn cache_dir() -> AppResult<PathBuf> {
    let dir = storage()?.with_file_name("runtime-cache");
    if dir.is_symlink() {
        return Err(invalid());
    }
    Ok(dir)
}
pub(super) fn cached(digest: &str) -> bool {
    let Ok(snap) = current() else { return false };
    let Some(blob) = snap.inner.files.get(digest) else {
        return false;
    };
    cache_dir()
        .and_then(|d| {
            let p = d.join(&blob.resource_id);
            if p.is_symlink() {
                return Err(invalid());
            }
            super::market::sha256_and_size(&p)
        })
        .is_ok_and(|(sha, size)| sha == blob.sha256 && size == blob.size)
}
impl Snapshot {
    pub(super) fn registry(&self) -> registry::RegistryDoc {
        self.inner.registry.clone()
    }
    pub(super) fn runtime(&self) -> runtime::Catalog {
        self.inner.runtime.clone()
    }
    pub(super) fn revision(&self) -> String {
        self.tag.clone()
    }
    fn validate(&self) -> AppResult<()> {
        let data = &self.inner;
        registry::validate_registry_doc(&data.registry)?;
        for row in &data.registry.extensions {
            runtime::validate_declaration(row, "center-v1")?;
            for v in &row.versions {
                let blob = data.files.get(&v.sha256).ok_or_else(invalid)?;
                check_blob(blob, LIMIT)?;
                if v.size != blob.size - 16
                    || v.download_url != object_url(&self.tag, &blob.resource_id)?
                {
                    return Err(invalid());
                }
            }
        }
        data.runtime.validate_channel(&data.files)?;
        check_blob(&data.local_blob, LIMIT)
    }
    async fn open(&self, digest: &str, kind: &str) -> AppResult<Zeroizing<Vec<u8>>> {
        unlocked()?;
        let blob = self.inner.files.get(digest).ok_or_else(invalid)?;
        check_blob(blob, LIMIT)?;
        let url = object_url(&self.tag, &blob.resource_id)?;
        let path = if kind == "runtime" {
            Some(cache_dir()?.join(&blob.resource_id))
        } else {
            None
        };
        let hit = path
            .as_ref()
            .and_then(|p| read_limited(p, blob.size).ok())
            .filter(|ct| encrypted_v2::sha256_hex(ct) == blob.sha256);
        let fill = hit.is_none();
        let ct = match hit {
            Some(ct) => ct,
            None => {
                fetch_anonymous_bytes(&url, Duration::from_secs(600), blob.size as usize).await?
            }
        };
        let key = self.device.clone();
        let rev = self.inner.revision;
        let blob = blob.clone();
        let kind = kind.to_owned();
        let raw = tokio::task::spawn_blocking(move || {
            let raw = encrypted_v2::decrypt_blob_for_device(&ct, &blob, SOURCE, rev, &kind, &key)?;
            if let Some(p) = path.filter(|_| fill) {
                if let Some(parent) = p.parent() {
                    let _ = fs::create_dir_all(parent)
                        .and_then(|_| crate::persistence::atomic_write(&p, &ct));
                }
            }
            Ok::<_, AppError>(raw)
        })
        .await
        .map_err(|_| invalid())??;
        if encrypted_v2::sha256_hex(&raw) != digest {
            return Err(invalid());
        }
        if current()?.tag != self.tag {
            return Err(AppError::new(
                "MARKET_ENTRY_CHANGED",
                "Catalog changed during download",
            ));
        }
        Ok(raw)
    }
}
fn decode(
    outer: &encrypted_v2::OuterRegistryV2,
    ct: &[u8],
    device: DeviceKeypair,
) -> AppResult<Snapshot> {
    if outer.source_id != SOURCE || outer.revision == 0 {
        return Err(invalid());
    }
    check_blob(&outer.catalog_blob, INDEX_LIMIT)?;
    let raw = encrypted_v2::decrypt_blob_for_device(
        ct,
        &outer.catalog_blob,
        SOURCE,
        outer.revision,
        "catalog",
        &device,
    )?;
    let mut inner: Inner = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    if inner.source_id != SOURCE || inner.revision != outer.revision {
        return Err(invalid());
    }
    // The first signed catalog used a bare digest as a logical tag. GitHub
    // requires a prefix. Never use an untrusted URL to fetch an object.
    if inner.revision == 1 {
        for row in &mut inner.registry.extensions {
            for v in &mut row.versions {
                let blob = inner.files.get(&v.sha256).ok_or_else(invalid)?;
                let tag = &outer.catalog_blob.resource_id;
                if v.download_url == format!("{RELEASE}/{tag}/{}", blob.resource_id) {
                    v.download_url = object_url(tag, &blob.resource_id)?;
                }
            }
        }
    }
    let snap = Snapshot {
        inner,
        tag: outer.catalog_blob.resource_id.clone(),
        expires: outer.expires_at.parse().map_err(|_| invalid())?,
        device,
    };
    snap.validate()?;
    Ok(snap)
}
pub(super) async fn fetch() -> AppResult<Arc<Snapshot>> {
    load(false).await
}
pub(super) async fn offline() -> AppResult<Arc<Snapshot>> {
    load(true).await
}
async fn load(offline: bool) -> AppResult<Arc<Snapshot>> {
    let _guard = REFRESH.lock().await;
    unlocked()?;
    let dir = storage()?;
    let wm = RevisionWatermarkStore::new(&dir);
    if dir.is_symlink() {
        return Err(invalid());
    }
    let pointer = dir.join("channel.json");
    let raw = if offline {
        read_limited(&pointer, encrypted_v2::MAX_OUTER_REGISTRY_BYTES as u64)?
    } else {
        fetch_anonymous_bytes(URL, WAIT, encrypted_v2::MAX_OUTER_REGISTRY_BYTES).await?
    };
    let (outer, _) = encrypted_v2::verify_outer_registry(
        &raw,
        &root_key()?,
        wm.highest_for(SOURCE)?,
        Utc::now(),
    )?;
    if outer.source_id != SOURCE || outer.key_rotation.is_some() {
        return Err(invalid());
    }
    check_blob(&outer.catalog_blob, INDEX_LIMIT)?;
    let tag = &outer.catalog_blob.resource_id;
    if let Ok(prev) = current() {
        if prev.tag == *tag && prev.inner.revision == outer.revision {
            return Ok(prev);
        }
        if prev.inner.revision >= outer.revision {
            return Err(invalid());
        }
    }
    let key = tokio::task::spawn_blocking(device)
        .await
        .map_err(|_| invalid())??;
    let encrypted = dir.join(tag);
    let ct = if offline {
        read_limited(&encrypted, outer.catalog_blob.size)?
    } else {
        fetch_anonymous_bytes(
            &object_url(tag, tag)?,
            WAIT,
            outer.catalog_blob.size as usize,
        )
        .await?
    };
    let snap = Arc::new(decode(&outer, &ct, key)?);
    unlocked()?;
    wm.advance(SOURCE, outer.revision)?;
    if !offline && crate::persistence::atomic_write(&encrypted, &ct).is_ok() {
        let _ = crate::persistence::atomic_write(&pointer, &raw);
    }
    let mut active = ACTIVE.write().unwrap_or_else(|e| e.into_inner());
    unlocked()?;
    *active = Some(snap.clone());
    Ok(snap)
}
pub(super) async fn ensure() -> AppResult<Arc<Snapshot>> {
    if let Ok(s) = current() {
        return Ok(s);
    }
    fetch().await
}
pub(super) async fn bytes(
    digest: &str,
    kind: &str,
    tag: Option<&str>,
) -> AppResult<Zeroizing<Vec<u8>>> {
    let snap = current()?;
    if tag.is_some_and(|t| t != snap.tag) {
        return Err(invalid());
    }
    snap.open(digest, kind).await
}
pub(crate) async fn document(file: &str) -> AppResult<Vec<u8>> {
    let snap = if matches!(file, "registry.json" | "rules.json") {
        fetch().await?
    } else {
        ensure().await?
    };
    let data = snap.inner.docs.get(file).ok_or_else(invalid)?;
    STANDARD.decode(data).map_err(|_| invalid())
}
#[cfg(target_os = "macos")]
pub(crate) fn local_bytes() -> AppResult<Zeroizing<Vec<u8>>> {
    let snap = tauri::async_runtime::block_on(ensure())?;
    let blob = &snap.inner.local_blob;
    check_blob(blob, LIMIT)?;
    let file = dirs::data_dir()
        .ok_or_else(invalid)?
        .join("BenchLocal/objects")
        .join(&blob.resource_id);
    let meta = fs::symlink_metadata(&file)?;
    if !meta.is_file() || meta.len() != blob.size {
        return Err(invalid());
    }
    let data = encrypted_v2::decrypt_blob_for_device(
        &fs::read(file)?,
        blob,
        SOURCE,
        snap.inner.revision,
        "local",
        &snap.device,
    )?;
    unlocked()?;
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verify_local_release() {
        let Some(dir) = std::env::var_os("BENCH_VERIFY_LOCAL_RELEASE") else {
            return;
        };
        let dir = PathBuf::from(dir);
        let dest = dir.join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dest).unwrap();
        let raw = fs::read(dir.join("channel.json")).unwrap();
        let (outer, _) =
            encrypted_v2::verify_outer_registry(&raw, &root_key().unwrap(), 0, Utc::now()).unwrap();
        let read =
            |b: &EncryptedBlobRef| fs::read(dir.join("encrypted").join(&b.resource_id)).unwrap();
        let ct = read(&outer.catalog_blob);
        assert!(decode(&outer, &ct, DeviceKeypair::generate("unauthorized")).is_err());
        let snap = decode(&outer, &ct, device().unwrap()).unwrap();
        let inner = &snap.inner;
        let mut expected = inner
            .files
            .values()
            .map(|b| b.resource_id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(expected.insert(outer.catalog_blob.resource_id.clone()));
        let present = fs::read_dir(dir.join("encrypted"))
            .unwrap()
            .map(|item| item.unwrap().file_name().into_string().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(expected, present, "Unbound or missing encrypted object");
        let mut count = 0;
        for (hash, blob) in &inner.files {
            let item = inner.registry.extensions.iter().find_map(|e| {
                e.versions
                    .iter()
                    .find(|v| &v.sha256 == hash)
                    .map(|v| (e, v))
            });
            let kind = if item.is_some() { "package" } else { "runtime" };
            let bytes = encrypted_v2::decrypt_blob_for_device(
                &read(blob),
                blob,
                SOURCE,
                outer.revision,
                kind,
                &snap.device,
            )
            .unwrap();
            assert_eq!(encrypted_v2::sha256_hex(&bytes), *hash);
            let stage = dest.join(&blob.resource_id);
            if let Some((e, v)) = item {
                let zip = stage.with_extension("zip");
                fs::write(&zip, &bytes).unwrap();
                super::super::market::verify_staged_package(
                    &zip,
                    &stage,
                    &e.id,
                    &v.version,
                    v,
                    env!("CARGO_PKG_VERSION"),
                    None,
                    true,
                )
                .unwrap();
                count += 1;
            } else {
                runtime::verify_archive(&inner.runtime, hash, &bytes, &stage)
            }
        }
        assert_eq!(count, inner.registry.extensions.len());
        assert!(inner.docs.contains_key("registry.json") && inner.docs.contains_key("rules.json"));
        #[cfg(target_os = "macos")]
        {
            let blob = &inner.local_blob;
            let file = dirs::data_dir()
                .unwrap()
                .join("BenchLocal/objects")
                .join(&blob.resource_id);
            let bytes = encrypted_v2::decrypt_blob_for_device(
                &fs::read(file).unwrap(),
                blob,
                SOURCE,
                outer.revision,
                "local",
                &snap.device,
            )
            .unwrap();
            assert!(bytes.starts_with(b"PK"));
        }
        println!(
            "Verified {} packages, {} runtimes, {} documents",
            count,
            inner.files.len() - count,
            inner.docs.len()
        );
    }
    #[test]
    fn verify_remote_release() {
        let Some(path) = std::env::var_os("BENCH_VERIFY_CHANNEL") else {
            return;
        };
        tauri::async_runtime::block_on(async {
            let raw = fetch_anonymous_bytes(URL, WAIT, encrypted_v2::MAX_OUTER_REGISTRY_BYTES)
                .await
                .unwrap();
            assert_eq!(raw, fs::read(path).unwrap());
            let (outer, _) =
                encrypted_v2::verify_outer_registry(&raw, &root_key().unwrap(), 0, Utc::now())
                    .unwrap();
            let blob = outer.catalog_blob;
            let url = object_url(&blob.resource_id, &blob.resource_id).unwrap();
            let ct = fetch_anonymous_bytes(&url, WAIT, blob.size as usize)
                .await
                .unwrap();
            assert_eq!(ct.len() as u64, blob.size);
            assert_eq!(encrypted_v2::sha256_hex(&ct), blob.sha256);
        });
    }
    #[test]
    fn opaque_paths_only() {
        let id = "a".repeat(64);
        assert!(object_url(&id, &id).is_ok());
        for bad in ["../file", "a/b", "name.zip", "?q=x", ""] {
            assert!(object_url(&id, bad).is_err());
            assert!(object_url(bad, &id).is_err());
        }
    }
}
