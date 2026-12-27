//! Extension host commands —— P2 命令面 + P3.1 完整性校验链（D-024）。
//!
//! P1 的 `ext_poc_open` / `ext_poc_report` 保留语义；通用命令：
//! - `ext_list_installed`：扫描 `$APPDATA/extensions/*/manifest.json`，返回摘要；
//! - `ext_open`：按插件 id 打开独立 WebView（**全量校验链**：manifest v2 →
//!   engines 兼容 → market 签名（canonical 文本 + trusted comment）→ 逐文件
//!   完整性 → 抬升版本水位）；
//! - `ext_set_enabled`：以 `.disabled` 标记文件实现启用/禁用（禁用时关闭已开窗口）；
//! - `ext_uninstall`：关窗 + 删产物目录（**默认保留插件数据目录**）+ 清版本水位；
//! - `ext_data_dir`：向插件窗口提供其私有数据目录（`$APPDATA/extension-data/<id>/`，
//!   spec §9.3 —— 产物目录只读，数据必须写在这里）。
//! - `ext_capabilities`：返回宿主开放给插件空间的 IPC 命令清单（能力面快照），
//!   供插件运行时自助发现可用命令，无需依赖仓库同目录或试错式调用。
//!
//! 所有入口都 fail-closed：manifest 解析/校验失败、id 非法、ACL 越权、
//! 完整性不符一律拒绝。已注册命令受 [super::acl] 网关保护。

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Position, Size, WebviewBuilder, WebviewUrl,
    WebviewWindowBuilder,
};

use crate::error::{AppError, AppResult};

use super::{
    acl,
    assets::EXT_DIR_NAME,
    audit::{self, AuditEvent},
    integrity,
    manifest::{ExtensionDistribution, ExtensionManifest, MANIFEST_FILE},
    records, registry, signature,
    url::{extension_url, extension_window_label},
    EXT_DATA_DIR_NAME,
};

/// POC 插件 id（P1 spike，保留作网关/回写验证入口）。
pub const POC_EXTENSION_ID: &str = "bench-poc";

/// 插件诊断落盘文件名（P3.3 起**追加式 JSONL**：boot 不再覆盖先前 error）。
pub const POC_RESULT_FILE: &str = "ext-diagnostics.jsonl";

/// 插件窗口错误捕获脚本。
///
/// 注入到每个插件窗口：捕获未处理异常 / Promise 拒绝 / console.error，
/// 经 `ext_poc_report` 回写宿主（ACL 注册表已放行）。
/// 这是插件调试基建（P3.3 起落盘改为追加式），生产构建同样保留——
/// 错误数据只落本机应用数据目录，无外发。
pub const EXT_ERROR_CAPTURE_SCRIPT: &str = r#"(() => {
  const send = (payload) => {
    try {
      window.__TAURI_INTERNALS__?.invoke?.("ext_poc_report", { payload });
    } catch (_) { /* IPC 未就绪时丢弃（仅调试数据） */ }
  };
  const fmt = (value) => {
    try {
      if (value instanceof Error) return `${value.name}: ${value.message}\n${value.stack ?? ""}`;
      return typeof value === "object" ? JSON.stringify(value) : String(value);
    } catch (_) {
      return String(value);
    }
  };
  window.addEventListener("error", (e) => {
    send({ type: "ext-diagnostic", kind: "window-error", url: location.href,
      message: String(e.message), source: String(e.filename ?? ""), line: e.lineno ?? 0 });
  });
  window.addEventListener("unhandledrejection", (e) => {
    send({ type: "ext-diagnostic", kind: "unhandled-rejection", url: location.href,
      message: fmt(e.reason) });
  });
  const originalError = console.error.bind(console);
  console.error = (...args) => {
    send({ type: "ext-diagnostic", kind: "console.error", url: location.href,
      message: args.map(fmt).join(" ") });
    originalError(...args);
  };
  window.addEventListener("load", () => {
    send({ type: "ext-diagnostic", kind: "boot", url: location.href, message: "window load" });
  });
})();"#;

/// 已安装插件摘要（返回给插件中心）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionSummary {
    pub revoked: bool,
    pub platforms: Vec<String>,
    pub description_en: Option<String>,
    pub description_zh: Option<String>,
    pub id: String,
    pub version: String,
    pub display_zh: String,
    pub display_en: String,
    pub distribution: ExtensionDistribution,
    pub enabled: bool,
    /// 宿主版本是否满足 `engines.bench`（不兼容时禁止打开）。
    pub compatible: bool,
    pub engines_bench: String,
    pub acl_commands: Vec<String>,
    pub file_count: usize,
    pub expires_at: Option<String>,
    pub receipt_channel: Option<String>,
    pub receipt_official: Option<bool>,
    pub has_signer: bool,
}

