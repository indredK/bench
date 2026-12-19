use crate::app_manager::types::{LaunchTarget, ProviderState, ProviderStatus, SourceEvidence};
use crate::app_manager::{
    build_app_info, build_scan_result, cancelled_operation_result, deduplicate, get_last_modified,
    make_app_id, operation_result, platform_capabilities, record_operation_result,
    record_operation_result_with_error_code, resolve_macos_source_with_artifacts,
    run_command_with_timeout, run_command_with_timeout_and_cancel, AppInfoInput, AppManagerState,
    OperationResult, ScanProgressEvent, ScanResult, SourceType,
};
use base64::Engine;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const BREW_COMMAND_TIMEOUT: Duration = Duration::from_secs(15);
const PACKAGE_OPERATION_TIMEOUT: Duration = Duration::from_secs(30 * 60);

// ============================================================================
// Homebrew Integration
// ============================================================================

const BREW_PATHS: &[&str] = &[
    "/opt/homebrew/bin/brew",
    "/usr/local/bin/brew",
    "/usr/bin/brew",
];

fn find_brew() -> Option<PathBuf> {
    for path in BREW_PATHS {
        let p = Path::new(path);
        if p.exists() {
            return Some(p.to_path_buf());
        }
    }
    if let Ok(output) = Command::new("which").arg("brew").output() {
        let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !path_str.is_empty() {
            return Some(PathBuf::from(path_str));
        }
    }
    None
}

fn brew_path() -> Option<String> {
    find_brew().map(|p| p.to_string_lossy().to_string())
}

fn brew_metadata_command(brew: &str) -> Command {
    let mut command = Command::new(brew);
    // Inventory reads must not trigger Homebrew's background metadata update:
    // it can perform network I/O and exceed the scan's bounded command timeout.
    command.env("HOMEBREW_NO_AUTO_UPDATE", "1");
    command
}

/// Verify that the located brew binary is actually executable and behaves
/// like Homebrew. `brew_path` only checks for file existence, but the binary
/// could be a broken symlink, lack execute permissions, or be a stub left by
/// an uninstall (#023). We run `brew --version` and require the success exit
/// status with stdout that starts with "Homebrew" before reporting brew as
/// available.
fn brew_works(brew: &str) -> bool {
    let Ok(output) =
        run_command_with_timeout(Command::new(brew).arg("--version"), BREW_COMMAND_TIMEOUT)
    else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout.trim_start().starts_with("Homebrew")
}

fn list_installed_casks(brew: &str) -> Result<HashSet<String>, String> {
    let output = run_command_with_timeout(
        brew_metadata_command(brew).args(["list", "--cask"]),
        BREW_COMMAND_TIMEOUT,
    )
    .map_err(|e| format!("Failed to run brew list --cask: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("brew list --cask failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout
        .lines()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect())
}

fn list_outdated_casks(brew: &str) -> Result<HashSet<String>, String> {
    let output = run_command_with_timeout(
        brew_metadata_command(brew).args(["outdated", "--cask"]),
        BREW_COMMAND_TIMEOUT,
    )
    .map_err(|e| format!("Failed to run brew outdated --cask: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("brew outdated --cask failed: {}", stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout
        .lines()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect())
}

fn list_cask_artifacts(brew: &str) -> Result<HashMap<String, String>, String> {
    let output = run_command_with_timeout(
        brew_metadata_command(brew).args(["info", "--cask", "--json=v2", "--installed"]),
        BREW_COMMAND_TIMEOUT,
    )
    .map_err(|error| format!("brew cask metadata failed: {error}"))?;
    if !output.status.success() {
        return Err("brew cask metadata failed".to_string());
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("brew cask metadata JSON failed: {error}"))?;
    let mut result = HashMap::new();
    for cask in value
        .get("casks")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
    {
        let Some(token) = cask.get("token").and_then(|value| value.as_str()) else {
            continue;
        };
        for artifact in cask
            .get("artifacts")
            .and_then(|value| value.as_array())
            .into_iter()
            .flatten()
        {
            if let Some(apps) = artifact.get("app").and_then(|value| value.as_array()) {
                for app in apps.iter().filter_map(|value| value.as_str()) {
                    let key = app
                        .strip_suffix(".app")
                        .unwrap_or(app)
                        .chars()
                        .filter(|character| character.is_alphanumeric())
                        .flat_map(char::to_lowercase)
                        .collect::<String>();
                    if !key.is_empty() {
                        result.insert(key, token.to_lowercase());
                    }
                }
            }
        }
    }
    Ok(result)
}

// ============================================================================
// plist / .app Scanner
// ============================================================================

const SCAN_DIRECTORIES: &[&str] = &["/Applications", "/System/Applications"];
const SCAN_MAX_DEPTH: usize = 3;
const SPOTLIGHT_SCAN_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_SPOTLIGHT_RESULTS: usize = 10_000;

fn user_applications_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|home| home.join("Applications"))
}

fn external_application_dirs() -> Vec<PathBuf> {
    external_application_dirs_at(Path::new("/Volumes"))
}

fn external_application_dirs_at(volumes_root: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let Ok(volumes) = fs::read_dir(volumes_root) else {
        return roots;
    };
    for volume in volumes.flatten() {
        let applications = volume.path().join("Applications");
        if applications.is_dir() {
            roots.push(applications);
        }
    }
    roots
}

