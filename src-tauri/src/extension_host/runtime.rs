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
#[derive(Deserialize, Serialize, Clone)]
struct Plan {
    id: String,
    tag: String,
    version: String,
    required: Vec<String>,
    optional: Vec<String>,
    zh: String,
    en: String,
}
#[derive(Deserialize)]
struct Catalog {
    tag: String,
    assets: Vec<Asset>,
    #[serde(skip)]
    plugins: BTreeMap<String, Plan>,
}
fn catalog() -> AppResult<Catalog> {
    let raw = include_bytes!("runtime/assets.json");
    let key = VerifyingKey::from_bytes(include_bytes!("runtime/assets.pub"))
        .map_err(|_| AppError::internal("Invalid runtime key"))?;
    key.verify(
        raw,
        &Signature::from_bytes(include_bytes!("runtime/assets.sig")),
    )
    .map_err(|_| AppError::internal("Invalid runtime signature"))?;
    let mut c: Catalog =
        serde_json::from_slice(raw).map_err(|_| AppError::internal("Invalid runtime catalog"))?;
    let target = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
    c.assets.retain(|a| a.target == "any" || a.target == target);
    if let Ok(entries) = fs::read_dir(root()?.with_file_name("runtime-registry")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|x| x != "json") || path.is_symlink() {
                continue;
            }
            if let Ok(plan) = fs::read(&path)
                .map_err(AppError::from)
                .and_then(|v| decode(&v, &c.tag))
            {
                c.plugins.insert(plan.id.clone(), plan);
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
fn decode(bytes: &[u8], tag: &str) -> AppResult<Plan> {
    let invalid = || AppError::invalid_input("Invalid runtime declaration");
    let msg: Signed = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let key =
        VerifyingKey::from_bytes(include_bytes!("runtime/assets.pub")).map_err(|_| invalid())?;
    let sig = Signature::from_slice(&msg.signature).map_err(|_| invalid())?;
    key.verify(msg.payload.as_bytes(), &sig)
        .map_err(|_| invalid())?;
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
    let missing = || AppError::invalid_input("Missing or stale runtime declaration");
    let desc = entry.description.as_ref().ok_or_else(missing)?;
    let notice = desc.requirements.as_ref().ok_or_else(missing)?;
    let data = serde_json::to_vec(&desc.runtime).map_err(|_| missing())?;
    let c = catalog()?;
    let plan = decode(&data, &c.tag)?;
    if plan.id != entry.id
        || plan.version != notice.version
        || plan.zh != notice.zh
        || plan.en != notice.en
    {
        return Err(missing());
    }
    let base = root()?.with_file_name("runtime-registry");
    fs::create_dir_all(&base)?;
    let saved = base.join("versions");
    fs::create_dir_all(&saved)?;
    let record = saved.join(format!("{}-{}.json", plan.id, plan.version));
    if !record.exists() {
        fs::write(record, &data)?;
    }
    let path = base.join(format!("{}.json", plan.id));
    if fs::read(&path).ok().as_deref() != Some(&data) {
        let tmp = base.join(uuid::Uuid::new_v4().to_string());
        fs::write(&tmp, data)?;
        fs::rename(tmp, path)?;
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
    let record = root().ok().map(|r| {
        r.with_file_name("runtime-registry")
            .join("versions")
            .join(format!("{extension_id}-{version}.json"))
    });
    let saved = record
        .and_then(|p| fs::read(p).ok())
        .and_then(|v| decode(&v, &c.tag).ok());
    saved
        .or_else(|| c.plugins.get(extension_id).cloned())
        .filter(|p| p.id == extension_id && p.version == version)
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
        let record = root()?
            .with_file_name("runtime-registry")
            .join("versions")
            .join(format!("{plugin}-{version}.json"));
        let saved = fs::read(record).ok().and_then(|v| decode(&v, &c.tag).ok());
        let plan = saved
            .as_ref()
            .or_else(|| c.plugins.get(&plugin))
            .filter(|p| p.id == plugin && p.version == version);
        if plan.is_some_and(|p| p.required.iter().any(|r| r == id))
            || (plan.is_none() && doc["distribution"] == "market")
        {
            used.push(plugin)
        }
    }
    Ok(used)
}
fn cache(a: &Asset) -> AppResult<PathBuf> {
    Ok(root()?.with_file_name("runtime-cache").join(&a.file))
}
fn cached(a: &Asset) -> bool {
    cache(a)
        .and_then(|p| market::sha256_and_size(&p))
        .is_ok_and(|(s, n)| s == a.sha && n == a.bytes)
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

fn activate(c: &Catalog, a: &Asset) -> AppResult<()> {
    let final_dir = directory(a)?;
    let parent = final_dir
        .parent()
        .ok_or_else(|| AppError::internal("Runtime parent"))?;
    fs::create_dir_all(parent)?;
    if parent.is_symlink() || root()?.is_symlink() {
        return Err(AppError::invalid_input("Unsafe runtime root"));
    }
    let stage = parent.join(format!(".stage-{}", uuid::Uuid::new_v4()));
    extraction::extract_extension_zip(
        &cache(a)?,
        &stage,
        &extraction::ExtractLimits {
            max_entries: 16000,
            max_entry_bytes: 192 * 1024 * 1024,
            max_total_bytes: 512 * 1024 * 1024,
        },
    )?;
    if !valid(a, &stage) {
        return Err(AppError::invalid_input("Runtime tree mismatch"));
    }
    #[cfg(unix)]
    if matches!(a.id.as_str(), "python" | "ffmpeg" | "whisper") {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(stage.join(&a.entry), fs::Permissions::from_mode(0o755))?;
    }
    let old = parent.join(format!(".previous-{}", uuid::Uuid::new_v4()));
    if final_dir.exists() {
        fs::rename(&final_dir, &old)?;
    }
    let result = fs::rename(&stage, &final_dir)
        .map_err(AppError::from)
        .and_then(|()| probe(c, std::slice::from_ref(&a.id)));
    if result.is_err() {
        if final_dir.exists() {
            fs::rename(&final_dir, &stage)?
        }
        if old.exists() {
            fs::rename(old, &final_dir)?
        }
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

async fn download(app: &AppHandle, view: &tauri::Webview, tag: &str, a: &Asset) -> AppResult<()> {
    let (_, token) = super::private_vault::resolve_active_market_credentials(app).await?;
    let file = cache(a)?;
    fs::create_dir_all(root()?.with_file_name("runtime-cache"))?;
    let url=format!("https://github.com/kindred-plugin-market/kindred-runtime-market/releases/download/{tag}/{}",a.file);
    let mut response = market::download_market_asset_response(
        &url,
        Duration::from_secs(900),
        token.as_deref().map(String::as_str),
    )
    .await?;
    if !response.status().is_success() {
        return Err(AppError::new(
            "RUNTIME_DOWNLOAD",
            format!(
                "{}: HTTP {}. Check runtime repository access.",
                a.id,
                response.status()
            ),
        ));
    }
    let mut buf = Vec::new();
    let mut last = std::time::Instant::now();
    progress(view, a, "download", 0);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| AppError::io("Runtime download interrupted"))?
    {
        if buf.len() + chunk.len() > a.bytes as usize {
            return Err(AppError::invalid_input("Runtime size limit"));
        }
        buf.extend_from_slice(&chunk);
        if last.elapsed() >= Duration::from_millis(100) || buf.len() == a.bytes as usize {
            progress(view, a, "download", buf.len() as u64);
            last = std::time::Instant::now();
        }
    }
    progress(view, a, "verify", buf.len() as u64);
    if buf.len() != a.bytes as usize
        || Sha256::digest(&buf)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            != a.sha
    {
        return Err(AppError::invalid_input("Runtime SHA-256 mismatch"));
    }
    let part = file.with_extension(uuid::Uuid::new_v4().to_string());
    fs::write(&part, buf)?;
    if file.exists() {
        fs::rename(
            &file,
            file.with_extension(format!("bad-{}", uuid::Uuid::new_v4())),
        )?
    }
    fs::rename(part, file)?;
    Ok(())
}
async fn install_asset(
    app: &AppHandle,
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
    let check = a.clone();
    let local = tokio::task::spawn_blocking(move || cached(&check))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?;
    if !local {
        download(app, view, &c.tag, a).await?
    }
    if !super::private_vault::is_unlocked() {
        return Err(AppError::forbidden_path("Bench locked"));
    }
    progress(view, a, "activate", a.bytes);
    let copy = a.clone();
    tokio::task::spawn_blocking(move || activate(&catalog()?, &copy))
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
