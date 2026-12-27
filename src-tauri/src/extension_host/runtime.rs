//! Shared, immutable runtime generations. Only the host can provision signed assets.
use super::{extraction, market};
use crate::error::{AppError, AppResult};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};
use tauri::{AppHandle, Emitter, EventTarget, Manager};

pub(super) static ROOT: OnceLock<PathBuf> = OnceLock::new();
#[derive(Deserialize, Serialize, Clone)]
struct Asset {
    id: String,
    version: String,
    target: String,
    file: String,
    bytes: u64,
    sha: String,
    tree: String,
    entry: String,
    source: String,
    license: String,
}
#[derive(Deserialize, Serialize, Clone, PartialEq, Eq)]
pub(super) struct Plan {
    id: String,
    tag: String,
    version: String,
    required: Vec<String>,
    optional: Vec<String>,
    zh: String,
    en: String,
}
#[derive(Deserialize, Clone)]
pub(super) struct Catalog {
    tag: String,
    assets: Vec<Asset>,
    #[serde(skip)]
    plugins: BTreeMap<String, Plan>,
}
impl Catalog {
    pub(super) fn validate_channel(
        &self,
        files: &BTreeMap<String, super::encrypted_v2::EncryptedBlobRef>,
    ) -> AppResult<()> {
        let mut keys = std::collections::HashSet::new();
        let invalid = || AppError::invalid_input("Invalid encrypted runtime descriptor");
        if self.tag != "center-v1" || self.assets.is_empty() {
            return Err(invalid());
        }
        for a in &self.assets {
            let blob = files.get(&a.sha).ok_or_else(invalid)?;
            if !super::manifest::is_valid_sha256_hex(&a.sha)
                || !super::manifest::is_valid_sha256_hex(&a.tree)
                || !super::manifest::is_valid_sha256_hex(&a.file)
                || a.file != blob.resource_id
                || a.bytes == 0
                || a.bytes > 256 * 1024 * 1024
                || a.bytes + 16 != blob.size
                || !super::manifest::is_valid_extension_id(&a.id)
                || !keys.insert((&a.id, &a.target))
                || a.version.is_empty()
                || !a.version.bytes().all(|c| c.is_ascii_digit() || c == b'.')
                || a.entry.is_empty()
                || a.entry.contains(['\\', ':'])
                || a.entry.split('/').any(|p| matches!(p, "" | "." | ".."))
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}
fn assets() -> AppResult<Catalog> {
    let mut c = super::center::current()?.runtime();
    let target = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    c.assets.retain(|a| a.target == "any" || a.target == target);
    Ok(c)
}

fn catalog() -> AppResult<Catalog> {
    catalog_at(&root()?.with_file_name("runtime-registry"), assets()?)
}

fn catalog_at(base: &Path, mut c: Catalog) -> AppResult<Catalog> {
    if base.is_symlink() {
        return Ok(c);
    }
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|x| x != "json") || path.is_symlink() {
                continue;
            }
            if let Ok(plan) = fs::read(&path)
                .map_err(AppError::from)
                .and_then(|v| historical_plan(&v, &c.tag))
            {
                if path.file_stem().and_then(|s| s.to_str()) == Some(plan.id.as_str()) {
                    c.plugins.insert(plan.id.clone(), plan);
                }
            }
        }
    }
    Ok(c)
}
#[derive(Deserialize)]
struct Signed {
    payload: String,
    signature: Vec<u8>,
}
// Legacy signatures authorize only local historical plans. Never fetch their old URLs.
fn historical_plan(bytes: &[u8], tag: &str) -> AppResult<Plan> {
    decode(bytes, tag).or_else(|err| {
        if tag == "center-v1" {
            decode(bytes, "runtime-v1.0.0")
        } else {
            Err(err)
        }
    })
}
fn decode(bytes: &[u8], tag: &str) -> AppResult<Plan> {
    let invalid = || AppError::invalid_input("Invalid runtime declaration");
    let msg: Signed = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let signature = Signature::from_slice(&msg.signature).map_err(|_| invalid())?;
    if tag == "center-v1" {
        let key = VerifyingKey::from_bytes(&super::center::root_key()?).map_err(|_| invalid())?;
        key.verify_strict(
            &[
                b"bench-center-runtime-v1\n".as_slice(),
                msg.payload.as_bytes(),
            ]
            .concat(),
            &signature,
        )
        .map_err(|_| invalid())?;
    } else {
        let key = VerifyingKey::from_bytes(include_bytes!("runtime/assets.pub"))
            .map_err(|_| invalid())?;
        key.verify(msg.payload.as_bytes(), &signature)
            .map_err(|_| invalid())?;
    }
    let plan: Plan = serde_json::from_str(&msg.payload).map_err(|_| invalid())?;
    if !super::manifest::is_valid_semver(&plan.version)
        || plan.tag != tag
        || !super::manifest::is_valid_extension_id(&plan.id)
    {
        return Err(invalid());
    }
    Ok(plan)
}
pub(super) fn remember(entry: &super::registry::RegistryEntry) -> AppResult<()> {
    remember_at(
        &root()?.with_file_name("runtime-registry"),
        entry,
        &assets()?.tag,
    )
}