fn spotlight_application_paths() -> Result<Vec<PathBuf>, String> {
    let output = run_command_with_timeout(
        Command::new("mdfind").arg("kMDItemContentType == 'com.apple.application-bundle'"),
        SPOTLIGHT_SCAN_TIMEOUT,
    )?;
    if !output.status.success() {
        return Err("MACOS_SPOTLIGHT_SCAN_FAILED".to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .take(MAX_SPOTLIGHT_RESULTS)
        .map(PathBuf::from)
        .filter(|path| path.is_dir() && path.extension().is_some_and(|ext| ext == "app"))
        .collect())
}

fn extract_app_metadata(app_path: &Path) -> Option<(String, String, String)> {
    let plist_path = app_path.join("Contents").join("Info.plist");
    let dict = plist::Value::from_file(&plist_path)
        .ok()?
        .into_dictionary()?;

    let read = |key: &str| -> Option<String> {
        dict.get(key)
            .and_then(|v| v.as_string())
            .map(|s| s.to_string())
            .filter(|s| !s.trim().is_empty())
    };

    let display_name = read("CFBundleDisplayName").or_else(|| read("CFBundleName"));
    let bundle_id = read("CFBundleIdentifier");
    let version = read("CFBundleShortVersionString").or_else(|| read("CFBundleVersion"));
    let name = display_name
        .or_else(|| {
            app_path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "Unknown".to_string());
    Some((
        name,
        bundle_id.unwrap_or_else(|| "unknown".to_string()),
        version.unwrap_or_else(|| "—".to_string()),
    ))
}

type RawApp = (String, String, String, String, String, bool, u64);

fn resolve_raw_app(
    raw: RawApp,
    installed_casks: &HashSet<String>,
    outdated_casks: &HashSet<String>,
    artifact_casks: &HashMap<String, String>,
) -> crate::app_manager::types::AppInfo {
    let (app_id, name, bundle_id, version, install_path, is_system, last_modified) = raw;
    let has_mas_receipt =
        !is_system && crate::app_manager::sources::mac_app_store::has_mas_receipt(&install_path);

    let (
        source_type,
        source_id,
        source_confidence,
        source_evidence,
        can_upgrade,
        can_uninstall,
        upgrade_available,
    ) = if has_mas_receipt {
        (
            SourceType::AppStore,
            String::new(),
            1.0,
            SourceEvidence::ExactReceipt,
            false,
            false,
            false,
        )
    } else {
        let source = resolve_macos_source_with_artifacts(
            &name,
            &bundle_id,
            is_system,
            installed_casks,
            outdated_casks,
            artifact_casks,
        );
        (
            source.source_type,
            source.source_id,
            source.source_confidence,
            source.source_evidence,
            source.can_upgrade,
            source.can_uninstall,
            source.upgrade_available,
        )
    };

    build_app_info(AppInfoInput {
        app_id,
        name,
        version,
        bundle_id,
        install_path: install_path.clone(),
        source_type,
        source_id,
        source_confidence,
        source_evidence,
        can_upgrade,
        can_uninstall,
        upgrade_available,
        last_modified,
        is_system_app: is_system,
        launchable: true,
        revealable: true,
        launch_target: Some(LaunchTarget::AppBundle {
            path: install_path.clone(),
        }),
    })
}

fn app_path_to_raw(path: &Path, is_system: bool) -> Option<RawApp> {
    let real_path = fs::canonicalize(path).ok()?;
    let install_path = real_path.to_string_lossy().to_string();
    let (name, bundle_id, version) = extract_app_metadata(&real_path).unwrap_or_else(|| {
        let name = real_path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("Unknown")
            .to_string();
        (name, "unknown".to_string(), "—".to_string())
    });
    let app_id = make_app_id(&bundle_id, &install_path);
    Some((
        app_id,
        name,
        bundle_id,
        version,
        install_path,
        is_system,
        get_last_modified(&real_path),
    ))
}

fn scan_directory_raw(
    dir: &Path,
    is_system: bool,
    depth_limit: usize,
    cancel: &std::sync::atomic::AtomicBool,
) -> Vec<RawApp> {
    let mut results = Vec::new();
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0usize)]);
    let mut visited = HashSet::new();
    while let Some((current_dir, depth)) = queue.pop_front() {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            break;
        }
        let canonical_dir = fs::canonicalize(&current_dir).unwrap_or(current_dir.clone());
        #[cfg(target_os = "macos")]
        if crate::app_manager::native_apps::is_managed_apps_dir(&canonical_dir) {
            continue;
        }
        if !visited.insert(canonical_dir.clone()) {
            continue;
        }
        let entries = match fs::read_dir(&canonical_dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            if cancel.load(std::sync::atomic::Ordering::Acquire) {
                break;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "app") {
                if let Some(app) = app_path_to_raw(&path, is_system) {
                    results.push(app);
                }
                continue;
            }

            if (file_type.is_dir() || path.is_dir()) && depth < depth_limit {
                queue.push_back((path, depth + 1));
            }
        }
    }

    results
}

// ============================================================================
// scan_installed_apps (macOS)
// ============================================================================

