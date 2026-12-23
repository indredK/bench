//! Serialize local activation with bundle replacement, revocation and manual switches.
//! This guard is never held for downloads or source requests.
use super::manifest::EXT_DISABLED_MARKER;
use crate::error::{AppError, AppResult};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

pub(super) fn guard() -> AppResult<tokio::sync::MutexGuard<'static, ()>> {
    static LOCAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    LOCAL
        .try_lock()
        .map_err(|_| AppError::new("EXTENSION_BUSY", "Plugin state changing"))
}

const REVOKED: &[u8] = b"bench:revoked";
static UNSAVED: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

#[derive(Debug, PartialEq, Eq)]
pub(super) enum State {
    Enabled,
    Disabled,
    Revoked,
}

pub(super) fn state(dir: &Path) -> AppResult<State> {
    if UNSAVED
        .lock()
        .map_err(|_| AppError::internal("Revocation state unavailable"))?
        .contains(dir)
    {
        return Ok(State::Revoked);
    }
    let marker = dir.join(EXT_DISABLED_MARKER);
    match fs::symlink_metadata(&marker) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::Enabled),
        Err(e) => Err(e.into()),
        Ok(meta) if !meta.is_file() || meta.len() > 64 => {
            Err(AppError::io("Invalid disable marker"))
        }
        Ok(_) if fs::read(marker)? == REVOKED => Ok(State::Revoked),
        Ok(_) => Ok(State::Disabled),
    }
}

pub(super) fn revoke(dir: &Path) -> AppResult<()> {
    let mut unsaved = UNSAVED
        .lock()
        .map_err(|_| AppError::internal("Revocation state unavailable"))?;
    unsaved.insert(dir.to_owned());
    let marker = dir.join(EXT_DISABLED_MARKER);
    if fs::symlink_metadata(&marker).is_ok_and(|m| m.is_file() && m.len() == REVOKED.len() as u64)
        && fs::read(&marker).is_ok_and(|v| v == REVOKED)
    {
        unsaved.remove(dir);
        return Ok(());
    }
    crate::persistence::atomic_write(&marker, REVOKED)
        .map_err(|_| AppError::new("MARKET_REVOKE_WRITE", "Could not persist revocation"))?;
    unsaved.remove(dir);
    Ok(())
}

pub(super) fn retired(dir: &Path) {
    if let Ok(mut unsaved) = UNSAVED.lock() {
        unsaved.remove(dir);
    }
}

pub(super) fn manual(dir: &Path, enabled: bool) -> AppResult<()> {
    let marker = dir.join(EXT_DISABLED_MARKER);
    match (state(dir)?, enabled) {
        (State::Revoked, _) => {
            return Err(AppError::new("EXTENSION_REVOKED", "Revoked by registry"))
        }
        (State::Enabled, false) => crate::persistence::atomic_write(&marker, b"")?,
        (State::Disabled, true) => fs::remove_file(marker)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revoked_bundle_cannot_be_reenabled_or_downgraded_to_a_manual_marker() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        manual(&dir, false).unwrap();
        assert_eq!(state(&dir).unwrap(), State::Disabled);
        manual(&dir, true).unwrap();
        assert_eq!(state(&dir).unwrap(), State::Enabled);
        revoke(&dir).unwrap();
        revoke(&dir).unwrap();
        for enabled in [true, false] {
            assert_eq!(manual(&dir, enabled).unwrap_err().code, "EXTENSION_REVOKED");
        }
        assert_eq!(state(&dir).unwrap(), State::Revoked);
    }

    #[test]
    fn failed_persistence_blocks_this_session_until_retry() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let marker = dir.join(EXT_DISABLED_MARKER);
        fs::create_dir(&marker).unwrap();
        assert_eq!(revoke(&dir).unwrap_err().code, "MARKET_REVOKE_WRITE");
        assert_eq!(state(&dir).unwrap(), State::Revoked);
        fs::rename(marker, dir.join("obstruction")).unwrap();
        revoke(&dir).unwrap();
        retired(&dir);
        assert_eq!(state(&dir).unwrap(), State::Revoked);
    }
}