pub(super) fn validate_declaration(
    entry: &super::registry::RegistryEntry,
    tag: &str,
) -> AppResult<Plan> {
    let missing = || AppError::invalid_input("Missing or stale runtime declaration");
    let desc = entry.description.as_ref().ok_or_else(missing)?;
    let notice = desc.requirements.as_ref().ok_or_else(missing)?;
    let data = serde_json::to_vec(&desc.runtime).map_err(|_| missing())?;
    let plan = decode(&data, tag)?;
    if plan.id != entry.id
        || !entry
            .versions
            .iter()
            .any(|v| v.version == plan.version && !v.yanked)
        || plan.version != notice.version
        || plan.zh != notice.zh
        || plan.en != notice.en
    {
        return Err(missing());
    }
    Ok(plan)
}

fn remember_at(base: &Path, entry: &super::registry::RegistryEntry, tag: &str) -> AppResult<()> {
    let missing = || AppError::invalid_input("Missing or stale runtime declaration");
    let plan = validate_declaration(entry, tag)?;
    let data = serde_json::to_vec(&entry.description.as_ref().and_then(|d| d.runtime.as_ref()))
        .map_err(|_| AppError::invalid_input("Invalid runtime declaration"))?;
    // All production callers hold SETTINGS_WRITE. Commit the historical record
    // before changing the active pointer, so a failed write can be retried.
    let saved = base.join("versions");
    if base.is_symlink() || saved.is_symlink() {
        return Err(missing());
    }
    fs::create_dir_all(&saved)?;
    let record = saved.join(format!("{}-{}.json", plan.id, plan.version));
    let path = base.join(format!("{}.json", plan.id));
    let mut pending = Vec::new();
    for file in [&record, &path] {
        if file.is_symlink() {
            return Err(missing());
        }
        match fs::read(file) {
            Ok(raw) if raw == data => continue,
            Ok(raw) => {
                if let Ok(old) = decode(&raw, &plan.tag) {
                    if old.id != plan.id
                        || (file == &record && old.version != plan.version)
                        || (old.version == plan.version && old != plan)
                    {
                        return Err(missing());
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        pending.push(file);
    }
    for file in pending {
        crate::persistence::atomic_write(file, &data)?;
    }
    Ok(())
}

fn root() -> AppResult<&'static PathBuf> {
    ROOT.get()
        .ok_or_else(|| AppError::internal("Runtime storage unavailable"))
}
fn directory(a: &Asset) -> AppResult<PathBuf> {
    Ok(root()?
        .join(&a.id)
        .join(format!("{}-{}", a.version, &a.sha[..12])))
}
fn asset<'a>(c: &'a Catalog, id: &str) -> AppResult<&'a Asset> {
    c.assets
        .iter()
        .find(|a| a.id == id)
        .ok_or_else(|| AppError::unsupported(format!("Unsupported runtime: {id}")))
}
fn tree(dir: &Path) -> AppResult<(String, u64)> {
    let mut files = BTreeMap::new();
    let mut bytes = 0;
    for e in walkdir::WalkDir::new(dir).follow_links(false) {
        let e = e.map_err(|e| AppError::io(e.to_string()))?;
        if e.file_type().is_dir() {
            continue;
        }
        if !e.file_type().is_file() {
            return Err(AppError::invalid_input("Invalid runtime file"));
        }
        let name = e
            .path()
            .strip_prefix(dir)
            .map_err(|_| AppError::invalid_input("Invalid runtime path"))?
            .to_string_lossy()
            .replace('\\', "/");
        let (sha, len) = market::sha256_and_size(e.path())?;
        bytes += len;
        files.insert(name, sha);
    }
    let mut digest = Sha256::new();
    for (name, sha) in files {
        digest.update(format!("{name}\0{sha}\n"))
    }
    Ok((
        digest
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        bytes,
    ))
}
fn valid(a: &Asset, dir: &Path) -> bool {
    dir.join(&a.entry).is_file() && tree(dir).is_ok_and(|(s, _)| s == a.tree)
}
pub(crate) fn tool(id: &str) -> AppResult<PathBuf> {
    let c = catalog()?;
    let a = asset(&c, id)?;
    let dir = directory(a)?;
    if !valid(a, &dir) {
        return Err(AppError::new(
            "RUNTIME_REQUIRED",
            format!("Install or repair {id} in Bench"),
        ));
    }
    Ok(dir.join(&a.entry))
}
pub(crate) fn library(id: &str) -> AppResult<PathBuf> {
    let c = catalog()?;
    let a = asset(&c, id)?;
    let dir = directory(a)?;
    if !valid(a, &dir) {
        return Err(AppError::new(
            "RUNTIME_REQUIRED",
            format!("Install or repair {id} in Bench"),
        ));
    }
    Ok(dir)
}
fn plan_for(c: &Catalog, extension_id: &str, version: &str) -> Option<Plan> {
    plan_for_at(
        &root().ok()?.with_file_name("runtime-registry"),
        c,
        extension_id,
        version,
    )
}
fn plan_for_at(base: &Path, c: &Catalog, extension_id: &str, version: &str) -> Option<Plan> {
    if !super::manifest::is_valid_extension_id(extension_id)
        || !super::manifest::is_valid_semver(version)
    {
        return None;
    }
    let record = base
        .join("versions")
        .join(format!("{extension_id}-{version}.json"));
    if base.is_symlink() || base.join("versions").is_symlink() || record.is_symlink() {
        return None;
    }
    let saved = fs::read(record)
        .ok()
        .and_then(|v| historical_plan(&v, &c.tag).ok());
    saved
        .or_else(|| c.plugins.get(extension_id).cloned())
        .filter(|p| p.id == extension_id && p.version == version)
}

#[cfg(test)]
fn legacy_fixture() -> Catalog {
    Catalog {
        tag: "runtime-v1.0.0".into(),
        assets: Vec::new(),
        plugins: BTreeMap::new(),
    }
}
#[cfg(test)]
pub(super) fn verify_history(
    base: &Path,
    old: &super::registry::RegistryEntry,
    new: &super::registry::RegistryEntry,
) {
    fs::create_dir(base).expect("choose an unused directory for runtime records");
    let id = &old.id;
    assert_eq!(id, &new.id);
    let first = &old.versions[0].version;
    let last = &new.versions[0].version;
    assert_ne!(first, last);
    remember_at(base, old, "runtime-v1.0.0").unwrap();
    let before = catalog_at(base, legacy_fixture()).unwrap();
    assert_eq!(before.plugins[id].version, *first);
    let baseline = plan_for_at(base, &before, id, first).unwrap();
    // A failure to record the next version must not replace the active plan.
    let blocked = base.join("versions").join(format!("{id}-{last}.json"));
    fs::create_dir(&blocked).unwrap();
    assert!(remember_at(base, new, "runtime-v1.0.0").is_err());
    assert_eq!(
        catalog_at(base, legacy_fixture()).unwrap().plugins[id].version,
        *first
    );
    fs::rename(&blocked, base.join("blocked-write")).unwrap();
    let active = base.join(format!("{id}.json"));
    fs::rename(&active, base.join("original")).unwrap();
    fs::create_dir(&active).unwrap();
    assert!(remember_at(base, new, "runtime-v1.0.0").is_err());
    assert!(!blocked.exists());
    fs::rename(&active, base.join("blocked-active")).unwrap();
    fs::rename(base.join("original"), &active).unwrap();
    let mut yanked = new.clone();
    yanked.versions[0].yanked = true;
    assert!(remember_at(base, &yanked, "runtime-v1.0.0").is_err());
    assert!(!blocked.exists());
    for _ in 0..2 {
        remember_at(base, new, "runtime-v1.0.0").unwrap();
    }
    let after = catalog_at(base, legacy_fixture()).unwrap();
    assert_eq!(after.plugins[id].version, *last);
    assert!(plan_for_at(base, &after, id, first).as_ref() == Some(&baseline));
    assert!(plan_for_at(base, &after, id, last).as_ref() == after.plugins.get(id));
    fs::write(&blocked, b"truncated").unwrap();
    remember_at(base, new, "runtime-v1.0.0").unwrap();
    assert_eq!(fs::read(&blocked).unwrap(), fs::read(&active).unwrap());
    let mut changed = new.clone();
    changed
        .description
        .as_mut()
        .unwrap()
        .requirements
        .as_mut()
        .unwrap()
        .en
        .push('!');
    assert!(remember_at(base, &changed, "runtime-v1.0.0").is_err());
    assert_eq!(
        catalog_at(base, legacy_fixture()).unwrap().plugins[id].version,
        *last
    );
    assert_eq!(fs::read_dir(base.join("versions")).unwrap().count(), 2);
    println!(
        "Runtime plans verified: {first} and {last}; failed write, retry and history reload passed"
    );
}
/// Installed optional Python libraries the plugin's signed plan declares. Missing
/// optional assets are skipped so the plugin still starts without them.
pub(crate) fn optional_libraries(extension_id: &str, version: &str) -> Vec<PathBuf> {
    let Ok(c) = catalog() else {
        return Vec::new();
    };
    let Some(plan) = plan_for(&c, extension_id, version) else {
        return Vec::new();
    };
    ["pycryptodome", "unicorn"]
        .into_iter()
        .filter(|id| {
            plan.required
                .iter()
                .chain(plan.optional.iter())
                .any(|d| d == id)
        })
        .filter_map(|id| {
            let a = asset(&c, id).ok()?;
            let dir = directory(a).ok()?;
            valid(a, &dir).then_some(dir)
        })
        .collect()
}
fn probe(c: &Catalog, ids: &[String]) -> AppResult<()> {
    for id in ids {
        let a = asset(c, id)?;
        let dir = directory(a)?;
        if !valid(a, &dir) {
            return Err(AppError::new(
                "RUNTIME_REQUIRED",
                format!("Missing or damaged: {id}"),
            ));
        }
        let mut cmd = std::process::Command::new(dir.join(&a.entry));
        match id.as_str() {
            "python" => {
                cmd.args(["-I", "-B", "-c", "import ssl,sqlite3,ctypes"]);
            }
            "services" | "yt-dlp" => {
                let py = asset(c, "python")?;
                cmd = std::process::Command::new(directory(py)?.join(&py.entry));
                cmd.args(["-I","-B","-c",if id=="services"{"import sys;sys.path.insert(0,sys.argv[1]);import fastapi,uvicorn,pydantic,httpx,requests,websockets,cryptography"}else{"import sys;sys.path.insert(0,sys.argv[1]);import yt_dlp"}]).arg(dir);
            }
            "pycryptodome" | "unicorn" => {
                let py = asset(c, "python")?;
                cmd = std::process::Command::new(directory(py)?.join(&py.entry));
                cmd.args([
                    "-I",
                    "-B",
                    "-c",
                    if id == "pycryptodome" {
                        "import sys;sys.path.insert(0,sys.argv[1]);from Crypto.Cipher import AES"
                    } else {
                        "import sys;sys.path.insert(0,sys.argv[1]);import unicorn.arm64_const"
                    },
                ])
                .arg(dir);
            }
            "ffmpeg" => {
                cmd.arg("-version");
            }
            "whisper" => {
                cmd.arg("--help");
            }
            "whisper-tiny" => continue,
            _ => return Err(AppError::invalid_input("Unknown probe")),
        }
        cmd.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .stdin(std::process::Stdio::null());
        let mut child = cmd.spawn()?;
        let start = std::time::Instant::now();
        loop {
            if let Some(s) = child.try_wait()? {
                if s.success() {
                    break;
                }
                return Err(AppError::internal(format!("Runtime failed: {id}")));
            }
            if start.elapsed() > Duration::from_secs(20) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(AppError::internal(format!("Runtime timeout: {id}")));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}
pub(super) async fn require(id: &str, version: &str) -> AppResult<()> {
    super::center::ensure().await?;
    let c = catalog()?;
    let p = c
        .plugins
        .get(id)
        .filter(|p| p.version == version)
        .ok_or_else(|| {
            AppError::new("RUNTIME_PLAN", "Unknown runtime declaration. Update Bench.")
        })?;
    let ids = p.required.clone();
    tokio::task::spawn_blocking(move || probe(&c, &ids))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
}
fn users(c: &Catalog, id: &str) -> AppResult<Vec<String>> {
    let extensions = root()?.with_file_name("extensions");
    let mut used = Vec::new();
    if !extensions.exists() {
        return Ok(used);
    }
    for item in fs::read_dir(&extensions)? {
        let entry = item?;
        let plugin = entry.file_name().to_string_lossy().to_string();
        if !super::manifest::is_valid_extension_id(&plugin) || !entry.path().is_dir() {
            continue;
        }
        let manifest = entry.path().join("manifest.json");
        if !manifest.is_file() {
            continue;
        }
        let doc: serde_json::Value = serde_json::from_slice(&fs::read(manifest)?)
            .map_err(|_| AppError::invalid_input("Unreadable installed plugin"))?;
        let version = doc["version"].as_str().unwrap_or_default();
        if !super::manifest::is_valid_semver(version) {
            return Err(AppError::invalid_input("Invalid installed version"));
        }
        let plan = plan_for(c, &plugin, version);
        if plan
            .as_ref()
            .is_some_and(|p| p.required.iter().any(|r| r == id))
            || (plan.is_none() && doc["distribution"] == "market")
        {
            used.push(plugin)
        }
    }
    Ok(used)
}
fn cached(a: &Asset) -> bool {
    super::center::cached(&a.sha)
}
fn status(c: &Catalog) -> AppResult<serde_json::Value> {
    let mut rows = Vec::new();
    for a in &c.assets {
        let dir = directory(a)?;
        let (digest, size) = tree(&dir).unwrap_or_default();
        let previous = fs::read_dir(root()?.join(&a.id))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|x| {
                x.path() != dir
                    && x.path().is_dir()
                    && !x.file_name().to_string_lossy().starts_with('.')
            })
            .count();
        rows.push(serde_json::json!({"asset":a,"previous":previous,"ready":digest==a.tree&&dir.join(&a.entry).is_file(),"installed":dir.exists(),"size":size,"users":users(c,&a.id)?,"cached":cached(a)}));
    }
    let history = fs::read_to_string(
        root()?
            .with_file_name("runtime-registry")
            .join("history.jsonl"),
    )
    .unwrap_or_default()
    .lines()
    .rev()
    .take(30)
    .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
    .collect::<Vec<_>>();
    let cache_bytes = tree(&root()?.with_file_name("runtime-cache"))
        .unwrap_or_default()
        .1;
    Ok(
        serde_json::json!({"rows":rows,"history":history,"cacheBytes":cache_bytes,"plugins":c.plugins,"root":root()?}),
    )
}

#[cfg(test)]
pub(super) fn verify_archive(c: &Catalog, sha: &str, raw: &[u8], path: &Path) {
    let a = c
        .assets
        .iter()
        .find(|a| a.sha == sha)
        .expect("unregistered runtime");
    extraction::extract_reader(
        std::io::Cursor::new(raw),
        path,
        &extraction::ExtractLimits {
            max_entries: 16000,
            max_entry_bytes: 192 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
        },
        super::capacity::available,
    )
    .unwrap();
    assert!(valid(a, path), "invalid runtime tree");
}
fn activate(c: &Catalog, a: &Asset, raw: &[u8]) -> AppResult<()> {
    let final_dir = directory(a)?;
    let parent = final_dir
        .parent()
        .ok_or_else(|| AppError::internal("Runtime parent"))?;
    fs::create_dir_all(parent)?;
    if parent.is_symlink() || root()?.is_symlink() {
        return Err(AppError::invalid_input("Unsafe runtime root"));
    }
    let stage = parent.join(format!(".stage-{}", uuid::Uuid::new_v4()));
    let extract_res = extraction::extract_reader(
        std::io::Cursor::new(raw),
        &stage,
        &extraction::ExtractLimits {
            max_entries: 16000,
            max_entry_bytes: 192 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
        },
        super::capacity::available,
    );
    if let Err(err) = extract_res {
        let _ = fs::remove_dir_all(&stage);
        return Err(err);
    }
    if !valid(a, &stage) {
        let _ = fs::remove_dir_all(&stage);
        return Err(AppError::invalid_input("Runtime tree mismatch"));
    }
    #[cfg(unix)]
    if matches!(a.id.as_str(), "python" | "ffmpeg" | "whisper") {
        use std::os::unix::fs::PermissionsExt;
        if let Err(err) =
            fs::set_permissions(stage.join(&a.entry), fs::Permissions::from_mode(0o755))
        {
            let _ = fs::remove_dir_all(&stage);
            return Err(err.into());
        }
    }
    let old = parent.join(format!(".previous-{}", uuid::Uuid::new_v4()));
    if final_dir.exists() {
        if let Err(err) = fs::rename(&final_dir, &old) {
            let _ = fs::remove_dir_all(&stage);
            return Err(err.into());
        }
    }
    let result = fs::rename(&stage, &final_dir)
        .map_err(AppError::from)
        .and_then(|()| probe(c, std::slice::from_ref(&a.id)));
    if result.is_err() {
        if final_dir.exists() {
            let _ = fs::rename(&final_dir, &stage);
        }
        if old.exists() {
            let _ = fs::rename(&old, &final_dir);
        }
        let _ = fs::remove_dir_all(&stage);
    } else if old.exists() {
        let _ = fs::remove_dir_all(&old);
    }
    result
}
fn progress(view: &tauri::Webview, a: &Asset, stage: &str, received: u64) {
    let _ = view.emit_to(
        EventTarget::webview(view.label()),
        "bench-runtime-progress",
        serde_json::json!({"id":a.id,"stage":stage,"received":received,"total":a.bytes}),
    );
}

async fn install_asset(
    _app: &AppHandle,
    view: &tauri::Webview,
    c: &Catalog,
    id: &str,
) -> AppResult<()> {
    let a = asset(c, id)?;
    let dir = directory(a)?;
    if matches!(id, "python" | "services")
        && dir.exists()
        && !super::sidecar::ext_services_list_all()?.is_empty()
    {
        return Err(AppError::new(
            "RUNTIME_BUSY",
            "Stop running plugin services before changing Python",
        ));
    }
    if matches!(id, "services" | "yt-dlp" | "pycryptodome" | "unicorn") {
        tool("python")?;
    }
    progress(view, a, "check", 0);
    fs::create_dir_all(root()?)?;
    super::capacity::require(super::capacity::available(root()?)?, a.bytes)?;
    progress(view, a, "download", 0);
    let raw = super::center::bytes(&a.sha, "runtime", None).await?;
    if raw.len() as u64 != a.bytes {
        return Err(AppError::invalid_input("Runtime size mismatch"));
    }
    progress(view, a, "verify", a.bytes);
    if !super::private_vault::is_unlocked() {
        return Err(AppError::forbidden_path("Bench locked"));
    }
    progress(view, a, "activate", a.bytes);
    let copy = a.clone();
    tokio::task::spawn_blocking(move || activate(&catalog()?, &copy, &raw))
        .await
        .map_err(|e| AppError::internal(e.to_string()))??;
    Ok(())
}

fn append_history(id: &str, version: &str, action: &str) -> AppResult<()> {
    use std::io::Write as _;
    let log = root()?.with_file_name("runtime-registry");
    fs::create_dir_all(&log)?;
    let mut out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log.join("history.jsonl"))?;
    writeln!(
        out,
        "{}",
        serde_json::json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),"id":id,"version":version,"action":action})
    )?;
    Ok(())
}