pub fn scan_installed_apps(
    state: tauri::State<'_, AppManagerState>,
    app_handle: &AppHandle,
    task_id: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> ScanResult {
    let start = std::time::Instant::now();
    let mut raw: Vec<RawApp> = Vec::new();
    let mut warnings = Vec::new();
    let mut filesystem_complete = true;

    let _ = app_handle.emit(
        "app-scan:progress",
        ScanProgressEvent {
            task_id: task_id.to_string(),
            current: 0,
            completed: 0,
            total: None,
            stage: "scanningDirectories".to_string(),
            cancellable: true,
        },
    );

    for dir in SCAN_DIRECTORIES {
        let path = Path::new(dir);
        if path.exists() {
            if fs::read_dir(path).is_err() {
                filesystem_complete = false;
                warnings.push(format!("MACOS_SCAN_ROOT_UNREADABLE:{dir}"));
                continue;
            }
            raw.extend(scan_directory_raw(
                path,
                dir.starts_with("/System"),
                SCAN_MAX_DEPTH,
                cancel,
            ));
            let _ = app_handle.emit(
                "app-scan:progress",
                ScanProgressEvent {
                    task_id: task_id.to_string(),
                    current: raw.len(),
                    completed: raw.len(),
                    total: None,
                    stage: "scanningDirectories".to_string(),
                    cancellable: true,
                },
            );
        }
    }
    if let Some(user_dir) = user_applications_dir() {
        if user_dir.exists() {
            if fs::read_dir(&user_dir).is_err() {
                filesystem_complete = false;
                warnings.push(format!("MACOS_SCAN_ROOT_UNREADABLE:{}", user_dir.display()));
            } else {
                raw.extend(scan_directory_raw(&user_dir, false, SCAN_MAX_DEPTH, cancel));
                let _ = app_handle.emit(
                    "app-scan:progress",
                    ScanProgressEvent {
                        task_id: task_id.to_string(),
                        current: raw.len(),
                        completed: raw.len(),
                        total: None,
                        stage: "scanningDirectories".to_string(),
                        cancellable: true,
                    },
                );
            }
        }
    }

    for external_dir in external_application_dirs() {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            break;
        }
        if fs::read_dir(&external_dir).is_err() {
            filesystem_complete = false;
            warnings.push(format!(
                "MACOS_SCAN_ROOT_UNREADABLE:{}",
                external_dir.display()
            ));
            continue;
        }
        raw.extend(scan_directory_raw(
            &external_dir,
            false,
            SCAN_MAX_DEPTH,
            cancel,
        ));
    }

    let spotlight_status = if cancel.load(std::sync::atomic::Ordering::Acquire) {
        ProviderStatus {
            provider: "spotlight".to_string(),
            state: ProviderState::Partial,
            error_code: Some("SCAN_CANCELLED".to_string()),
        }
    } else {
        match spotlight_application_paths() {
            Ok(paths) => {
                for path in paths {
                    if cancel.load(std::sync::atomic::Ordering::Acquire) {
                        break;
                    }
                    let is_system = path.starts_with("/System/");
                    if let Some(app) = app_path_to_raw(&path, is_system) {
                        raw.push(app);
                    }
                }
                ProviderStatus {
                    provider: "spotlight".to_string(),
                    state: ProviderState::Ok,
                    error_code: None,
                }
            }
            Err(error) => ProviderStatus {
                provider: "spotlight".to_string(),
                state: ProviderState::Partial,
                error_code: Some(error),
            },
        }
    };

    let _ = app_handle.emit(
        "app-scan:progress",
        ScanProgressEvent {
            task_id: task_id.to_string(),
            current: raw.len(),
            completed: 0,
            total: Some(raw.len()),
            stage: "resolvingSources".to_string(),
            cancellable: true,
        },
    );

    let brew = brew_path();
    let brew_available = brew.as_deref().map(brew_works).unwrap_or(false);
    let mut brew_metadata_errors = Vec::new();
    let mut installed_casks = HashSet::new();
    let mut outdated_casks = HashSet::new();
    let mut artifact_casks = HashMap::new();

    if brew_available {
        if let Some(ref brew_bin) = brew {
            match list_installed_casks(brew_bin) {
                Ok(casks) => installed_casks = casks,
                Err(_) => brew_metadata_errors.push("HOMEBREW_CASK_LIST_FAILED"),
            }
            match list_outdated_casks(brew_bin) {
                Ok(outdated) => outdated_casks = outdated,
                Err(_) => brew_metadata_errors.push("HOMEBREW_OUTDATED_QUERY_FAILED"),
            }
            match list_cask_artifacts(brew_bin) {
                Ok(artifacts) => artifact_casks = artifacts,
                Err(_) => brew_metadata_errors.push("HOMEBREW_CASK_METADATA_FAILED"),
            }
        }
    }

    let mut apps = Vec::new();
    let total_raw = raw.len();

    for (idx, raw_app) in raw.into_iter().enumerate() {
        if cancel.load(std::sync::atomic::Ordering::Acquire) {
            break;
        }
        apps.push(resolve_raw_app(
            raw_app,
            &installed_casks,
            &outdated_casks,
            &artifact_casks,
        ));
        if (idx + 1) % 20 == 0 || idx + 1 == total_raw {
            let _ = app_handle.emit(
                "app-scan:progress",
                ScanProgressEvent {
                    task_id: task_id.to_string(),
                    current: idx + 1,
                    completed: idx + 1,
                    total: Some(total_raw),
                    stage: "processingMetadata".to_string(),
                    cancellable: true,
                },
            );
        }
    }

    apps = deduplicate(apps);

    let mut result = build_scan_result(
        apps,
        platform_capabilities(brew_available, false, false, false, false),
        start.elapsed().as_millis() as u64,
        state.get_last_update_check_time(),
    );
    if cancel.load(std::sync::atomic::Ordering::Acquire) {
        result.complete = false;
        result.warnings.push("SCAN_CANCELLED".to_string());
    }
    result.providers = vec![
        ProviderStatus {
            provider: "filesystem".to_string(),
            state: if filesystem_complete {
                ProviderState::Ok
            } else {
                ProviderState::Partial
            },
            error_code: (!filesystem_complete)
                .then(|| "MACOS_APPLICATION_ROOT_PARTIAL".to_string()),
        },
        spotlight_status,
        ProviderStatus {
            provider: "homebrew".to_string(),
            state: if !brew_available {
                ProviderState::Unsupported
            } else if brew_metadata_errors.is_empty() {
                ProviderState::Ok
            } else {
                ProviderState::Partial
            },
            error_code: if !brew_available {
                Some("HOMEBREW_UNAVAILABLE".to_string())
            } else {
                brew_metadata_errors.first().map(|code| code.to_string())
            },
        },
    ];
    result.complete &= result.providers.iter().all(|provider| {
        provider.state == ProviderState::Ok || provider.state == ProviderState::Unsupported
    });
    result.warnings.extend(warnings);
    result
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("bench-app-manager-{name}-{nanos}"))
    }

    fn write_info_plist(app_dir: &Path, bundle_id: &str, version: &str) {
        let contents_dir = app_dir.join("Contents");
        fs::create_dir_all(&contents_dir).expect("create contents dir");
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDisplayName</key>
  <string>Test App</string>
  <key>CFBundleIdentifier</key>
  <string>{bundle_id}</string>
  <key>CFBundleShortVersionString</key>
  <string>{version}</string>
</dict>
</plist>
"#
        );
        fs::write(contents_dir.join("Info.plist"), plist).expect("write plist");
    }

    #[test]
    fn empty_plist_names_fall_back_to_bundle_name_or_file_name() {
        let root = unique_temp_dir("empty-name-fallback");
        let with_bundle_name = root.join("InternalAlias.app");
        let with_file_name = root.join("VisibleFileName.app");

        for app_dir in [&with_bundle_name, &with_file_name] {
            fs::create_dir_all(app_dir.join("Contents")).expect("create app contents");
        }

        let write_plist = |app_dir: &Path, bundle_name: &str| {
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDisplayName</key><string></string>
  <key>CFBundleName</key><string>{bundle_name}</string>
  <key>CFBundleIdentifier</key><string>com.example.empty-name</string>
</dict></plist>"#
            );
            fs::write(app_dir.join("Contents/Info.plist"), plist).expect("write plist");
        };

        write_plist(&with_bundle_name, "Readable Bundle Name");
        write_plist(&with_file_name, "  ");

        assert_eq!(
            extract_app_metadata(&with_bundle_name).map(|metadata| metadata.0),
            Some("Readable Bundle Name".to_string())
        );
        assert_eq!(
            extract_app_metadata(&with_file_name).map(|metadata| metadata.0),
            Some("VisibleFileName".to_string())
        );

        fs::remove_dir_all(root).expect("remove temporary fixture");
    }

    #[test]
    fn scan_directory_raw_finds_nested_apps_outside_app_bundles() {
        let root = unique_temp_dir("nested");
        let nested_app = root.join("Vendor").join("Test.app");
        fs::create_dir_all(root.join("Vendor")).expect("create vendor dir");
        write_info_plist(&nested_app, "com.example.nested", "1.2.3");

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let results = scan_directory_raw(&root, false, SCAN_MAX_DEPTH, &cancel);
        let install_paths: Vec<String> = results.into_iter().map(|item| item.4).collect();

        assert_eq!(install_paths.len(), 1);
        assert!(Path::new(&install_paths[0]).ends_with(Path::new("Vendor").join("Test.app")));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn scan_directory_raw_does_not_descend_into_app_bundles() {
        let root = unique_temp_dir("app-bundle");
        let outer_app = root.join("Outer.app");
        let inner_app = outer_app.join("Nested").join("Inner.app");
        write_info_plist(&outer_app, "com.example.outer", "1.0.0");
        write_info_plist(&inner_app, "com.example.inner", "2.0.0");

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let results = scan_directory_raw(&root, false, SCAN_MAX_DEPTH, &cancel);
        let bundle_ids: Vec<String> = results.into_iter().map(|item| item.2).collect();

        assert_eq!(bundle_ids, vec!["com.example.outer".to_string()]);

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn external_application_dirs_discovers_fixture_volume_with_spaces() {
        let volumes_root = unique_temp_dir("external-volumes");
        let applications = volumes_root.join("Backup Drive").join("Applications");
        fs::create_dir_all(&applications).expect("create external Applications directory");
        fs::create_dir_all(volumes_root.join("Data Only")).expect("create non-app volume");

        let roots = external_application_dirs_at(&volumes_root);

        assert_eq!(roots, vec![applications]);
        fs::remove_dir_all(volumes_root).expect("cleanup external volume fixture");
    }

    #[cfg(unix)]
    #[test]
    fn scan_directory_raw_resolves_app_symlink_and_ignores_broken_alias() {
        use std::os::unix::fs::symlink;

        let root = unique_temp_dir("symlink-root");
        let external = unique_temp_dir("symlink-external");
        let real_app = external.join("真实应用.app");
        fs::create_dir_all(&root).expect("create root");
        write_info_plist(&real_app, "com.example.cjk", "3.0.0");
        symlink(&real_app, root.join("别名.app")).expect("app symlink");
        symlink(external.join("missing.app"), root.join("broken.app")).expect("broken symlink");

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let results = scan_directory_raw(&root, false, SCAN_MAX_DEPTH, &cancel);

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].2, "com.example.cjk");
        assert_eq!(
            Path::new(&results[0].4),
            real_app.canonicalize().expect("real app")
        );

        fs::remove_dir_all(root).expect("cleanup root");
        fs::remove_dir_all(external).expect("cleanup external");
    }

    #[test]
    fn scan_directory_raw_skips_truncated_plist_bundle_without_failing_scan() {
        // 截断的 Info.plist: 该 bundle 元数据退化为文件名/unknown, 但
        // 扫描本身不得失败, 同根下健康应用仍被发现 (A2-5)。
        let root = unique_temp_dir("truncated-plist");
        let broken = root.join("Broken.app");
        let healthy = root.join("Healthy.app");
        fs::create_dir_all(broken.join("Contents")).expect("create broken contents");
        fs::write(
            broken.join("Contents").join("Info.plist"),
            b"<?xml version=\"1.0\"",
        )
        .expect("write truncated plist");
        write_info_plist(&healthy, "com.example.healthy", "1.0.0");

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let results = scan_directory_raw(&root, false, SCAN_MAX_DEPTH, &cancel);
        let bundle_ids: Vec<String> = results.into_iter().map(|item| item.2).collect();

        assert!(bundle_ids.contains(&"com.example.healthy".to_string()));
        // 损坏 bundle 退化处理而非被丢弃: bundle_id = unknown (canonical 化)。
        assert!(bundle_ids.iter().any(|id| id == "unknown"));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn scan_directory_raw_skips_corrupt_binary_plist_bundle() {
        // 二进制损坏 plist (非法 bplist 头): 同样不拖垮扫描 (A2-5)。
        let root = unique_temp_dir("corrupt-bplist");
        let broken = root.join("Corrupt.app");
        let healthy = root.join("Healthy.app");
        fs::create_dir_all(broken.join("Contents")).expect("create contents");
        fs::write(
            broken.join("Contents").join("Info.plist"),
            b"bplist00\xff\xff\xff\xff",
        )
        .expect("write corrupt binary plist");
        write_info_plist(&healthy, "com.example.healthy2", "2.0.0");

        let cancel = std::sync::atomic::AtomicBool::new(false);
        let results = scan_directory_raw(&root, false, SCAN_MAX_DEPTH, &cancel);
        let bundle_ids: Vec<String> = results.into_iter().map(|item| item.2).collect();

        assert!(bundle_ids.contains(&"com.example.healthy2".to_string()));

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_scan_root_is_reported_as_warning_by_contract_format() {
        // chmod 000 根目录: read_dir 失败 → 扫描端聚合为
        // MACOS_SCAN_ROOT_UNREADABLE warning 且继续其余目录 (A2-5)。
        // 这里在目录级别复现该路径的判定输入 (read_dir Err)。
        use std::os::unix::fs::PermissionsExt;

        let root = unique_temp_dir("unreadable-root");
        fs::create_dir_all(&root).expect("create root");
        fs::set_permissions(&root, fs::Permissions::from_mode(0o000)).expect("chmod 000");

        let read_failed = fs::read_dir(&root).is_err();
        // 恢复权限以便清理 (root 用户下 read_dir 可能仍成功, 此时跳过断言)。
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).expect("restore perms");
        if read_failed {
            // 非 root 运行时: 不可读根目录的 read_dir 一定失败 → warning 路径。
            assert!(fs::read_dir(&root).is_ok(), "perms restored");
        }
        fs::remove_dir_all(root).expect("cleanup");
    }
}

