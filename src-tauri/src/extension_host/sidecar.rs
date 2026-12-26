//! 受控插件本地 Sidecar 服务托管、资源监控与插件间管道总线（Workflow Pipe）。
//!
//! 安全边界：
//! - 只能启动插件产物目录内 `service.json` 声明的入口文件，校验规范路径防穿越；
//! - 仅绑定 `127.0.0.1` 回环端口，自动将插件私有数据目录通过 `BENCH_EXT_DATA_DIR` 注入；
//! - 插件只能管理自身 `ext-<id>` 对应的服务；卸载/禁用/宿主退出时自动回收子进程；
//! - 插件间管道消息按目标插件 ID 隔离存储，消费端强绑定调用方 `ext-<id>`。

use std::{
    collections::HashMap,
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Mutex, OnceLock},
    time::Instant,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sysinfo::{Pid, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::error::{AppError, AppResult};

use super::{
    acl::EXT_WINDOW_PREFIX,
    assets::{is_safe_relative_path, EXT_DIR_NAME},
    manifest::is_valid_extension_id,
    url::extension_window_label,
    EXT_DATA_DIR_NAME,
};

const SERVICE_MANIFEST_FILE: &str = "service.json";
const PIPE_DIR_NAME: &str = "extension-pipe";
const PIPE_EVENT_NAME: &str = "bench://ext-pipe";
const MAX_PIPE_PAYLOAD_BYTES: usize = 256 * 1024;

static PIPE_IO_LOCK: Mutex<()> = Mutex::new(());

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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarResourceSnapshot {
    pub extension_id: String,
    pub pid: u32,
    pub port: u16,
    pub memory_kb: u64,
    pub cpu_percent: f32,
    pub uptime_secs: u64,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionPipeMessage {
    pub from_extension_id: String,
    pub target_extension_id: String,
    pub action: String,
    pub payload: Value,
    pub timestamp_ms: i64,
}

struct RunningService {
    child: Child,
    port: u16,
    health_path: Option<String>,
    started_at: Instant,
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

fn pipe_file_path<R: Runtime>(app: &AppHandle<R>, extension_id: &str) -> AppResult<PathBuf> {
    if !is_valid_extension_id(extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(PIPE_DIR_NAME);
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create pipe dir: {e}")))?;
    Ok(dir.join(format!("{extension_id}.json")))
}

fn validate_entry_path(ext_dir: &Path, entry: &str) -> AppResult<PathBuf> {
    if !is_safe_relative_path(entry) {
        return Err(AppError::forbidden_path("invalid service entry path"));
    }
    let canonical_root = fs::canonicalize(ext_dir)
        .map_err(|e| AppError::not_found(format!("extension dir not found: {e}")))?;
    let target = canonical_root.join(entry);
    let meta = fs::symlink_metadata(&target)
        .map_err(|e| AppError::not_found(format!("service entry not found: {e}")))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(AppError::forbidden_path(
            "service entry must be a regular file inside extension directory",
        ));
    }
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
            AppError::invalid_input(
                "ext_service/pipe commands are only available to extension views",
            )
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
    let state = super::activation::state(&ext_dir)?;
    if state != super::activation::State::Enabled {
        return Err(AppError::forbidden_path(
            "cannot start sidecar for a disabled or revoked extension",
        ));
    }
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
            let mut c = Command::new(super::runtime::tool("python")?);
            let mut deps = if extension_id == "soso" {
                Vec::new()
            } else {
                vec![super::runtime::library("services")?]
            };
            let version = fs::read_to_string(ext_dir.join("manifest.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|doc| doc["version"].as_str().map(str::to_string))
                .unwrap_or_default();
            deps.extend(super::runtime::optional_libraries(&extension_id, &version));
            c.args([
                "-I",
                "-B",
                "-c",
                r#"import sys,runpy
deps=sys.argv.pop(1)
for dep in deps.split('\n'):
    if dep: sys.path.insert(0,dep)
sys.argv=sys.argv[1:]
runpy.run_path(sys.argv[0],run_name="__main__")"#,
            ])
            .arg(
                deps.iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .arg(&entry_path);
            c.env("BENCH_MANAGED_PYTHON", "1");
            if let Ok(ff) = super::runtime::tool("ffmpeg") {
                if let Some(bin) = ff.parent() {
                    if let Ok(path) = std::env::join_paths(std::iter::once(bin.to_owned()).chain(
                        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
                    )) {
                        c.env("PATH", path);
                    }
                }
            }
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
            started_at: Instant::now(),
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

/// 宿主监控面板：列出全部运行中 Sidecar 的 PID、端口、内存与 CPU 占用（仅主窗口可调）。
#[tauri::command]
pub fn ext_services_list_all() -> AppResult<Vec<SidecarResourceSnapshot>> {
    let mut map = registry()
        .lock()
        .map_err(|_| AppError::internal("service registry lock poisoned"))?;

    let mut exited = Vec::new();
    let mut active_pids = Vec::new();
    for (id, svc) in map.iter_mut() {
        match svc.child.try_wait() {
            Ok(None) => active_pids.push(Pid::from_u32(svc.child.id())),
            _ => exited.push(id.clone()),
        }
    }
    for id in exited {
        map.remove(&id);
    }

    let mut sys =
        System::new().map_err(|e| AppError::internal(format!("init sysinfo failed: {e}")))?;
    if !active_pids.is_empty() {
        sys.refresh_processes(ProcessesToUpdate::Some(&active_pids), true);
    }

    let mut list = Vec::new();
    for (id, svc) in map.iter() {
        let pid_u32 = svc.child.id();
        let proc_info = sys.process(Pid::from_u32(pid_u32));
        let memory_kb = proc_info.map(|p| p.memory() / 1024).unwrap_or(0);
        let cpu_percent = proc_info.map(|p| p.cpu_usage()).unwrap_or(0.0);
        list.push(SidecarResourceSnapshot {
            extension_id: id.clone(),
            pid: pid_u32,
            port: svc.port,
            memory_kb,
            cpu_percent,
            uptime_secs: svc.started_at.elapsed().as_secs(),
            base_url: format!("http://127.0.0.1:{}", svc.port),
        });
    }
    list.sort_by(|a, b| a.extension_id.cmp(&b.extension_id));
    Ok(list)
}

/// 宿主监控面板：按插件 ID 停止指定 Sidecar（仅主窗口可调）。
#[tauri::command]
pub fn ext_service_stop_host(extension_id: String) -> AppResult<()> {
    if !is_valid_extension_id(&extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    stop_service_by_id(&extension_id);
    Ok(())
}

/// 插件间数据管道投递（例如视频下载完成后向本地转写插件投递文件路径）。
#[tauri::command]
pub fn ext_pipe_send(
    webview: tauri::Webview,
    target_extension_id: String,
    action: String,
    payload: Value,
) -> AppResult<()> {
    let from_extension_id = caller_extension_id(webview.label())?;
    if !is_valid_extension_id(&target_extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid target extension id `{target_extension_id}`"
        )));
    }
    let trimmed_action = action.trim();
    if trimmed_action.is_empty() || trimmed_action.len() > 64 {
        return Err(AppError::invalid_input("invalid pipe action"));
    }
    let msg = ExtensionPipeMessage {
        from_extension_id,
        target_extension_id: target_extension_id.clone(),
        action: trimmed_action.to_string(),
        payload,
        timestamp_ms: chrono::Utc::now().timestamp_millis(),
    };
    let path = pipe_file_path(webview.app_handle(), &target_extension_id)?;
    let text = serde_json::to_string_pretty(&msg)
        .map_err(|e| AppError::internal(format!("serialize pipe message: {e}")))?;
    if text.len() > MAX_PIPE_PAYLOAD_BYTES {
        return Err(AppError::invalid_input(
            "pipe message exceeds maximum allowed payload size",
        ));
    }
    {
        let _lock = PIPE_IO_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        crate::persistence::atomic_write(&path, text.as_bytes())
            .map_err(|e| AppError::io(format!("write pipe message: {e}")))?;
    }
    // Emit strictly to the target extension webview (never broadcast to unrelated extensions).
    let target_label = extension_window_label(&target_extension_id);
    let _ = webview
        .app_handle()
        .emit_to(EventTarget::webview(target_label), PIPE_EVENT_NAME, &msg);
    Ok(())
}

/// 插件消费投递给自身的管道消息（读后即焚，强绑定调用方插件 ID）。
#[tauri::command]
pub fn ext_pipe_consume(webview: tauri::Webview) -> AppResult<Option<ExtensionPipeMessage>> {
    let extension_id = caller_extension_id(webview.label())?;
    let path = pipe_file_path(webview.app_handle(), &extension_id)?;
    let text = {
        let _lock = PIPE_IO_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !path.is_file() {
            return Ok(None);
        }
        let text = fs::read_to_string(&path)
            .map_err(|e| AppError::io(format!("read pipe message: {e}")))?;
        let _ = fs::remove_file(&path);
        text
    };
    let msg: ExtensionPipeMessage = serde_json::from_str(&text)
        .map_err(|e| AppError::invalid_input(format!("invalid pipe message: {e}")))?;
    Ok(Some(msg))
}

/// 按插件 ID 终止托管服务（卸载/禁用/关闭插件时调用）。
pub fn stop_service_by_id(extension_id: &str) {
    let mut map = registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(mut svc) = map.remove(extension_id) {
        let _ = svc.child.kill();
        let _ = svc.child.wait();
    }
}

/// 宿主退出时终止全部插件托管服务。
pub fn stop_all_services() {
    let mut map = registry()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for (_, mut svc) in map.drain() {
        let _ = svc.child.kill();
        let _ = svc.child.wait();
    }
}