/// 按需完整性校验报告（`ext_verify_installed`，宿主主窗口专用）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionVerifyReport {
    pub extension_id: String,
    pub version: Option<String>,
    pub ok: bool,
    pub manifest_valid: bool,
    pub platform_supported: bool,
    pub engine_compatible: bool,
    pub signature_verified: bool,
    pub files_verified: bool,
    pub revoked: bool,
    pub file_count: usize,
    pub total_bytes: u64,
    pub receipt_channel: Option<String>,
    pub receipt_official: Option<bool>,
    pub signer_digest: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub checked_at_unix: i64,
}

/// 插件根目录：`$APPDATA/extensions`。
fn extensions_root(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    Ok(dir.join(EXT_DIR_NAME))
}

/// 校验插件 id 并返回其产物目录（拒绝路径穿越）。
fn extension_dir(app: &AppHandle, extension_id: &str) -> AppResult<PathBuf> {
    if !super::manifest::is_valid_extension_id(extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    Ok(extensions_root(app)?.join(extension_id))
}

/// 插件私有数据目录：`$APPDATA/extension-data/<id>/`（spec §9.3）。
///
/// 数据目录不参与完整性校验，卸载默认保留。
pub(crate) fn extension_data_dir(app: &AppHandle, extension_id: &str) -> AppResult<PathBuf> {
    if !super::manifest::is_valid_extension_id(extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    Ok(dir.join(EXT_DATA_DIR_NAME).join(extension_id))
}

/// 读取并校验某插件的 manifest（fail-closed），返回 manifest 与 canonical 文本。
///
/// canonical 文本是 market 签名的验签对象（spec §4.1）：删 `signature` 字段、
/// 键升序、紧凑 JSON —— **不是** manifest 文件原样字节。
pub(super) fn read_manifest(dir: &Path) -> AppResult<(ExtensionManifest, String)> {
    let path = dir.join(MANIFEST_FILE);
    let text = fs::read_to_string(&path)
        .map_err(|e| AppError::not_found(format!("read {}: {e}", path.display())))?;
    let manifest = ExtensionManifest::parse(&text)?;
    let canonical = signature::canonical_manifest_text(&text)?;
    Ok((manifest, canonical))
}

/// 列出已安装插件（读每个产物的 manifest，跳过损坏条目并在错误信息中带过）。
#[tauri::command]
pub fn ext_list_installed(app: AppHandle) -> AppResult<Vec<ExtensionSummary>> {
    let root = extensions_root(&app)?;
    let mut summaries = Vec::new();
    let entries = match fs::read_dir(&root) {
        Ok(entries) => entries,
        // 首次启动目录不存在：返回空列表而非报错。
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(summaries),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !entry.file_type()?.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let (manifest, _canonical) = match read_manifest(&path) {
            Ok(result) => result,
            Err(error) => {
                eprintln!(
                    "[extension_host] skip invalid extension at {}: {error}",
                    path.display()
                );
                continue;
            }
        };
        // 平台门控（P5，spec §3.1 platforms）：声明不含当前支持平台的插件不出现在
        // 已装列表（能力判定由宿主做，renderer 不自行决定 —— D-007）。
        if entry.file_name() != manifest.id.as_str() || !manifest.supports_host_platform() {
            continue;
        }
        let state = super::activation::state(&path)?;
        let enabled = state == super::activation::State::Enabled;
        let compatible = manifest.satisfies_engines(&app.package_info().version.to_string());
        // display.zh 可选（v2 起）：缺失回退 en。先取展示名再移动其余字段。
        let display_en = manifest.display_name("en").to_string();
        let display_zh = manifest.display_name("zh").to_string();
        let receipt = records::Receipt::read(&app, &manifest.id).ok().flatten();
        let receipt_channel = receipt.as_ref().map(|r| r.channel.clone());
        let receipt_official = receipt.as_ref().map(|r| r.official);
        let has_signer =
            receipt.as_ref().is_some_and(|r| r.signer.is_some()) || manifest.signature.is_some();
        let file_count = manifest.files.len();
        summaries.push(ExtensionSummary {
            revoked: state == super::activation::State::Revoked,
            platforms: manifest
                .platforms
                .unwrap_or_else(|| vec!["macos".into(), "windows".into()]),
            description_en: manifest.description.as_ref().map(|d| d.en.clone()),
            description_zh: manifest.description.and_then(|d| d.zh),
            id: manifest.id,
            version: manifest.version,
            display_zh,
            display_en,
            distribution: manifest.distribution,
            enabled,
            compatible,
            engines_bench: manifest.engines.bench,
            acl_commands: manifest.acl.commands,
            file_count,
            expires_at: manifest.expires_at,
            receipt_channel,
            receipt_official,
            has_signer,
        });
    }
    summaries.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(summaries)
}

/// 主面板内嵌子 Webview 的逻辑坐标与尺寸。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn verify_extension_for_open(
    app: &AppHandle,
    extension_id: &str,
) -> AppResult<(ExtensionManifest, PathBuf)> {
    let open_verified = || -> AppResult<(ExtensionManifest, PathBuf)> {
        let dir = extension_dir(app, extension_id)?;
        let (manifest, canonical_text) = read_manifest(&dir)?;
        if manifest.id != extension_id {
            return Err(AppError::invalid_input(format!(
                "extension directory id `{extension_id}` does not match manifest id `{}`",
                manifest.id
            )));
        }
        manifest.ensure_supported_host()?;

        let host_version = app.package_info().version.to_string();
        if !manifest.satisfies_engines(&host_version) {
            return Err(AppError::unsupported(format!(
                "extension `{}` requires bench {}, current host is {host_version}",
                manifest.id, manifest.engines.bench
            )));
        }
        if let Some(receipt) = records::Receipt::read(app, extension_id)? {
            receipt.verify_open(&manifest, &canonical_text)?;
        } else if !registry::is_official_registry(&registry::registry_base_url()?) {
            // Preserve the old opening path until an existing installation has been claimed.
            signature::verify_distribution_signature(&manifest, &canonical_text)?;
        }
        integrity::verify_bundle_integrity(&dir, &manifest)?;
        if manifest.distribution == ExtensionDistribution::Market {
            records::check_version_monotonic(app, &manifest.id, &manifest.version)?;
        }
        records::record_verified_version(app, &manifest.id, &manifest.version)?;
        Ok((manifest, dir))
    };
    let (manifest, dir) = match open_verified() {
        Ok(result) => result,
        Err(error) => {
            audit::record(
                app,
                AuditEvent::VerifyFail,
                extension_id,
                None,
                Some(&error.message),
            );
            return Err(error);
        }
    };

    let state = super::activation::state(&dir)?;
    if state == super::activation::State::Revoked {
        return Err(AppError::new("EXTENSION_REVOKED", "Revoked by registry"));
    }
    if state != super::activation::State::Enabled {
        return Err(AppError::invalid_input(format!(
            "extension `{}` is disabled",
            manifest.id
        )));
    }
    Ok((manifest, dir))
}

fn hide_other_embedded_extensions(app: &AppHandle, keep_label: Option<&str>) {
    for (label, webview) in app.webviews() {
        if !label.starts_with(acl::EXT_WINDOW_PREFIX) {
            continue;
        }
        if keep_label.is_some_and(|k| k == label) {
            continue;
        }
        // 仅隐藏挂载在主窗口上的嵌入式子 Webview，不影响独立弹出的插件窗口。
        if webview.window().label() == "main" {
            let _ = webview.hide();
        }
    }
}

/// 在主面板内嵌打开插件（Tauri v2 子 Webview，告别弹窗）。
#[tauri::command]
pub fn ext_open_embedded(
    app: AppHandle,
    extension_id: String,
    locale: Option<String>,
    bounds: EmbeddedBounds,
) -> AppResult<String> {
    let _activation = super::activation::guard()?;
    let (manifest, _dir) = verify_extension_for_open(&app, &extension_id)?;
    let label = extension_window_label(&manifest.id);
    let url = extension_url(&manifest.id, &manifest.entry.index)?;
    acl::register_extension_permissions(&manifest.id, &manifest.acl.commands);

    let main_window = app
        .get_window("main")
        .ok_or_else(|| AppError::internal("main window not found"))?;
    let pos = Position::Logical(LogicalPosition::new(bounds.x.max(0.0), bounds.y.max(0.0)));
    let size = Size::Logical(LogicalSize::new(
        bounds.width.max(120.0),
        bounds.height.max(120.0),
    ));

    // 如果之前是以独立窗口打开的，先关闭独立窗口再切回内嵌。
    if let Some(standalone) = app.get_webview_window(&label) {
        let _ = standalone.close();
    }

    hide_other_embedded_extensions(&app, Some(&label));

    if let Some(existing) = app.get_webview(&label) {
        if existing.window().label() == "main" {
            let _ = existing.set_position(pos);
            let _ = existing.set_size(size);
            let _ = existing.show();
            let _ = existing.set_focus();
            return Ok(label);
        }
    }

    let locale_script = format!(
        "window.__BENCH_EXT_LOCALE = {};",
        serde_json::to_string(&locale).unwrap_or_else(|_| "null".to_string())
    );
    let builder = WebviewBuilder::new(&label, WebviewUrl::CustomProtocol(url))
        .initialization_script(locale_script)
        .initialization_script(EXT_ERROR_CAPTURE_SCRIPT);

    if let Err(error) = main_window.add_child(builder, pos, size) {
        acl::revoke_extension_permissions(&manifest.id);
        return Err(AppError::internal(format!(
            "embed extension webview failed: {error}"
        )));
    }
    Ok(label)
}

/// 同步更新主面板内嵌插件的位置与尺寸（窗口缩放/布局变更时调用）。
#[tauri::command]
pub fn ext_embed_set_bounds(
    app: AppHandle,
    extension_id: String,
    bounds: EmbeddedBounds,
) -> AppResult<()> {
    let label = extension_window_label(&extension_id);
    if let Some(webview) = app.get_webview(&label) {
        if webview.window().label() == "main" {
            let pos = Position::Logical(LogicalPosition::new(bounds.x.max(0.0), bounds.y.max(0.0)));
            let size = Size::Logical(LogicalSize::new(
                bounds.width.max(120.0),
                bounds.height.max(120.0),
            ));
            let _ = webview.set_position(pos);
            let _ = webview.set_size(size);
        }
    }
    Ok(())
}

/// 隐藏全部主面板内嵌插件（切回主面板其他视图时避免原生子 Webview 遮挡）。
#[tauri::command]
pub fn ext_embed_hide_all(app: AppHandle) -> AppResult<()> {
    hide_other_embedded_extensions(&app, None);
    Ok(())
}

/// 关闭指定主面板内嵌插件并释放其 ACL 与 Sidecar 服务。
#[tauri::command]
pub fn ext_embed_close(app: AppHandle, extension_id: String) -> AppResult<()> {
    let label = extension_window_label(&extension_id);
    if let Some(webview) = app.get_webview(&label) {
        if webview.window().label() == "main" {
            let _ = webview.close();
        }
    }
    super::sidecar::stop_service_by_id(&extension_id);
    acl::revoke_extension_permissions(&extension_id);
    Ok(())
}

/// 打开插件窗口（label `ext-<id>`），返回窗口 label（独立弹窗模式，供「弹出独立窗口」使用）。
#[tauri::command]
pub fn ext_open(app: AppHandle, extension_id: String, locale: Option<String>) -> AppResult<String> {
    let _activation = super::activation::guard()?;
    let (manifest, _dir) = verify_extension_for_open(&app, &extension_id)?;

    let label = extension_window_label(&manifest.id);
    let url = extension_url(&manifest.id, &manifest.entry.index)?;
    // 如果之前是以主面板内嵌打开的，先关闭内嵌实例再弹出独立窗口。
    if let Some(embedded) = app.get_webview(&label) {
        if embedded.window().label() == "main" {
            let _ = embedded.close();
        }
    }
    // The IPC gateway enforces each plugin's verified manifest ACL, not only
    // the host-wide command capability set.
    acl::register_extension_permissions(&manifest.id, &manifest.acl.commands);
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.set_focus();
        return Ok(label);
    }
    let locale_script = format!(
        "window.__BENCH_EXT_LOCALE = {};",
        serde_json::to_string(&locale).unwrap_or_else(|_| "null".to_string())
    );
    let build_result = WebviewWindowBuilder::new(&app, &label, WebviewUrl::CustomProtocol(url))
        .title(format!("{} · Bench Extension", manifest.display_name("en")))
        .inner_size(960.0, 680.0)
        .center()
        .initialization_script(locale_script)
        .initialization_script(EXT_ERROR_CAPTURE_SCRIPT)
        .build();
    if let Err(error) = build_result {
        acl::revoke_extension_permissions(&manifest.id);
        return Err(AppError::internal(format!(
            "open extension window failed: {error}"
        )));
    }
    Ok(label)
}

