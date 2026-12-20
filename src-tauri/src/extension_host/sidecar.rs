//! 受控插件本地 Sidecar 服务托管（供重后端插件如智能家居/本地网关使用）。
//!
//! 安全边界：
//! - 只能启动插件产物目录内 `service.json` 声明的入口文件，校验规范路径防穿越；
//! - 仅绑定 `127.0.0.1` 回环端口，自动将插件私有数据目录通过 `BENCH_EXT_DATA_DIR` 注入；
//! - 插件只能管理自身 `ext-<id>` 对应的服务；卸载/禁用/宿主退出时自动回收子进程。

use std::{
    collections::HashMap,
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, OnceLock},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};

use crate::error::{AppError, AppResult};

use super::{
    acl::EXT_WINDOW_PREFIX, assets::EXT_DIR_NAME, manifest::is_valid_extension_id,
    EXT_DATA_DIR_NAME,
};

const SERVICE_MANIFEST_FILE: &str = "service.json";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionServiceSpec {
    /// 运行时：`python3` | `node` | `bin`
    pub runtime: String,
    /// 相对插件目录的入口脚本/可执行文件路径
    pub entry: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub default_port: Option<u16>,
    #[serde(default)]
    pub health_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionServiceStatus {
    pub extension_id: String,
    pub running: bool,
    pub port: Option<u16>,
    pub pid: Option<u32>,
    pub base_url: Option<String>,
    pub health_path: Option<String>,
}

struct RunningService {
    child: Child,
    port: u16,
    health_path: Option<String>,
}

static SERVICES: OnceLock<Mutex<HashMap<String, RunningService>>> = OnceLock::new();

fn registry() -> &'static Mutex<HashMap<String, RunningService>> {
    SERVICES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn resolve_extension_dir<R: Runtime>(app: &AppHandle<R>, extension_id: &str) -> AppResult<PathBuf> {
    if !is_valid_extension_id(extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    let root = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(EXT_DIR_NAME);
    Ok(root.join(extension_id))
}

fn resolve_extension_data_dir<R: Runtime>(
    app: &AppHandle<R>,
    extension_id: &str,
) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(EXT_DATA_DIR_NAME)
        .join(extension_id);
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::io(format!("create extension data dir: {e}")))?;
    Ok(dir)
}

fn validate_entry_path(ext_dir: &Path, entry: &str) -> AppResult<PathBuf> {
    if entry.trim().is_empty() || entry.contains("..") || Path::new(entry).is_absolute() {
        return Err(AppError::forbidden_path("invalid service entry path"));
    }
    let canonical_root = fs::canonicalize(ext_dir)
        .map_err(|e| AppError::not_found(format!("extension dir not found: {e}")))?;
    let target = canonical_root.join(entry);
    let canonical_target = fs::canonicalize(&target)
        .map_err(|e| AppError::not_found(format!("service entry not found: {e}")))?;
    if !canonical_target.starts_with(&canonical_root) {
        return Err(AppError::forbidden_path(
            "service entry escapes extension directory",
        ));
    }
    Ok(canonical_target)
}

