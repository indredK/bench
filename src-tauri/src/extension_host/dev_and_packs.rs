//! M4 · Developer Mode / Isolated Hot Reload (4.2) and Bundles / Pack Dependency Solver (4.7).
#![allow(dead_code)] // M4 host primitives consumed by developer panel & pack install workflows.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

// ============================================================================
// 4.2 Developer Mode & Isolated Hot Reload
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DevSession {
    pub plugin_id: String,
    pub dev_source_id: String,
    pub local_dir: PathBuf,
    pub data_dir: PathBuf,
    pub reload_generation: u64,
    pub last_build_unix: i64,
    pub active_commands: Vec<String>,
}

#[derive(Debug, Default)]
pub struct DevModeManager {
    enabled: bool,
    sessions: BTreeMap<String, DevSession>,
}

impl DevModeManager {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            sessions: BTreeMap::new(),
        }
    }

    pub fn load_local_dir(
        &mut self,
        plugin_id: &str,
        local_dir: &Path,
        dev_data_root: &Path,
        acl_commands: Vec<String>,
        now_unix: i64,
    ) -> AppResult<DevSession> {
        if !self.enabled {
            return Err(AppError::new(
                "DEV_MODE_DISABLED",
                "Developer mode is disabled; unsigned local bundles cannot be loaded in release mode.",
            ));
        }
        if !local_dir.is_dir() || !local_dir.join("manifest.json").is_file() {
            return Err(AppError::invalid_input(
                "Selected local directory must contain a valid manifest.json.",
            ));
        }
        let dev_source_id = format!(
            "local-dev:{}",
            &super::records::digest(&local_dir.to_string_lossy())[..16]
        );
        let data_dir = dev_data_root.join(format!("dev-{plugin_id}"));
        let next_gen = self
            .sessions
            .get(plugin_id)
            .map(|s| s.reload_generation + 1)
            .unwrap_or(1);

        // Tear down any prior dev instance sidecar & ACL registration before registering new reload.
        if self.sessions.contains_key(plugin_id) {
            super::acl::revoke_extension_permissions(plugin_id);
            super::sidecar::stop_service_by_id(plugin_id);
        }
        super::acl::register_extension_permissions(plugin_id, &acl_commands);

        let session = DevSession {
            plugin_id: plugin_id.to_owned(),
            dev_source_id,
            local_dir: local_dir.to_path_buf(),
            data_dir,
            reload_generation: next_gen,
            last_build_unix: now_unix,
            active_commands: acl_commands,
        };
        self.sessions.insert(plugin_id.to_owned(), session.clone());
        Ok(session)
    }

    /// Exit dev mode: revokes all temporary dev permissions, stops dev sidecars, and clears sessions.
    pub fn exit_dev_mode(&mut self) -> Vec<String> {
        let ids: Vec<String> = self.sessions.keys().cloned().collect();
        for id in &ids {
            super::acl::revoke_extension_permissions(id);
            super::sidecar::stop_service_by_id(id);
        }
        self.sessions.clear();
        self.enabled = false;
        ids
    }

    pub fn active_session(&self, plugin_id: &str) -> Option<&DevSession> {
        self.sessions.get(plugin_id)
    }
}