/// 按需校验已安装插件的完整性、清单、平台/宿主兼容性、签名/收据与吊销状态（仅宿主主窗口可调）。
#[tauri::command]
pub async fn ext_verify_installed(
    app: AppHandle,
    webview: tauri::Webview,
    extension_id: String,
) -> AppResult<ExtensionVerifyReport> {
    if webview.label() != "main" {
        return Err(AppError::forbidden_path(
            "ext_verify_installed is only available to the host main window",
        ));
    }
    if !super::manifest::is_valid_extension_id(&extension_id) {
        return Err(AppError::invalid_input(format!(
            "invalid extension id `{extension_id}`"
        )));
    }
    let dir = extension_dir(&app, &extension_id)?;
    let records_root = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?
        .join(records::EXT_RECORDS_DIR_NAME);
    let host_version = app.package_info().version.to_string();
    let id_clone = extension_id.clone();
    let report = tokio::task::spawn_blocking(move || {
        let _guard = super::mutation_guard()?;
        let _activation = super::activation::guard()?;
        verify_installed_at(&dir, &records_root, &id_clone, &host_version)
    })
    .await
    .map_err(|e| AppError::task_failed(format!("ext_verify_installed task failed: {e}")))??;

    if !report.ok {
        audit::record(
            &app,
            AuditEvent::VerifyFail,
            &extension_id,
            report.version.as_deref(),
            report.error_message.as_deref(),
        );
    }
    Ok(report)
}

