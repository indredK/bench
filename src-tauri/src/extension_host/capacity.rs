//! Check the destination volume, not the host root. Never count the currently
//! installed bundle as reclaimable space: rollback still needs it.
use crate::error::{AppError, AppResult};
use std::path::Path;
use sysinfo::{DiskRefreshKind, Disks};

fn unavailable() -> AppError {
    AppError::new(
        "MARKET_SPACE_UNKNOWN",
        "Cannot determine destination volume capacity",
    )
}

// Windows canonicalization yields a verbatim disk path while volume
// enumeration can return a plain drive root. Normalize only for comparison.
fn volume_path(path: &Path) -> &Path {
    path.to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .filter(|s| s.as_bytes().get(1..3) == Some(b":\\"))
        .map(Path::new)
        .unwrap_or(path)
}

fn closest<'a>(path: &Path, mounts: impl Iterator<Item = (&'a Path, u64)>) -> AppResult<u64> {
    mounts
        .filter(|(mount, _)| {
            mount.is_absolute() && volume_path(path).starts_with(volume_path(mount))
        })
        .max_by_key(|(mount, _)| mount.components().count())
        .map(|(_, bytes)| bytes)
        .ok_or_else(unavailable)
}

pub(super) fn available(dir: &Path) -> AppResult<u64> {
    let target = dir.canonicalize().map_err(|_| unavailable())?;
    let disks = Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
        .map_err(|_| unavailable())?;
    closest(
        &target,
        (&disks)
            .into_iter()
            .map(|disk| (disk.mount_point(), disk.available_space())),
    )
}

pub(super) fn require(available: u64, bytes: u64) -> AppResult<()> {
    if bytes > available {
        return Err(AppError::new(
            "MARKET_SPACE_LOW",
            "Insufficient space on destination volume",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verbatim_drive_prefix_does_not_hide_windows_mounts() {
        assert_eq!(
            volume_path(Path::new(r"\\?\C:\Data\x")),
            Path::new(r"C:\Data\x")
        );
        let network = Path::new(r"\\?\UNC\example\share");
        assert_eq!(volume_path(network), network);
    }

    #[test]
    fn only_the_destination_volume_counts() {
        let root = std::env::temp_dir();
        let mount = root.join("volume");
        let sibling = root.join("vol");
        let destination = mount.join("staging");
        let free = closest(
            &destination,
            [
                (mount.as_path(), 10),
                (root.as_path(), 200),
                (sibling.as_path(), 999),
            ]
            .into_iter(),
        )
        .unwrap();
        assert_eq!(free, 10);
        assert_eq!(require(free, 11).unwrap_err().code, "MARKET_SPACE_LOW");
        require(free, 10).unwrap();
        assert_eq!(
            closest(&destination, std::iter::empty()).unwrap_err().code,
            "MARKET_SPACE_UNKNOWN"
        );
    }
}