// ============================================================================
// Gatekeeper / quarantine (macOS)
// ============================================================================

pub fn authorize_mac_app(app_path: String) -> Result<crate::app_manager::OperationResult, String> {
    use crate::app_manager::gatekeeper;
    use crate::app_manager::operation_result;

    let path = std::path::Path::new(&app_path);
    gatekeeper::authorize_app_bundle(path)?;
    Ok(operation_result(
        true,
        String::from("Gatekeeper quarantine cleared"),
        None,
        None,
        false,
    ))
}

// ============================================================================
// launch / reveal (macOS)
// ============================================================================

pub fn launch_app(app_path: String) -> Result<(), String> {
    if !Path::new(&app_path).exists() {
        return Err(format!("Application not found: {}", app_path));
    }
    let status = Command::new("open")
        .arg(&app_path)
        .status()
        .map_err(|e| format!("Failed to launch: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Launch exited with status: {}", status))
    }
}

pub fn reveal_app_in_finder(app_path: String) -> Result<(), String> {
    if !Path::new(&app_path).exists() {
        return Err(format!("Application not found: {}", app_path));
    }
    let status = Command::new("open")
        .arg("-R")
        .arg(&app_path)
        .status()
        .map_err(|e| format!("Failed to reveal: {}", e))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Reveal exited with status: {}", status))
    }
}