fn verify_installed_at(
    dir: &Path,
    records_root: &Path,
    extension_id: &str,
    host_version: &str,
) -> AppResult<ExtensionVerifyReport> {
    if !dir.exists() {
        return Err(AppError::not_found(format!(
            "extension `{extension_id}` is not installed"
        )));
    }
    let checked_at_unix = chrono::Utc::now().timestamp();
    let mut error_code: Option<String> = None;
    let mut error_message: Option<String> = None;
    let mut record_err = |err: AppError| {
        if error_code.is_none() {
            error_code = Some(err.code);
            error_message = Some(err.message);
        }
    };

    let revoked = match super::activation::state(dir) {
        Ok(super::activation::State::Revoked) => {
            record_err(AppError::new("EXTENSION_REVOKED", "Revoked by registry"));
            true
        }
        Ok(_) => false,
        Err(err) => {
            record_err(err);
            false
        }
    };

    let (manifest, canonical_text) = match read_manifest(dir) {
        Ok(pair) => pair,
        Err(err) => {
            record_err(err);
            return Ok(ExtensionVerifyReport {
                extension_id: extension_id.to_owned(),
                version: None,
                ok: false,
                manifest_valid: false,
                platform_supported: false,
                engine_compatible: false,
                signature_verified: false,
                files_verified: false,
                revoked,
                file_count: 0,
                total_bytes: 0,
                receipt_channel: None,
                receipt_official: None,
                signer_digest: None,
                error_code,
                error_message,
                checked_at_unix,
            });
        }
    };

    let manifest_valid = if manifest.id != extension_id {
        record_err(AppError::invalid_input(format!(
            "extension directory id `{extension_id}` does not match manifest id `{}`",
            manifest.id
        )));
        false
    } else {
        true
    };

    let platform_supported = match manifest.ensure_supported_host() {
        Ok(()) => true,
        Err(err) => {
            record_err(err);
            false
        }
    };

    let engine_compatible = if manifest.satisfies_engines(host_version) {
        true
    } else {
        record_err(AppError::unsupported(format!(
            "extension `{}` requires bench {}, current host is {host_version}",
            manifest.id, manifest.engines.bench
        )));
        false
    };

    let mut receipt_channel = None;
    let mut receipt_official = None;
    let mut signer_digest = None;
    let signature_verified = match records::Receipt::read_at(records_root, extension_id) {
        Ok(Some(receipt)) => {
            receipt_channel = Some(receipt.channel.clone());
            receipt_official = Some(receipt.official);
            signer_digest = receipt.signer.clone();
            match receipt.verify_open(&manifest, &canonical_text) {
                Ok(()) => true,
                Err(err) => {
                    record_err(err);
                    false
                }
            }
        }
        Ok(None) => match manifest.distribution {
            ExtensionDistribution::Bundled => true,
            ExtensionDistribution::Market => {
                // The current registry is not proof of where an old installation came from.
                let key = std::env::var(signature::REGISTRY_PUBKEY_ENV).ok();
                match signature::verify_signature_with(
                    &manifest,
                    &canonical_text,
                    key.as_deref(),
                    false,
                ) {
                    Ok(()) => true,
                    Err(err) => {
                        record_err(err);
                        false
                    }
                }
            }
        },
        Err(err) => {
            record_err(err);
            false
        }
    };

    let files_verified = match integrity::verify_bundle_integrity(dir, &manifest) {
        Ok(()) => true,
        Err(err) => {
            record_err(err);
            false
        }
    };

    if manifest.distribution == ExtensionDistribution::Market {
        if let Err(err) = records::check_monotonic_at(records_root, &manifest.id, &manifest.version)
        {
            record_err(err);
        }
    }

    let ok = manifest_valid
        && platform_supported
        && engine_compatible
        && signature_verified
        && files_verified
        && !revoked
        && error_code.is_none();

    Ok(ExtensionVerifyReport {
        extension_id: extension_id.to_owned(),
        version: Some(manifest.version),
        ok,
        manifest_valid,
        platform_supported,
        engine_compatible,
        signature_verified,
        files_verified,
        revoked,
        file_count: manifest.files.len(),
        total_bytes: manifest.files.iter().map(|f| f.size).sum(),
        receipt_channel,
        receipt_official,
        signer_digest,
        error_code,
        error_message,
        checked_at_unix,
    })
}

