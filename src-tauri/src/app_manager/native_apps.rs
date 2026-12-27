//! Install ad-hoc signed native apps from the device-bound local archive.
//! The renderer can only select a fixed ID. Check bundle identity and signature before use.

#[cfg(target_os = "macos")]
use super::installer::{codesign, extractor};
use super::operations::operation_result;
use super::types::OperationResult;
use serde::Serialize;
#[cfg(target_os = "macos")]
use std::path::Path;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::process::Command;
#[cfg(target_os = "macos")]
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeAppMarketItem {
    pub id: String,
    pub supported: bool,
    pub installed: bool,
    pub conflict: bool,
    pub installed_version: Option<String>,
    pub available_version: Option<String>,
    // None means unchecked or incomparable, including a missing marketing version.
    pub update_available: Option<bool>,
}

#[cfg(target_os = "macos")]
const MAX_ARTIFACT_EXTRACTED_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
struct NativeAppSpec {
    id: &'static str,
    #[cfg(target_os = "macos")]
    bundle_id: &'static str,
    #[cfg(target_os = "macos")]
    display_name: &'static str,
    #[cfg(target_os = "macos")]
    bundle_name: &'static str,
}

const NATIVE_APPS: [NativeAppSpec; 2] = [
    NativeAppSpec {
        id: "local-toolbox",
        #[cfg(target_os = "macos")]
        bundle_id: "com.local.dailycheckin.helper",
        #[cfg(target_os = "macos")]
        display_name: "本地工具箱",
        #[cfg(target_os = "macos")]
        bundle_name: "本地工具箱.app",
    },
    NativeAppSpec {
        id: "abb-dev-toolbox",
        #[cfg(target_os = "macos")]
        bundle_id: "com.local.devservicemanager",
        #[cfg(target_os = "macos")]
        display_name: "ABB 开发工具箱",
        #[cfg(target_os = "macos")]
        bundle_name: "ABB开发工具箱.app",
    },
];

/// User-owned install location reserved for the plugin-center native app cards.
#[cfg(target_os = "macos")]
pub fn managed_apps_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Applications").join("Bench Apps"))
}

/// App Manager deliberately skips this dedicated directory.
#[cfg(target_os = "macos")]
pub fn is_managed_apps_dir(path: &Path) -> bool {
    managed_apps_dir().is_some_and(|managed| {
        let managed = std::fs::canonicalize(&managed).unwrap_or(managed);
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        managed == path
    })
}

/// Local catalog state is independent of the extension registry/network.
pub fn market_list() -> Vec<NativeAppMarketItem> {
    NATIVE_APPS.iter().map(market_item).collect()
}

#[cfg(target_os = "macos")]
fn market_item(spec: &NativeAppSpec) -> NativeAppMarketItem {
    let mut item = NativeAppMarketItem {
        id: spec.id.to_string(),
        supported: std::env::consts::ARCH == "aarch64",
        installed: false,
        conflict: false,
        installed_version: None,
        available_version: None,
        update_available: None,
    };
    if !item.supported {
        return item;
    }
    let Some(target) = managed_apps_dir().map(|dir| dir.join(spec.bundle_name)) else {
        item.conflict = true;
        return item;
    };
    let Some(managed_dir) = target.parent() else {
        item.conflict = true;
        return item;
    };
    let Some(applications_dir) = managed_dir.parent() else {
        item.conflict = true;
        return item;
    };
    if !directory_is_safe_or_missing(applications_dir) || !directory_is_safe_or_missing(managed_dir)
    {
        item.conflict = true;
        return item;
    }
    match std::fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            match read_bundle_identifier(&target) {
                Some(bundle_id) if bundle_id == spec.bundle_id => {
                    item.installed = true;
                    item.installed_version = bundle_version(&target);
                }
                _ => item.conflict = true,
            }
        }
        Ok(_) => item.conflict = true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => item.conflict = true,
    }
    item
}

#[cfg(not(target_os = "macos"))]
fn market_item(spec: &NativeAppSpec) -> NativeAppMarketItem {
    NativeAppMarketItem {
        id: spec.id.to_string(),
        supported: false,
        installed: false,
        conflict: false,
        installed_version: None,
        available_version: None,
        update_available: None,
    }
}