/// 插件窗口按自己的签名运行计划补齐缺失的必需组件或安装指定可选组件；不能安装计划外资产。
#[tauri::command]
pub async fn ext_runtime_install(
    app: AppHandle,
    webview: tauri::Webview,
    id: String,
) -> AppResult<serde_json::Value> {
    let label = webview.label().to_string();
    let extension_id = label
        .strip_prefix(super::acl::EXT_WINDOW_PREFIX)
        .ok_or_else(|| {
            AppError::forbidden_path("Only plugin windows may install plugins' runtimes")
        })?
        .to_string();
    if !super::private_vault::is_unlocked() {
        return Err(AppError::forbidden_path("Unlock Bench first"));
    }
    let _guard = super::mutation_guard()?;
    super::center::ensure().await?;
    let c = catalog()?;
    let ext_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(super::assets::EXT_DIR_NAME)
        .join(&extension_id);
    let manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(ext_dir.join("manifest.json"))
            .map_err(|e| AppError::not_found(format!("{e}")))?,
    )
    .map_err(|e| AppError::invalid_input(format!("invalid manifest: {e}")))?;
    let version = manifest["version"].as_str().unwrap_or_default().to_string();
    let plan = plan_for(&c, &extension_id, &version)
        .ok_or_else(|| AppError::forbidden_path("Plugin runtime plan is unavailable"))?;
    // A stopped plugin may restore missing core dependencies in its signed plan.
    // Existing healthy installations must never be replaced by a plugin request.
    if id == "required" {
        for dep in &plan.required {
            let a = asset(&c, dep)?;
            let check = a.clone();
            let ready = tokio::task::spawn_blocking(move || {
                directory(&check).is_ok_and(|d| valid(&check, &d))
            })
            .await
            .map_err(|e| AppError::internal(e.to_string()))?;
            if !ready {
                install_asset(&app, &webview, &c, dep).await?;
                append_history(dep, &a.version, "install")?;
            }
        }
        return Ok(serde_json::json!({"ok":true,"id":id,"version":version}));
    }
    if !plan.optional.iter().any(|dep| dep == &id) {
        return Err(AppError::forbidden_path(
            "Runtime is not an optional dependency of this plugin",
        ));
    }
    let a = asset(&c, &id)?;
    install_asset(&app, &webview, &c, &id).await?;
    append_history(&id, &a.version, "install")?;
    Ok(serde_json::json!({"ok": true, "id": id, "version": a.version}))
}