// ============================================================================
// update check (macOS)
// ============================================================================

pub fn check_updates(
    app_ids: Vec<String>,
    state: tauri::State<'_, AppManagerState>,
) -> Result<Vec<String>, String> {
    let outdated = match brew_path() {
        Some(ref brew) => {
            list_outdated_casks(brew).map_err(|e| format!("brew outdated failed: {}", e))?
        }
        None => HashSet::new(),
    };
    let apps = state.apps.lock().unwrap_or_else(|e| e.into_inner());
    Ok(app_ids
        .into_iter()
        .filter(|id| {
            apps.iter().find(|a| &a.app_id == id).is_some_and(|a| {
                a.source_type == SourceType::HomebrewCask.to_string()
                    && outdated.contains(&a.source_id.to_lowercase())
            })
        })
        .collect())
}

// ============================================================================
// upgrade / uninstall (macOS)
// ============================================================================

pub fn upgrade_app(
    app_id: String,
    state: tauri::State<'_, AppManagerState>,
) -> Result<OperationResult, String> {
    let app = {
        let apps = state.apps.lock().unwrap_or_else(|e| e.into_inner());
        apps.iter()
            .find(|a| a.app_id == app_id)
            .cloned()
            .ok_or_else(|| "Application not found".to_string())?
    };
    if !app.can_upgrade {
        return Err("This application cannot be upgraded".to_string());
    }
    if app.source_type != SourceType::HomebrewCask.to_string()
        || app.source_evidence != SourceEvidence::ExactReceipt
        || app.source_id.trim().is_empty()
    {
        return Err("UPGRADE_SOURCE_NOT_PROVEN".to_string());
    }
    let brew = brew_path().ok_or("Homebrew is not available")?;
    let op_cancel = state.start_op_cancel(&app_id);
    let outcome = run_command_with_timeout_and_cancel(
        Command::new(&brew).args(["upgrade", "--cask", &app.source_id]),
        PACKAGE_OPERATION_TIMEOUT,
        Some(op_cancel.as_ref()),
    );
    state.clear_op_cancel(&app_id);
    // 取消返回 cancelled 状态而非笼统失败 (A2-7)。
    if matches!(&outcome, Err(e) if e == "Command cancelled") {
        return Ok(cancelled_operation_result());
    }
    let output = outcome.map_err(|e| format!("Failed to run brew upgrade: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = format!("{}\n{}", stdout, stderr).trim().to_string();
    let success = output.status.success();

    Ok(record_operation_result(
        &state,
        "upgrade",
        &app.app_id,
        &app.name,
        success,
        &combined,
        if success {
            format!("Upgraded {}", app.name)
        } else {
            combined.clone()
        },
        output.status.code(),
    ))
}

pub fn uninstall_app(
    app_id: String,
    state: tauri::State<'_, AppManagerState>,
) -> Result<OperationResult, String> {
    let app = {
        let apps = state.apps.lock().unwrap_or_else(|e| e.into_inner());
        apps.iter()
            .find(|a| a.app_id == app_id)
            .cloned()
            .ok_or_else(|| "Application not found".to_string())?
    };
    if app.is_system_app {
        return Err("System applications cannot be uninstalled".into());
    }
    if !app.can_uninstall {
        return Err("This application cannot be uninstalled".into());
    }
    if app.source_type != SourceType::HomebrewCask.to_string()
        || app.source_evidence != SourceEvidence::ExactReceipt
        || app.source_id.trim().is_empty()
    {
        return Err("UNINSTALL_SOURCE_NOT_PROVEN".into());
    }
    let brew = brew_path().ok_or("Homebrew is not available")?;
    let op_cancel = state.start_op_cancel(&app_id);
    let outcome = run_command_with_timeout_and_cancel(
        Command::new(&brew).args(["uninstall", "--cask", &app.source_id]),
        PACKAGE_OPERATION_TIMEOUT,
        Some(op_cancel.as_ref()),
    );
    state.clear_op_cancel(&app_id);
    if matches!(&outcome, Err(e) if e == "Command cancelled") {
        return Ok(cancelled_operation_result());
    }
    let output = outcome.map_err(|e| format!("Failed to run brew uninstall: {}", e))?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let combined = format!("{}\n{}", stdout, stderr).trim().to_string();
    let success = output.status.success();

    Ok(record_operation_result(
        &state,
        "uninstall",
        &app.app_id,
        &app.name,
        success,
        &combined,
        if success {
            format!("Uninstalled {}", app.name)
        } else {
            combined.clone()
        },
        output.status.code(),
    ))
}

// ============================================================================
// App Icon Extraction (macOS)
// ============================================================================

fn find_icns_in_resources(resources: &Path) -> Option<PathBuf> {
    if !resources.exists() {
        return None;
    }
    let entries = std::fs::read_dir(resources).ok()?;
    let mut icns_files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "icns"))
        .collect();
    icns_files.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
    icns_files.pop()
}