/// 卸载插件：关闭窗口并删除产物目录（含禁用标记，带文件占用有限重试）。
///
/// **默认保留插件私有数据目录**（`$APPDATA/extension-data/<id>/`，spec §9.3）；
/// 「清除残留数据」独立入口属插件中心 P4 项。同时清除版本水位，
/// 使重装旧版本不被历史水位卡死。
#[tauri::command]
pub async fn ext_uninstall(
    app: AppHandle,
    webview: tauri::Webview,
    extension_id: String,
) -> AppResult<()> {
    if webview.label() != "main" {
        return Err(AppError::forbidden_path(
            "ext_uninstall is only available to the host main window",
        ));
    }
    let _guard = super::mutation_guard()?;
    let _activation = super::activation::guard()?;
    let dir = extension_dir(&app, &extension_id)?;
    // 仅允许删除合法插件目录（防止误删任意路径）。
    let (manifest, _canonical) = read_manifest(&dir)?;
    if manifest.id != extension_id {
        return Err(AppError::invalid_input(format!(
            "extension directory id `{extension_id}` does not match manifest id `{}`",
            manifest.id
        )));
    }
    let marker = records::removal_marker(&app, &extension_id)?;
    if let Some(parent) = marker.parent() {
        fs::create_dir_all(parent).map_err(|e| AppError::io(e.to_string()))?;
    }
    stop_extension(&app, &extension_id)?;
    let dir_for_retire = dir.clone();
    tokio::task::spawn_blocking(move || retire_bundle(&dir_for_retire, &marker))
        .await
        .map_err(|e| AppError::task_failed(format!("ext_uninstall task failed: {e}")))??;
    super::activation::retired(&dir);
    // 产物已删除；水位清理失败不阻断卸载（仅记录）。
    if let Err(error) = records::clear_record(&app, &extension_id) {
        eprintln!("[extension_host] clear version record for `{extension_id}` failed: {error}");
    }
    audit::record(
        &app,
        AuditEvent::Uninstall,
        &manifest.id,
        Some(&manifest.version),
        None,
    );
    Ok(())
}