#[tauri::command]
pub async fn ext_runtime(
    app: AppHandle,
    webview: tauri::Webview,
    action: String,
    ids: Vec<String>,
) -> AppResult<serde_json::Value> {
    if webview.label() != "main" || !super::private_vault::is_unlocked() {
        return Err(AppError::forbidden_path("Unlock Bench first"));
    }
    let _guard = super::mutation_guard()?;
    super::center::ensure().await?;
    let c = catalog()?;
    if ids.len() > c.assets.len() {
        return Err(AppError::invalid_input("Too many assets"));
    }
    for id in ids {
        let a = asset(&c, &id)?;
        let dir = directory(a)?;
        match action.as_str() {
            "install" | "repair" => {
                install_asset(&app, &webview, &c, &id).await?;
            }
            "remove" => {
                if !users(&c, &id)?.is_empty()
                    || (id == "python"
                        && c.assets.iter().any(|x| {
                            matches!(
                                x.id.as_str(),
                                "services" | "yt-dlp" | "pycryptodome" | "unicorn"
                            ) && directory(x).is_ok_and(|d| d.exists())
                        }))
                {
                    return Err(AppError::invalid_input("Runtime still required"));
                }
                let trash = root()?.with_file_name("runtime-retired");
                fs::create_dir_all(&trash)?;
                fs::rename(
                    dir,
                    trash.join(format!("{}-{}", a.id, uuid::Uuid::new_v4())),
                )?;
            }
            _ => return Err(AppError::invalid_input("Unknown runtime command")),
        }
        append_history(&id, &a.version, &action)?;
    }
    tokio::task::spawn_blocking(move || status(&c))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
}

#[test]
fn runtime_rejects_damaged_declarations_and_invalid_lookup_keys() {
    let catalog = legacy_fixture();
    for malformed in [
        b"truncated".as_slice(),
        br#"{"payload":"{}","signature":[]}"#,
    ] {
        assert!(decode(malformed, &catalog.tag).is_err());
    }
    let base = Path::new(".");
    assert!(plan_for_at(base, &catalog, "../plugin", "1.0.0").is_none());
    assert!(plan_for_at(base, &catalog, "plugin", "../version").is_none());
}
