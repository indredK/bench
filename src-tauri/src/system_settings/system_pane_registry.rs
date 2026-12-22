use crate::error::{AppError, AppResult};
fn get_pane_id_for_version(pane: &str, major_version: u32) -> AppResult<String> {
    if major_version < 13 {
        let legacy = match pane {
            "battery" => "com.apple.preference.energysaver",
            "desktop" | "control-center" => "com.apple.preference.dock",
            "keyboard" => "com.apple.preference.keyboard",
            "localization" => "com.apple.Localization",
            "lock-screen" | "privacy-security" => "com.apple.preference.security",
            "login-items" => "com.apple.preferences.users",
            "network" => "com.apple.preference.network",
            "sharing" => "com.apple.preferences.sharing",
            "airdrop" => "com.apple.preference.general",
            _ => return Err(AppError::invalid_input(format!("Unknown pane: {pane}"))),
        };
        return Ok(legacy.into());
    }
    match pane {
        "sharing" => Ok("com.apple.Sharing-Settings.extension".into()),
        "airdrop" => Ok("com.apple.AirDrop-Handoff-Settings.extension".into()),
        "battery" => Ok("com.apple.Battery-Settings.extension".to_string()),
        "control-center" => Ok("com.apple.ControlCenter-Settings.extension".to_string()),
        "desktop" => Ok("com.apple.Desktop-Settings.extension".to_string()),
        "keyboard" => Ok("com.apple.Keyboard-Settings.extension".to_string()),
        "localization" => Ok("com.apple.Localization-Settings.extension".to_string()),
        "lock-screen" => Ok("com.apple.Lock-Screen-Settings.extension".to_string()),
        "login-items" => Ok("com.apple.LoginItems-Settings.extension".to_string()),
        "network" => Ok("com.apple.Network-Settings.extension".to_string()),
        "privacy-security" => {
            if major_version >= 26 {
                Ok("com.apple.settings.PrivacySecurity.extension".to_string())
            } else {
                Ok("com.apple.Privacy-Security.extension".to_string())
            }
        }
        _ => Err(AppError::invalid_input(format!("Unknown pane: {pane}"))),
    }
}

async fn open_settings_pane(pane: &'static str) -> AppResult<()> {
    if !cfg!(target_os = "macos") {
        return Err(AppError::unsupported("System Settings requires macOS"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let major = super::helpers::macos_major_version();
        let target = match pane {
            "screenshot" => "com.apple.screenshot.launcher".to_owned(),
            _ => {
                let id = get_pane_id_for_version(pane, major)?;
                format!("x-apple.systempreferences:{id}")
            }
        };
        let args = if pane == "screenshot" {
            vec!["-b", target.as_str()]
        } else {
            vec![target.as_str()]
        };
        super::helpers::run_cmd_err("/usr/bin/open", &args)
            .map(|_| ())
            .map_err(AppError::internal)
    })
    .await
    .map_err(|e| AppError::internal(e.to_string()))?
}

#[tauri::command]
pub async fn open_battery_settings() -> AppResult<()> {
    open_settings_pane("battery").await
}

#[tauri::command]
pub async fn open_control_center_settings() -> AppResult<()> {
    open_settings_pane("control-center").await
}

#[tauri::command]
pub async fn open_desktop_settings() -> AppResult<()> {
    open_settings_pane("desktop").await
}

#[tauri::command]
pub async fn open_keyboard_settings() -> AppResult<()> {
    open_settings_pane("keyboard").await
}

#[tauri::command]
pub async fn open_localization_settings() -> AppResult<()> {
    open_settings_pane("localization").await
}

#[tauri::command]
pub async fn open_lock_screen_settings() -> AppResult<()> {
    open_settings_pane("lock-screen").await
}

#[tauri::command]
pub async fn open_login_items_settings() -> AppResult<()> {
    open_settings_pane("login-items").await
}

#[tauri::command]
pub async fn open_network_settings() -> AppResult<()> {
    open_settings_pane("network").await
}

#[tauri::command]
pub async fn open_privacy_security_settings() -> AppResult<()> {
    open_settings_pane("privacy-security").await
}

#[tauri::command]
pub async fn open_sharing_settings() -> AppResult<()> {
    open_settings_pane("sharing").await
}

#[tauri::command]
pub async fn open_airdrop_settings() -> AppResult<()> {
    open_settings_pane("airdrop").await
}

#[tauri::command]
pub async fn open_screenshot_settings() -> AppResult<()> {
    open_settings_pane("screenshot").await
}

#[cfg(test)]
mod tests {
    use super::get_pane_id_for_version;

    #[test]
    fn sharing_and_network_are_distinct() {
        for version in [12, 13, 27] {
            assert_ne!(
                get_pane_id_for_version("sharing", version).unwrap(),
                get_pane_id_for_version("network", version).unwrap()
            );
            assert!(get_pane_id_for_version("unknown", version).is_err());
        }
    }

    #[test]
    fn privacy_security_uses_current_system_settings_identity_on_macos_26_and_newer() {
        assert_eq!(
            get_pane_id_for_version("privacy-security", 27).unwrap(),
            "com.apple.settings.PrivacySecurity.extension"
        );
    }

    #[test]
    fn privacy_security_keeps_legacy_system_settings_identity() {
        assert_eq!(
            get_pane_id_for_version("privacy-security", 15).unwrap(),
            "com.apple.Privacy-Security.extension"
        );
        assert_eq!(
            get_pane_id_for_version("privacy-security", 12).unwrap(),
            "com.apple.preference.security"
        );
    }
}