fn pick_port(preferred: Option<u16>) -> AppResult<u16> {
    if let Some(port) = preferred {
        if port >= 1024 && TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return Ok(port);
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| AppError::internal(format!("allocate loopback port failed: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::internal(format!("read allocated port failed: {e}")))?
        .port();
    Ok(port)
}

fn caller_extension_id(label: &str) -> AppResult<String> {
    label
        .strip_prefix(EXT_WINDOW_PREFIX)
        .map(str::to_string)
        .ok_or_else(|| {
            AppError::invalid_input("ext_service commands are only available to extension views")
        })
}

fn status_from_map(
    map: &mut HashMap<String, RunningService>,
    extension_id: &str,
) -> ExtensionServiceStatus {
    if let Some(svc) = map.get_mut(extension_id) {
        match svc.child.try_wait() {
            Ok(None) => {
                return ExtensionServiceStatus {
                    extension_id: extension_id.to_string(),
                    running: true,
                    port: Some(svc.port),
                    pid: Some(svc.child.id()),
                    base_url: Some(format!("http://127.0.0.1:{}", svc.port)),
                    health_path: svc.health_path.clone(),
                };
            }
            _ => {
                map.remove(extension_id);
            }
        }
    }
    ExtensionServiceStatus {
        extension_id: extension_id.to_string(),
        running: false,
        port: None,
        pid: None,
        base_url: None,
        health_path: None,
    }
}

/// 启动当前插件声明的本地 Sidecar 服务（幂等：已运行则直接返回现有状态）。
#[tauri::command]
pub fn ext_service_start(
    webview: tauri::Webview,
    port: Option<u16>,
) -> AppResult<ExtensionServiceStatus> {
    let extension_id = caller_extension_id(webview.label())?;
    let mut map = registry()
        .lock()
        .map_err(|_| AppError::internal("service registry lock poisoned"))?;
    let current = status_from_map(&mut map, &extension_id);
    if current.running {
        return Ok(current);
    }

    let app = webview.app_handle();
    let ext_dir = resolve_extension_dir(app, &extension_id)?;
    let spec_path = ext_dir.join(SERVICE_MANIFEST_FILE);
    let spec_text = fs::read_to_string(&spec_path)
        .map_err(|e| AppError::not_found(format!("read {SERVICE_MANIFEST_FILE}: {e}")))?;
    let spec: ExtensionServiceSpec = serde_json::from_str(&spec_text)
        .map_err(|e| AppError::invalid_input(format!("invalid {SERVICE_MANIFEST_FILE}: {e}")))?;
    let entry_path = validate_entry_path(&ext_dir, &spec.entry)?;
    let data_dir = resolve_extension_data_dir(app, &extension_id)?;
    let chosen_port = pick_port(port.or(spec.default_port))?;

    let mut cmd = match spec.runtime.as_str() {
        "python3" => {
            let mut c = Command::new("python3");
            c.arg(&entry_path);
            c
        }
        "node" => {
            let mut c = Command::new("node");
            c.arg(&entry_path);
            c
        }
        "bin" => Command::new(&entry_path),
        other => {
            return Err(AppError::unsupported(format!(
                "unsupported service runtime `{other}`"
            )));
        }
    };
    for arg in &spec.args {
        cmd.arg(arg.replace("{port}", &chosen_port.to_string()));
    }
    cmd.current_dir(&ext_dir)
        .env("BENCH_EXT_ID", &extension_id)
        .env("BENCH_EXT_PORT", chosen_port.to_string())
        .env("BENCH_EXT_HOST", "127.0.0.1")
        .env("BENCH_EXT_DATA_DIR", &data_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let child = cmd
        .spawn()
        .map_err(|e| AppError::internal(format!("spawn extension service failed: {e}")))?;
    let pid = child.id();
    let health_path = spec.health_path.clone();
    map.insert(
        extension_id.clone(),
        RunningService {
            child,
            port: chosen_port,
            health_path: health_path.clone(),
        },
    );
    Ok(ExtensionServiceStatus {
        extension_id,
        running: true,
        port: Some(chosen_port),
        pid: Some(pid),
        base_url: Some(format!("http://127.0.0.1:{chosen_port}")),
        health_path,
    })
}

/// 停止当前插件的本地 Sidecar 服务。
#[tauri::command]
pub fn ext_service_stop(webview: tauri::Webview) -> AppResult<ExtensionServiceStatus> {
    let extension_id = caller_extension_id(webview.label())?;
    stop_service_by_id(&extension_id);
    Ok(ExtensionServiceStatus {
        extension_id,
        running: false,
        port: None,
        pid: None,
        base_url: None,
        health_path: None,
    })
}

/// 查询当前插件的本地 Sidecar 服务状态。
#[tauri::command]
pub fn ext_service_status(webview: tauri::Webview) -> AppResult<ExtensionServiceStatus> {
    let extension_id = caller_extension_id(webview.label())?;
    let mut map = registry()
        .lock()
        .map_err(|_| AppError::internal("service registry lock poisoned"))?;
    Ok(status_from_map(&mut map, &extension_id))
}

/// 按插件 ID 终止托管服务（卸载/禁用/关闭插件时调用）。
pub fn stop_service_by_id(extension_id: &str) {
    if let Ok(mut map) = registry().lock() {
        if let Some(mut svc) = map.remove(extension_id) {
            let _ = svc.child.kill();
            let _ = svc.child.wait();
        }
    }
}

/// 宿主退出时终止全部插件托管服务。
pub fn stop_all_services() {
    if let Ok(mut map) = registry().lock() {
        for (_, mut svc) in map.drain() {
            let _ = svc.child.kill();
            let _ = svc.child.wait();
        }
    }
}