// ============================================================================
// 4.7 Bundles / Packs & Cross-Device Manifest Solver
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackMemberRef {
    pub source_id: String,
    pub plugin_id: String,
    pub version_range: String,
    pub supported_platforms: Vec<String>,
    pub required_runtimes: Vec<String>,
    pub requires_device_auth: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackInstallPlan {
    pub to_install: Vec<String>,
    pub skipped_installed: Vec<String>,
    pub unsupported_platform: Vec<String>,
    pub unauthorized_private: Vec<String>,
    pub deduplicated_runtimes: Vec<String>,
}

pub fn solve_pack_plan(
    members: &[PackMemberRef],
    current_platform: &str,
    installed_plugins: &BTreeSet<String>,
    authorized_sources: &BTreeSet<String>,
    installed_runtimes: &BTreeSet<String>,
) -> PackInstallPlan {
    let mut to_install = Vec::new();
    let mut skipped_installed = Vec::new();
    let mut unsupported_platform = Vec::new();
    let mut unauthorized_private = Vec::new();
    let mut needed_runtimes = BTreeSet::new();

    for m in members {
        if installed_plugins.contains(&m.plugin_id) {
            skipped_installed.push(m.plugin_id.clone());
            continue;
        }
        if !m.supported_platforms.iter().any(|p| p == current_platform) {
            unsupported_platform.push(m.plugin_id.clone());
            continue;
        }
        if m.requires_device_auth && !authorized_sources.contains(&m.source_id) {
            unauthorized_private.push(m.plugin_id.clone());
            continue;
        }
        to_install.push(m.plugin_id.clone());
        for rt in &m.required_runtimes {
            if !installed_runtimes.contains(rt) {
                needed_runtimes.insert(rt.clone());
            }
        }
    }

    PackInstallPlan {
        to_install,
        skipped_installed,
        unsupported_platform,
        unauthorized_private,
        deduplicated_runtimes: needed_runtimes.into_iter().collect(),
    }
}

/// Compute rollback targets when undoing a pack install: ONLY newly installed items,
/// never touching previously installed plugins.
pub fn pack_rollback_targets(
    installed_in_this_pack: &[String],
    previously_installed: &BTreeSet<String>,
) -> Vec<String> {
    installed_in_this_pack
        .iter()
        .filter(|id| !previously_installed.contains(*id))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn dev_mode_blocks_release_reloads_ten_times_cleanly_and_isolates_data() {
        let dir = std::env::temp_dir().join(format!("bench-m4-dev-{}", uuid::Uuid::new_v4()));
        let plugin_dir = dir.join("my-plugin");
        let data_root = dir.join("dev-data");
        fs::create_dir_all(&plugin_dir).unwrap();
        fs::write(plugin_dir.join("manifest.json"), "{}").unwrap();

        // Release mode rejects unsigned local bundle.
        let mut release_mgr = DevModeManager::new(false);
        assert_eq!(
            release_mgr
                .load_local_dir("my-plugin", &plugin_dir, &data_root, vec![], 100)
                .unwrap_err()
                .code,
            "DEV_MODE_DISABLED"
        );

        // Dev mode reloads 10 times without duplicating commands or leaking sessions.
        let mut dev_mgr = DevModeManager::new(true);
        for i in 1..=10u64 {
            let sess = dev_mgr
                .load_local_dir(
                    "my-plugin",
                    &plugin_dir,
                    &data_root,
                    vec!["ext_data_dir".into()],
                    100 + i as i64,
                )
                .unwrap();
            assert_eq!(sess.reload_generation, i);
            assert!(sess.dev_source_id.starts_with("local-dev:"));
            assert_eq!(sess.data_dir, data_root.join("dev-my-plugin"));
        }
        assert_eq!(
            super::super::acl::permissions_for_extension("my-plugin").len(),
            1
        );

        let exited = dev_mgr.exit_dev_mode();
        assert_eq!(exited, vec!["my-plugin".to_owned()]);
        assert!(dev_mgr.active_session("my-plugin").is_none());
        assert!(super::super::acl::permissions_for_extension("my-plugin").is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pack_solver_handles_mixed_members_deduplicates_runtimes_and_safe_rollback() {
        let members = vec![
            PackMemberRef {
                source_id: "src-pub".into(),
                plugin_id: "already-here".into(),
                version_range: ">=1.0.0".into(),
                supported_platforms: vec!["macos".into()],
                required_runtimes: vec!["ffmpeg-7".into()],
                requires_device_auth: false,
            },
            PackMemberRef {
                source_id: "src-priv".into(),
                plugin_id: "video-download".into(),
                version_range: ">=1.0.0".into(),
                supported_platforms: vec!["macos".into(), "windows".into()],
                required_runtimes: vec!["ffmpeg-7".into(), "python-3.12".into()],
                requires_device_auth: true,
            },
            PackMemberRef {
                source_id: "src-priv".into(),
                plugin_id: "local-transcription".into(),
                version_range: ">=1.0.0".into(),
                supported_platforms: vec!["macos".into()],
                required_runtimes: vec!["ffmpeg-7".into(), "whisper-cpp".into()],
                requires_device_auth: true,
            },
            PackMemberRef {
                source_id: "src-locked".into(),
                plugin_id: "secret-tool".into(),
                version_range: ">=1.0.0".into(),
                supported_platforms: vec!["macos".into()],
                required_runtimes: vec![],
                requires_device_auth: true,
            },
            PackMemberRef {
                source_id: "src-pub".into(),
                plugin_id: "win-only".into(),
                version_range: ">=1.0.0".into(),
                supported_platforms: vec!["windows".into()],
                required_runtimes: vec![],
                requires_device_auth: false,
            },
        ];

        let installed: BTreeSet<String> = ["already-here".into()].into_iter().collect();
        let auth: BTreeSet<String> = ["src-priv".into()].into_iter().collect();
        let runtimes: BTreeSet<String> = ["python-3.12".into()].into_iter().collect();

        let plan = solve_pack_plan(&members, "macos", &installed, &auth, &runtimes);
        assert_eq!(plan.skipped_installed, vec!["already-here"]);
        assert_eq!(
            plan.to_install,
            vec!["video-download", "local-transcription"]
        );
        assert_eq!(plan.unsupported_platform, vec!["win-only"]);
        assert_eq!(plan.unauthorized_private, vec!["secret-tool"]);
        // ffmpeg-7 deduplicated once; python-3.12 already installed -> only ffmpeg-7 & whisper-cpp!
        assert_eq!(plan.deduplicated_runtimes, vec!["ffmpeg-7", "whisper-cpp"]);

        let rollback = pack_rollback_targets(
            &["already-here".into(), "video-download".into()],
            &installed,
        );
        assert_eq!(rollback, vec!["video-download"]);
    }
}