#[cfg(target_os = "macos")]
fn directory_is_safe_or_missing(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata.is_dir() && !metadata.file_type().is_symlink(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

#[cfg(target_os = "macos")]
fn managed_bundle_path(spec: &NativeAppSpec) -> Result<PathBuf, String> {
    let managed_dir = managed_apps_dir().ok_or("无法定位当前用户目录")?;
    let applications_dir = managed_dir
        .parent()
        .ok_or_else(|| "无法定位用户应用程序目录".to_string())?;
    if !directory_is_safe_or_missing(applications_dir)
        || !directory_is_safe_or_missing(&managed_dir)
    {
        return Err("Bench 原生应用目录不是安全的普通目录。".into());
    }
    Ok(managed_dir.join(spec.bundle_name))
}

#[cfg(target_os = "macos")]
fn parse_app_version(raw: &str) -> Option<semver::Version> {
    let value = raw.trim();
    if value.is_empty() || value.len() > 80 {
        return None;
    }
    // Older bundles may use a one- or two-component marketing version.
    if value.bytes().all(|ch| ch.is_ascii_digit() || ch == b'.') {
        match value.matches('.').count() {
            0 => return semver::Version::parse(&format!("{value}.0.0")).ok(),
            1 => return semver::Version::parse(&format!("{value}.0")).ok(),
            _ => {}
        }
    }
    semver::Version::parse(value).ok()
}

#[cfg(target_os = "macos")]
fn bundle_version(bundle: &Path) -> Option<String> {
    let value = plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?;
    let raw = value
        .as_dictionary()?
        .get("CFBundleShortVersionString")?
        .as_string()?;
    parse_app_version(raw).map(|version| version.to_string())
}

#[cfg(target_os = "macos")]
fn has_upgrade(installed: Option<&str>, available: Option<&str>) -> Option<bool> {
    let current = parse_app_version(installed?)?;
    let candidate = parse_app_version(available?)?;
    Some(candidate.cmp_precedence(&current).is_gt())
}

#[cfg(target_os = "macos")]
fn read_bundle_identifier(app_bundle: &Path) -> Option<String> {
    plist::Value::from_file(app_bundle.join("Contents/Info.plist"))
        .ok()?
        .into_dictionary()?
        .get("CFBundleIdentifier")?
        .as_string()
        .map(ToString::to_string)
}

#[cfg(target_os = "macos")]
fn app_spec(id: &str) -> Option<&'static NativeAppSpec> {
    NATIVE_APPS.iter().find(|spec| spec.id == id)
}

#[cfg(target_os = "macos")]
fn extract_catalog(archive: &Path, extraction_dir: &Path) -> Result<(), String> {
    std::fs::create_dir(extraction_dir).map_err(|_| "无法创建 本机应用包解压目录。".to_string())?;
    extractor::extract_zip_contents_with_limit(
        archive,
        extraction_dir,
        None,
        MAX_ARTIFACT_EXTRACTED_BYTES,
    )
    .map_err(|_| "本机应用包结构无效，已拒绝解压。".to_string())?;

    let expected = NATIVE_APPS
        .iter()
        .map(|app| app.bundle_name)
        .collect::<std::collections::HashSet<_>>();
    let entries = std::fs::read_dir(extraction_dir)
        .map_err(|_| "无法读取解压后的 本机应用包。".to_string())?;
    let mut seen = std::collections::HashSet::with_capacity(NATIVE_APPS.len());
    for entry in entries {
        let entry = entry.map_err(|_| "无法读取解压后的 本机应用包。".to_string())?;
        let name = entry
            .file_name()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| "本机应用包含有无效文件名。".to_string())?;
        let metadata = std::fs::symlink_metadata(entry.path())
            .map_err(|_| "无法检查解压后的 本机应用包。".to_string())?;
        if !expected.contains(name.as_str())
            || !seen.insert(name)
            || !metadata.is_dir()
            || metadata.file_type().is_symlink()
        {
            return Err("本机应用包目录不符合 Bench 的固定目录。".into());
        }
    }
    if seen.len() != NATIVE_APPS.len() {
        return Err("本机应用包缺少已登记的应用。".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn read_bundle_id(app_bundle: &Path) -> Result<String, String> {
    let info = plist::Value::from_file(app_bundle.join("Contents/Info.plist"))
        .map_err(|_| "应用包缺少有效的 Info.plist".to_string())?;
    info.as_dictionary()
        .and_then(|dictionary| dictionary.get("CFBundleIdentifier"))
        .and_then(plist::Value::as_string)
        .map(str::to_owned)
        .ok_or_else(|| "应用包未声明 Bundle ID".into())
}

#[cfg(target_os = "macos")]
fn verify_native_bundle(app_bundle: &Path, spec: &NativeAppSpec) -> Result<(), String> {
    if read_bundle_id(app_bundle)? != spec.bundle_id {
        return Err("应用包 Bundle ID 与 Bench 目录不一致".into());
    }
    codesign::verify_signature(app_bundle).map_err(|_| "应用代码签名校验失败".to_string())?;
    let signature =
        codesign::read_codesign_info(app_bundle).map_err(|_| "无法读取应用代码签名".to_string())?;
    if signature.bundle_id.as_deref() != Some(spec.bundle_id)
        || signature.signature.as_deref() != Some("adhoc")
        || signature.team_id.is_some()
        || signature.authority.is_some()
    {
        return Err("本机应用必须是 Bench 允许的 ad-hoc 签名包。".into());
    }
    codesign::verify_platform_compatibility(app_bundle)
        .map_err(|_| "应用不兼容当前 macOS 或 Apple 芯片。".to_string())?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn ensure_managed_apps_dir() -> Result<PathBuf, String> {
    let managed_dir = managed_apps_dir().ok_or("无法定位当前用户目录")?;
    let applications_dir = managed_dir
        .parent()
        .ok_or_else(|| "无法定位用户应用程序目录".to_string())?;
    for directory in [applications_dir, managed_dir.as_path()] {
        match std::fs::symlink_metadata(directory) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("Bench 原生应用目录不是安全的普通目录。".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir(directory)
                    .map_err(|_| "无法创建 Bench 原生应用目录。".to_string())?;
                let metadata = std::fs::symlink_metadata(directory)
                    .map_err(|_| "无法检查 Bench 原生应用目录。".to_string())?;
                if !metadata.is_dir() || metadata.file_type().is_symlink() {
                    return Err("Bench 原生应用目录不是安全的普通目录。".into());
                }
            }
            Err(_) => return Err("无法安全检查 Bench 原生应用目录。".into()),
        }
    }
    Ok(managed_dir)
}

#[cfg(target_os = "macos")]
fn with_verified_catalog<T>(consume: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    if std::env::consts::ARCH != "aarch64" {
        return Err("这两款预编译应用目前只支持 Apple Silicon Mac。".into());
    }
    let raw = crate::extension_host::center::local_bytes().map_err(|e| e.message)?;
    let work_dir = extractor::make_work_dir("native-artifact")?;
    let result = (|| {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let archive = work_dir.join("apps.zip");
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&archive)
            .and_then(|mut f| f.write_all(&raw))
            .map_err(|_| "无法暂存本机应用包。".to_owned())?;
        let extraction_dir = work_dir.join("extracted");
        extract_catalog(&archive, &extraction_dir)?;
        for spec in &NATIVE_APPS {
            verify_native_bundle(&extraction_dir.join(spec.bundle_name), spec)?;
        }
        consume(&extraction_dir)
    })();
    extractor::cleanup_work_dir(&work_dir);
    result
}

/// Explicit, host-only check. No app is started or moved out of staging.
pub fn check_versions() -> crate::error::AppResult<Vec<NativeAppMarketItem>> {
    #[cfg(target_os = "macos")]
    {
        if std::env::consts::ARCH != "aarch64" {
            return Err(crate::error::AppError::unsupported(
                "Apple Silicon required",
            ));
        }
        with_verified_catalog(|dir| {
            Ok(NATIVE_APPS
                .iter()
                .map(|spec| {
                    let mut item = market_item(spec);
                    item.available_version = bundle_version(&dir.join(spec.bundle_name));
                    item.update_available = has_upgrade(
                        item.installed_version.as_deref(),
                        item.available_version.as_deref(),
                    );
                    item
                })
                .collect())
        })
        .map_err(|error| crate::error::AppError::new("NATIVE_APP_CHECK_FAILED", error))
    }
    #[cfg(not(target_os = "macos"))]
    Err(crate::error::AppError::unsupported("macOS required"))
}

#[cfg(target_os = "macos")]
fn install_macos(id: &str) -> Result<String, String> {
    let spec = app_spec(id).ok_or_else(|| "未登记的原生工具箱应用".to_string())?;
    with_verified_catalog(|dir| {
        let app_bundle = dir.join(spec.bundle_name);
        let applications = ensure_managed_apps_dir()?;
        let target = applications.join(spec.bundle_name);
        match std::fs::symlink_metadata(&target) {
            Ok(_) => {
                return Err(format!(
                    "{} 的 Bench 安装位置已被占用；为避免覆盖，已停止安装。",
                    spec.display_name
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("无法安全检查目标应用路径；已停止安装。".into()),
        }
        std::fs::rename(&app_bundle, &target)
            .map_err(|_| "无法将应用安全移动到 Bench 原生应用目录。".to_string())?;
        Ok(format!(
            "{} 已从本机加密包安装至 {}（ad-hoc 签名）。若 macOS 拦截，请在系统设置中手动确认。",
            spec.display_name,
            target.display()
        ))
    })
}

#[cfg(target_os = "macos")]
fn unique_trash_destination(trash_dir: &Path, bundle_name: &str) -> Result<PathBuf, String> {
    let original = trash_dir.join(bundle_name);
    if std::fs::symlink_metadata(&original).is_err() {
        return Ok(original);
    }
    let stem = bundle_name
        .strip_suffix(".app")
        .ok_or_else(|| "原生应用包名称无效。".to_string())?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let process_id = std::process::id();
    for suffix in 0..1000_u16 {
        let candidate = trash_dir.join(format!("{stem} (Bench {process_id}-{nonce}-{suffix}).app"));
        if std::fs::symlink_metadata(&candidate)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
        {
            return Ok(candidate);
        }
    }
    Err("无法为卸载的应用找到安全的废纸篓名称。".into())
}

#[cfg(target_os = "macos")]
fn uninstall_macos(id: &str) -> Result<String, String> {
    let spec = app_spec(id).ok_or_else(|| "未登记的原生工具箱应用。".to_string())?;
    let home = dirs::home_dir().ok_or("无法定位当前用户目录")?;
    let target = managed_bundle_path(spec)?;
    let metadata = std::fs::symlink_metadata(&target)
        .map_err(|_| "Bench 管理的原生应用不存在。".to_string())?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || read_bundle_identifier(&target).as_deref() != Some(spec.bundle_id)
    {
        return Err("应用身份与 Bench 原生应用目录不匹配；为保护其他文件，已停止卸载。".into());
    }

    let trash_dir = home.join(".Trash");
    match std::fs::symlink_metadata(&trash_dir) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
        Ok(_) => return Err("废纸篓目录不安全；已停止卸载。".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir(&trash_dir).map_err(|_| "无法访问用户废纸篓。".to_string())?;
        }
        Err(_) => return Err("无法安全检查用户废纸篓。".into()),
    }
    let destination = unique_trash_destination(&trash_dir, spec.bundle_name)?;
    std::fs::rename(&target, &destination)
        .map_err(|_| "无法将应用移入废纸篓；应用和数据均已保留。".to_string())?;
    Ok(format!(
        "{} 已移入废纸篓；应用数据未删除。",
        spec.display_name
    ))
}

#[cfg(target_os = "macos")]
fn open_macos(id: &str) -> Result<String, String> {
    let spec = app_spec(id).ok_or_else(|| "未登记的原生工具箱应用。".to_string())?;
    let target = managed_bundle_path(spec)?;
    let metadata = std::fs::symlink_metadata(&target)
        .map_err(|_| "Bench 管理的原生应用不存在。".to_string())?;
    if !metadata.is_dir()
        || metadata.file_type().is_symlink()
        || read_bundle_identifier(&target).as_deref() != Some(spec.bundle_id)
    {
        return Err("应用身份与 Bench 原生应用目录不匹配；已停止启动。".into());
    }
    let status = Command::new("open")
        .arg(&target)
        .status()
        .map_err(|_| "无法启动原生应用。".to_string())?;
    if !status.success() {
        return Err("macOS 未能启动原生应用。".into());
    }
    Ok(format!("{} 已启动。", spec.display_name))
}

pub fn uninstall(id: &str) -> OperationResult {
    #[cfg(target_os = "macos")]
    let result = uninstall_macos(id);
    #[cfg(not(target_os = "macos"))]
    let result: Result<String, String> = {
        let _ = id;
        Err("Bench 原生工具箱目前仅支持 macOS。".into())
    };
    result_to_operation_result(result, "NATIVE_TOOL_UNINSTALL_FAILED")
}

pub fn open(id: &str) -> OperationResult {
    #[cfg(target_os = "macos")]
    let result = open_macos(id);
    #[cfg(not(target_os = "macos"))]
    let result: Result<String, String> = {
        let _ = id;
        Err("Bench 原生工具箱目前仅支持 macOS。".into())
    };
    result_to_operation_result(result, "NATIVE_TOOL_OPEN_FAILED")
}

fn result_to_operation_result(result: Result<String, String>, error_code: &str) -> OperationResult {
    match result {
        Ok(message) => operation_result(true, message, Some(0), None, false),
        Err(message) => operation_result(false, message, None, Some(error_code.into()), false),
    }
}

pub fn install(id: &str) -> OperationResult {
    #[cfg(target_os = "macos")]
    let result = install_macos(id);
    #[cfg(not(target_os = "macos"))]
    let result: Result<String, String> = {
        let _ = id;
        Err("Bench 原生工具箱目前仅支持 macOS。".into())
    };

    result_to_operation_result(result, "NATIVE_TOOL_INSTALL_FAILED")
}

/// Serialize install/open/uninstall operations for one catalog ID.
pub fn run_market_operation(
    id: &str,
    operation: fn(&str) -> OperationResult,
    state: &super::state::AppManagerState,
) -> OperationResult {
    let operation_key = format!("bench-native-app:{id}");
    let Some(_guard) = state.try_lock_operation(&operation_key) else {
        return super::locked_operation_result();
    };
    operation(id)
}

#[cfg(test)]
mod market_catalog_tests {
    use super::*;

    #[test]
    fn exposes_only_the_two_fixed_native_app_ids() {
        let mut ids = market_list()
            .into_iter()
            .map(|item| item.id)
            .collect::<Vec<_>>();
        ids.sort();
        assert_eq!(ids, vec!["abb-dev-toolbox", "local-toolbox"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn marks_native_apps_supported_and_excludes_the_managed_directory_from_inventory() {
        let expected_supported = std::env::consts::ARCH == "aarch64";
        assert!(market_list()
            .iter()
            .all(|item| item.supported == expected_supported));
        let managed_dir = managed_apps_dir().expect("home directory");
        assert!(is_managed_apps_dir(&managed_dir));
        assert!(!is_managed_apps_dir(&managed_dir.join("nested")));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn marks_macos_native_apps_unsupported_on_other_platforms() {
        assert!(market_list().iter().all(|item| !item.supported));
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn compares_marketing_versions_without_guessing_missing_or_invalid_values() {
        assert_eq!(has_upgrade(Some("1.9"), Some("1.10.0")), Some(true));
        assert_eq!(
            has_upgrade(Some("1.2.3+ci.4"), Some("1.2.3+ci.8")),
            Some(false)
        );
        assert_eq!(has_upgrade(Some("2.0.0"), Some("2.0.0-rc.1")), Some(false));
        assert_eq!(has_upgrade(Some("2"), Some("1.9.9")), Some(false));
        assert_eq!(has_upgrade(None, Some("1.0")), None);
        assert_eq!(has_upgrade(Some("1.0"), Some("development")), None);
        assert_eq!(has_upgrade(Some("1.0"), None), None);
    }

    #[test]
    fn rejects_unregistered_app_ids() {
        for id in [
            "../../local-toolbox",
            "",
            "file:///apps.zip",
            "./local-toolbox",
        ] {
            assert!(app_spec(id).is_none());
        }
    }

    #[test]
    fn catalog_pins_bundle_ids_and_app_names() {
        let local = app_spec("local-toolbox").unwrap();
        assert_eq!(local.bundle_id, "com.local.dailycheckin.helper");
        assert_eq!(local.bundle_name, "本地工具箱.app");
        let abb = app_spec("abb-dev-toolbox").unwrap();
        assert_eq!(abb.bundle_id, "com.local.devservicemanager");
        assert_eq!(abb.bundle_name, "ABB开发工具箱.app");
    }
}