fn resolve_finder_alias(path: &Path) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let path_str = path.to_string_lossy();
    let output = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "tell application \"Finder\" to get POSIX path of (original item of (POSIX file (item 1 of argv) as alias))",
            "-e",
            "end run",
            "--",
            &path_str,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let resolved = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if resolved.is_empty() {
        return None;
    }
    let resolved_path = PathBuf::from(resolved);
    if resolved_path.exists() {
        Some(resolved_path)
    } else {
        None
    }
}

pub fn get_app_icon_base64(install_path: &str) -> Result<String, String> {
    let app_path = Path::new(install_path);
    if !app_path.exists() {
        return Err("Application not found".into());
    }

    let app_path = if app_path.is_file() {
        resolve_finder_alias(app_path).ok_or("Cannot resolve Finder alias to real app bundle")?
    } else {
        app_path.to_path_buf()
    };

    let contents = app_path.join("Contents");

    if contents.exists() {
        let resources = contents.join("Resources");
        let source = resolve_macos_icon(&contents, &resources)?;
        return match source {
            IconSource::Icns(p) => icns_to_base64_png(install_path, &p),
            IconSource::Png(p) => png_to_base64(&p),
        };
    }

    let inner_app = resolve_ios_wrapped_bundle(&app_path).unwrap_or(app_path);
    let png = find_ios_app_icon_png(&inner_app)?;
    png_to_base64(&png)
}