pub(super) fn stop_extension(app: &AppHandle, id: &str) -> AppResult<()> {
    acl::revoke_extension_permissions(id);
    super::sidecar::stop_service_by_id(id);
    let label = extension_window_label(id);
    if let Some(existing) = app.get_webview_window(&label) {
        existing
            .destroy()
            .map_err(|_| AppError::internal("Could not close plugin window"))?;
    }
    if let Some(embedded) = app.get_webview(&label) {
        if embedded.window().label() == "main" {
            embedded
                .close()
                .map_err(|_| AppError::internal("Could not close embedded plugin"))?;
        }
    }
    Ok(())
}

/// 启用/禁用插件（以 `.disabled` 标记实现；禁用时关闭已开窗口），返回新状态。
#[tauri::command]
pub fn ext_set_enabled(
    app: AppHandle,
    webview: tauri::Webview,
    extension_id: String,
    enabled: bool,
) -> AppResult<bool> {
    if webview.label() != "main" {
        return Err(AppError::forbidden_path(
            "ext_set_enabled is only available to the host main window",
        ));
    }
    let _guard = super::mutation_guard()?;
    let _activation = super::activation::guard()?;
    let dir = extension_dir(&app, &extension_id)?;
    // id 合法性之外再确认插件存在（manifest 可读）。
    let (manifest, _canonical) = read_manifest(&dir)?;
    if manifest.id != extension_id {
        return Err(AppError::invalid_input(format!(
            "extension directory id `{extension_id}` does not match manifest id `{}`",
            manifest.id
        )));
    }
    super::activation::manual(&dir, enabled)?;
    if !enabled {
        stop_extension(&app, &extension_id)?;
    }
    audit::record(
        &app,
        if enabled {
            AuditEvent::Enable
        } else {
            AuditEvent::Disable
        },
        &manifest.id,
        Some(&manifest.version),
        None,
    );
    Ok(enabled)
}

/// 返回调用方插件窗口的私有数据目录（`$APPDATA/extension-data/<id>/`），
/// 不存在则创建（spec §9.3：路径经 IPC 提供给插件）。
///
/// 目录从窗口 label（`ext-<id>`）推导，**不信任调用参数**；非插件窗口
/// 调用一律拒绝。
#[tauri::command]
pub fn ext_data_dir(webview: tauri::Webview) -> AppResult<String> {
    let label = webview.label().to_string();
    let Some(extension_id) = label.strip_prefix(super::acl::EXT_WINDOW_PREFIX) else {
        return Err(AppError::invalid_input(
            "ext_data_dir is only available to extension windows",
        ));
    };
    let dir = extension_data_dir(webview.app_handle(), extension_id)?;
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create data dir: {e}")))?;
    Ok(dir.to_string_lossy().into_owned())
}

/// 宿主开放给插件空间的 IPC 命令清单（能力面快照，spec §7 / §9.4）。
///
/// 供插件在运行时自助发现可用命令，无需依赖「两仓库同目录」或试错式调用。
/// 返回调用插件已验证 manifest 中登记的有效命令子集。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostCapability {
    /// 该插件经签名、完整性和 manifest ACL 校验后获准调用的命令名。
    pub commands: Vec<String>,
}

/// 返回调用插件当前获准使用的 IPC 命令清单。
///
/// 命令本身也必须列在调用插件的 `manifest.acl.commands` 中。返回值按窗口 label
/// 解析插件 ID，并只公开该插件已验证的 ACL，避免暴露其他插件的权限清单。
#[tauri::command]
pub fn ext_capabilities(webview: tauri::Webview) -> AppResult<HostCapability> {
    let label = webview.label();
    let Some(extension_id) = label.strip_prefix(super::acl::EXT_WINDOW_PREFIX) else {
        return Err(AppError::invalid_input(
            "ext_capabilities is only available to extension windows",
        ));
    };
    let commands = super::acl::permissions_for_extension(extension_id);
    Ok(HostCapability { commands })
}