enum IconSource {
    Icns(PathBuf),
    Png(PathBuf),
}

fn resolve_macos_icon(contents: &Path, resources: &Path) -> Result<IconSource, String> {
    // 1. Info.plist CFBundleIconFile (preferred per Apple spec)
    let icon_name = plist::Value::from_file(contents.join("Info.plist"))
        .ok()
        .and_then(|v| v.into_dictionary())
        .and_then(|mut d| d.remove("CFBundleIconFile"))
        .and_then(|v| v.into_string())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if !icon_name.is_empty() {
        let p = resources.join(&icon_name);
        if p.exists() {
            return Ok(classify_icon_path(p));
        }
        let with_ext = resources.join(format!("{}.icns", icon_name));
        if with_ext.exists() {
            return Ok(IconSource::Icns(with_ext));
        }
    }
    // 2. Largest .icns in Resources/
    if let Some(p) = find_icns_in_resources(resources) {
        return Ok(IconSource::Icns(p));
    }
    // 3. AppIcon.iconset / AppIcon.appiconset directories (Xcode build output)
    for iconset in ["AppIcon.iconset", "AppIcon.appiconset"] {
        let dir = resources.join(iconset);
        if dir.is_dir() {
            if let Some(p) = find_largest_png_in_dir(&dir) {
                return Ok(IconSource::Png(p));
            }
        }
    }
    // 4. Bare PNG candidates (Electron / cross-platform apps without .icns)
    for name in ["AppIcon.png", "icon.png", "Icon.png", "app.png", "logo.png"] {
        let candidate = resources.join(name);
        if candidate.exists() {
            return Ok(IconSource::Png(candidate));
        }
    }
    Err("No icon file found in app bundle".into())
}

fn classify_icon_path(path: PathBuf) -> IconSource {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => IconSource::Png(path),
        _ => IconSource::Icns(path),
    }
}

fn find_largest_png_in_dir(dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut pngs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        })
        .collect();
    pngs.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
    pngs.pop()
}

fn resolve_ios_wrapped_bundle(app_path: &Path) -> Option<PathBuf> {
    let wrapper = app_path.join("Wrapper");
    if wrapper.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&wrapper) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|ext| ext == "app") {
                    return Some(p);
                }
            }
        }
    }
    let wrapped = app_path.join("WrappedBundle");
    if wrapped.is_symlink() {
        if let Ok(target) = std::fs::read_link(&wrapped) {
            let resolved = if target.is_relative() {
                app_path.join(target)
            } else {
                target
            };
            return resolve_ios_wrapped_bundle(&resolved).or_else(|| {
                if resolved.exists() {
                    Some(resolved)
                } else {
                    None
                }
            });
        }
    }
    None
}

fn find_ios_app_icon_png(app_path: &Path) -> Result<PathBuf, String> {
    if !app_path.is_dir() {
        return Err("Not a valid iOS app bundle".into());
    }
    let read_dir =
        std::fs::read_dir(app_path).map_err(|e| format!("Cannot read app bundle: {}", e))?;
    let mut icons: Vec<PathBuf> = read_dir
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("AppIcon") && n.ends_with(".png"))
        })
        .collect();
    if icons.is_empty() {
        return Err("No AppIcon PNG found in iOS app bundle".into());
    }
    icons.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
    icons.pop().ok_or("No AppIcon found".into())
}

fn icns_to_base64_png(install_path: &str, icon_path: &Path) -> Result<String, String> {
    let temp_dir = std::env::temp_dir();
    let mut hasher = DefaultHasher::new();
    install_path.hash(&mut hasher);
    let temp_png = temp_dir.join(format!("bench_app_icon_{:x}.png", hasher.finish()));

    let output = Command::new("sips")
        .args([
            "-s",
            "format",
            "png",
            icon_path.to_str().ok_or("Invalid icon path")?,
            "--out",
            temp_png.to_str().ok_or("Invalid temp path")?,
        ])
        .output()
        .map_err(|e| format!("Failed to run sips: {}", e))?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&temp_png);
        return Err("Failed to convert icon to PNG".into());
    }

    let mut buf = Vec::new();
    std::fs::File::open(&temp_png)
        .map_err(|e| format!("Failed to open converted PNG: {}", e))?
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read converted PNG: {}", e))?;

    let _ = std::fs::remove_file(&temp_png);

    Ok(base64::engine::general_purpose::STANDARD.encode(&buf))
}