/// P1 语义保留：打开 POC 插件窗口（等价 `ext_open("bench-poc")`）。
#[tauri::command]
pub fn ext_poc_open(app: AppHandle) -> AppResult<String> {
    let root = extensions_root(&app)?;
    let index = root.join(POC_EXTENSION_ID).join("index.html");
    if !index.exists() {
        return Err(AppError::not_found(format!(
            "POC extension bundle not found: {} — run `pnpm run poc:extension` first",
            index.display()
        )));
    }
    ext_open(app, POC_EXTENSION_ID.to_string(), None)
}

const MAX_DIAGNOSTIC_PAYLOAD_BYTES: usize = 32 * 1024;

/// 接收插件页诊断上报并**追加**落盘（P3.3：由覆盖式改为追加式 JSONL，
/// boot 事件不再覆盖先前 error；沿用审计日志的 2MB 环形滚动，并限制单条大小与脱敏）。
#[tauri::command]
pub fn ext_poc_report(app: AppHandle, payload: Value) -> AppResult<()> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::internal(format!("resolve app data dir failed: {e}")))?;
    fs::create_dir_all(&dir).map_err(|e| AppError::io(format!("create app data dir: {e}")))?;

    let path = dir.join(POC_RESULT_FILE);
    let line = serde_json::to_string(&payload)
        .map_err(|e| AppError::internal(format!("serialize diagnostic payload: {e}")))?;
    if line.len() > MAX_DIAGNOSTIC_PAYLOAD_BYTES {
        return Err(AppError::invalid_input(
            "diagnostic payload exceeds maximum allowed size",
        ));
    }
    let sanitized = super::lifecycle::sanitize_diagnostic_line(&line);
    audit::append_jsonl_line(&path, &sanitized)
}

const UNINSTALL_RETRY_DELAYS_MS: &[u64] = &[80, 160, 240, 320];

fn is_busy_io_error(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ResourceBusy
    ) || matches!(error.raw_os_error(), Some(5 | 16 | 32 | 33 | 66))
}

fn cleanup_stale_removed_siblings(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let text = name.to_string_lossy();
        let retired = text.strip_prefix(".removed-").is_some_and(|suffix| {
            uuid::Uuid::parse_str(suffix)
                .is_ok_and(|id| id.get_version_num() == 4 && id.to_string() == suffix)
        });
        if retired && entry.file_type().is_ok_and(|ft| ft.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn retire_bundle_with<F>(
    dir: &Path,
    marker: &Path,
    retry_delays_ms: &[u64],
    mut rename_op: F,
) -> AppResult<()>
where
    F: FnMut(&Path, &Path) -> std::io::Result<()>,
{
    fs::write(marker, "").map_err(|e| AppError::io(format!("persist uninstall: {e}")))?;
    let retired = dir.with_file_name(format!(".removed-{}", uuid::Uuid::new_v4()));
    let max_attempts = retry_delays_ms.len() + 1;
    let mut last_error: Option<std::io::Error> = None;

    for attempt in 0..max_attempts {
        match rename_op(dir, &retired) {
            Ok(()) => {
                last_error = None;
                break;
            }
            Err(error) => {
                let busy = is_busy_io_error(&error);
                last_error = Some(error);
                if busy && attempt < retry_delays_ms.len() {
                    let delay = retry_delays_ms[attempt];
                    if delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(delay));
                    }
                    continue;
                }
                break;
            }
        }
    }

    if let Some(error) = last_error {
        let _ = fs::remove_file(marker);
        if is_busy_io_error(&error) {
            return Err(AppError::new(
                "EXTENSION_FILES_IN_USE",
                "Extension files are currently in use. Close any running extension windows or processes and try again.",
            ));
        }
        return Err(AppError::io(format!("uninstall extension: {error}")));
    }

    if let Err(error) = fs::remove_dir_all(&retired) {
        eprintln!("[extension_host] cleanup after uninstall: {error}");
    }
    if let Some(parent) = dir.parent() {
        cleanup_stale_removed_siblings(parent);
    }
    Ok(())
}

fn retire_bundle(dir: &Path, marker: &Path) -> AppResult<()> {
    retire_bundle_with(dir, marker, UNINSTALL_RETRY_DELAYS_MS, |from, to| {
        fs::rename(from, to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn uninstall_preserves_private_data_and_marks_only_successful_removals() {
        let root = std::env::temp_dir().join(format!("bench-retire-{}", uuid::Uuid::new_v4()));
        let dir = root.join("extensions/demo");
        let stale = root.join(format!("extensions/.removed-{}", uuid::Uuid::new_v4()));
        let unrelated = root.join("extensions/.removed-stale-old");
        fs::create_dir_all(&unrelated).unwrap();
        let marker = root.join("uninstalled");
        let data = root.join("extension-data/demo");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("settings"), "saved").unwrap();
        assert!(retire_bundle(&dir, &marker).is_err());
        assert!(!marker.exists());
        fs::create_dir_all(&dir).unwrap();
        fs::create_dir_all(&stale).unwrap();
        fs::write(dir.join("index.html"), "demo").unwrap();
        retire_bundle(&dir, &marker).unwrap();
        assert!(!dir.exists());
        assert!(unrelated.is_dir());
        assert!(
            !stale.exists(),
            "stale .removed-* sibling should be cleaned"
        );
        assert!(marker.is_file());
        assert_eq!(fs::read_to_string(data.join("settings")).unwrap(), "saved");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn uninstall_retries_transient_busy_error_and_reports_files_in_use_when_exhausted() {
        let root = std::env::temp_dir().join(format!("bench-retry-{}", uuid::Uuid::new_v4()));
        let dir = root.join("extensions/demo");
        let marker = root.join("uninstalled");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("index.html"), "demo").unwrap();

        // Succeeds on 3rd attempt after 2 transient PermissionDenied errors.
        let mut attempts = 0usize;
        retire_bundle_with(&dir, &marker, &[0, 0, 0, 0], |from, to| {
            attempts += 1;
            if attempts < 3 {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "sharing violation",
                ))
            } else {
                fs::rename(from, to)
            }
        })
        .expect("should succeed after transient busy retry");
        assert_eq!(attempts, 3);
        assert!(marker.is_file());

        // Exhausting all 5 busy attempts rolls back marker and returns EXTENSION_FILES_IN_USE.
        fs::create_dir_all(&dir).unwrap();
        let _ = fs::remove_file(&marker);
        let mut exhausted_attempts = 0usize;
        let err = retire_bundle_with(&dir, &marker, &[0, 0, 0, 0], |_, _| {
            exhausted_attempts += 1;
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "locked",
            ))
        })
        .unwrap_err();
        assert_eq!(exhausted_attempts, 5);
        assert_eq!(err.code, "EXTENSION_FILES_IN_USE");
        assert!(!marker.exists(), "marker must be removed on failure");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn verify_installed_reports_itemized_pass_and_tamper_failures() {
        let root = std::env::temp_dir().join(format!("bench-verify-{}", uuid::Uuid::new_v4()));
        let dir = root.join("extensions/demo");
        let records_root = root.join("records");
        fs::create_dir_all(&dir).unwrap();
        let html = b"<html>ok</html>";
        fs::write(dir.join("index.html"), html).unwrap();
        let manifest = format!(
            r#"{{
                "schemaVersion": 2,
                "id": "demo",
                "version": "1.0.0",
                "display": {{ "en": "Demo" }},
                "distribution": "bundled",
                "entry": {{ "index": "index.html" }},
                "files": [{{ "path": "index.html", "sha256": "{}", "size": {} }}],
                "acl": {{ "commands": [] }},
                "engines": {{ "bench": ">=1.0.0" }}
            }}"#,
            sha256_hex(html),
            html.len()
        );
        fs::write(dir.join(MANIFEST_FILE), &manifest).unwrap();

        let ok_report = verify_installed_at(&dir, &records_root, "demo", "1.53.0").unwrap();
        assert!(ok_report.ok);
        assert!(ok_report.manifest_valid);
        assert!(ok_report.platform_supported);
        assert!(ok_report.engine_compatible);
        assert!(ok_report.signature_verified);
        assert!(ok_report.files_verified);
        assert!(!ok_report.revoked);
        assert_eq!(ok_report.file_count, 1);
        assert_eq!(ok_report.total_bytes, html.len() as u64);

        // Tampered file causes files_verified = false and ok = false.
        fs::write(dir.join("index.html"), b"<html>evil</html>").unwrap();
        let bad_report = verify_installed_at(&dir, &records_root, "demo", "1.53.0").unwrap();
        assert!(!bad_report.ok);
        assert!(bad_report.manifest_valid);
        assert!(!bad_report.files_verified);
        assert_eq!(bad_report.error_code.as_deref(), Some("FORBIDDEN_PATH"));

        // Restore valid file but mark revoked -> revoked = true and ok = false.
        fs::write(dir.join("index.html"), html).unwrap();
        super::super::activation::revoke(&dir).unwrap();
        let revoked_report = verify_installed_at(&dir, &records_root, "demo", "1.53.0").unwrap();
        assert!(!revoked_report.ok);
        assert!(revoked_report.revoked);
        assert_eq!(
            revoked_report.error_code.as_deref(),
            Some("EXTENSION_REVOKED")
        );

        fs::remove_dir_all(root).ok();
    }
}