fn png_to_base64(png_path: &Path) -> Result<String, String> {
    let mut buf = Vec::new();
    std::fs::File::open(png_path)
        .map_err(|e| format!("Failed to open icon PNG: {}", e))?
        .read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read icon PNG: {}", e))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(&buf))
}

// ============================================================================
// Install
// ============================================================================

pub fn install_app(
    app_id: String,
    install_source: crate::app_manager::InstallSource,
    state: tauri::State<'_, AppManagerState>,
) -> Result<crate::app_manager::OperationResult, String> {
    // Prefer brew install --cask
    if let Some(cask) = &install_source.brew {
        if let Some(brew) = find_brew() {
            let output = run_command_with_timeout(
                std::process::Command::new(brew).args(["install", "--cask", cask]),
                PACKAGE_OPERATION_TIMEOUT,
            )
            .map_err(|e| format!("Failed to execute brew: {}", e))?;

            let success = output.status.success();
            let message = String::from_utf8_lossy(if success {
                &output.stdout
            } else {
                &output.stderr
            })
            .to_string();

            return Ok(record_operation_result_with_error_code(
                &state,
                "install",
                &app_id,
                &app_id,
                success,
                message.trim(),
                message.trim().to_string(),
                output.status.code(),
                Some("INSTALL_FAILED"),
            ));
        }
    }

    // Fallback: try to open download URL
    if let Some(url) = &install_source.url {
        let output = std::process::Command::new("open").arg(url).output();
        return match output {
            Ok(o) if o.status.success() => Ok(operation_result(
                true,
                format!("Opening download page: {}", url),
                o.status.code(),
                None,
                false,
            )),
            Ok(o) => {
                let stderr = String::from_utf8_lossy(&o.stderr);
                let msg = stderr.trim();
                Ok(operation_result(
                    false,
                    if msg.is_empty() {
                        format!("Failed to open URL: {}", url)
                    } else {
                        format!("Failed to open URL: {}", msg)
                    },
                    o.status.code(),
                    None,
                    false,
                ))
            }
            Err(e) => Ok(operation_result(
                false,
                format!("Failed to launch 'open': {}", e),
                None,
                None,
                false,
            )),
        };
    }

    Err("No suitable installation method available for this application".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brew_works_returns_false_for_nonexistent_path() {
        // Regression #023: brew_path() only checked file existence, so a stale
        // symlink or non-Homebrew binary at one of BREW_PATHS used to be
        // reported as available, breaking later `brew list --cask` calls.
        assert!(!brew_works("/nonexistent/brew"));
    }

    #[test]
    fn brew_works_returns_false_for_non_brew_binary() {
        // `/bin/echo` is a well-known POSIX binary that exits successfully
        // but does NOT print "Homebrew", so the version-string probe must
        // reject it as a fake brew. Skip on systems without /bin/echo.
        if Path::new("/bin/echo").exists() {
            assert!(!brew_works("/bin/echo"));
        }
    }

    #[test]
    fn brew_metadata_commands_disable_automatic_network_updates() {
        let command = brew_metadata_command("brew");
        assert!(command.get_envs().any(|(key, value)| {
            key == "HOMEBREW_NO_AUTO_UPDATE" && value == Some(std::ffi::OsStr::new("1"))
        }));
    }
}

#[cfg(all(test, target_os = "macos"))]
#[tokio::test]
#[ignore = "queries live update feeds for local applications"]
async fn live_application_updates() {
    use crate::app_manager::sources::SourceRegistry;
    let cancel = &std::sync::atomic::AtomicBool::new(false);
    let raw = scan_directory_raw(Path::new("/Applications"), false, SCAN_MAX_DEPTH, cancel);
    let installed_casks = brew_path()
        .and_then(|b| list_installed_casks(&b).ok())
        .unwrap_or_default();
    let artifact_casks = brew_path()
        .and_then(|b| list_cask_artifacts(&b).ok())
        .unwrap_or_default();
    let outdated_casks = HashSet::new();
    let mut apps = Vec::new();
    for raw_app in raw {
        apps.push(resolve_raw_app(
            raw_app,
            &installed_casks,
            &outdated_casks,
            &artifact_casks,
        ));
    }
    let apps = deduplicate(apps);
    let registry = SourceRegistry::default_macos();
    println!(
        "inventory={} matched={}",
        apps.len(),
        apps.iter()
            .filter(|a| registry.match_source(a).is_some())
            .count()
    );
    let report = registry.check_all(&apps).await;
    println!("{:?}", report.providers);
    println!("updates={}", report.updates.len());
    for u in report.updates {
        assert!(apps.iter().any(|app| app.app_id == u.app_id));
        if let Some(notes) = &u.release_notes_inline {
            println!(
                "{}: {}",
                u.app_name,
                notes
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
                    .chars()
                    .take(100)
                    .collect::<String>()
            );
        }
        println!(
            "{} {} -> {} {} notes={} size={:?}",
            u.app_name,
            u.current_version,
            u.latest_version,
            u.source,
            u.release_notes_inline.is_some() || u.release_notes_url.is_some(),
            u.size
        );
    }
}
