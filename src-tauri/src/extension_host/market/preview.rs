use super::{fs, AppError, AppResult, Path, PathBuf};
use std::sync::Mutex;

/// Only the host creates paths. A review owns its download and unpacked bundle,
/// never the installed directory or the rollback copy.
pub(super) struct Preview {
    pub(super) id: String,
    root: PathBuf,
}

impl Preview {
    pub(super) fn create(cache: &Path) -> AppResult<Self> {
        let parent = cache.join("preview");
        if cache.is_symlink() || parent.is_symlink() {
            return Err(AppError::forbidden_path("Invalid preview directory"));
        }
        fs::create_dir_all(&parent)?;
        let id = uuid::Uuid::new_v4().to_string();
        let root = parent.join(&id);
        fs::create_dir(&root)?;
        let preview = Self { id, root };
        fs::create_dir(preview.bundle())?;
        Ok(preview)
    }

    pub(super) fn bundle(&self) -> PathBuf {
        self.root.join("bundle")
    }

    pub(super) fn archive(&self) -> PathBuf {
        self.root.join("download.zip")
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.root) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("Could not discard market preview: {:?}", e.kind());
            }
        }
    }
}

pub(super) struct Pending<T>(Mutex<Option<(Preview, T)>>);

impl<T> Pending<T> {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    pub(super) fn replace(&self, next: Option<(Preview, T)>) -> AppResult<()> {
        let old = {
            let mut pending = self
                .0
                .lock()
                .map_err(|_| AppError::internal("review lock unavailable"))?;
            std::mem::replace(&mut *pending, next)
        };
        drop(old);
        Ok(())
    }

    pub(super) fn claim(&self, id: &str) -> AppResult<Option<(Preview, T)>> {
        let mut pending = self
            .0
            .lock()
            .map_err(|_| AppError::internal("review lock unavailable"))?;
        Ok(pending.take_if(|(preview, _)| preview.id == id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_cancel_does_not_consume_replacement() {
        let cache = super::super::tests::temp_root("review");
        let slot = Pending::new();
        let first = Preview::create(&cache).unwrap();
        let stale = first.id.clone();
        let old = first.root.clone();
        fs::write(first.archive(), "partial").unwrap();
        slot.replace(Some((first, ()))).unwrap();
        let next = Preview::create(&cache).unwrap();
        let id = next.id.clone();
        let root = next.root.clone();
        slot.replace(Some((next, ()))).unwrap();
        assert!(!old.exists());
        assert!(slot.claim(&stale).unwrap().is_none());
        assert!(root.exists());
        drop(slot.claim(&id).unwrap().unwrap());
        assert!(!root.exists());
        assert!(slot.claim(&id).unwrap().is_none());
    }

    #[test]
    fn concurrent_confirm_and_cancel_have_one_owner() {
        let cache = super::super::tests::temp_root("concurrent");
        let slot = Pending::new();
        let preview = Preview::create(&cache).unwrap();
        let id = preview.id.clone();
        let root = preview.root.clone();
        slot.replace(Some((preview, ()))).unwrap();
        std::thread::scope(|scope| {
            let one = scope.spawn(|| slot.claim(&id).unwrap());
            let two = scope.spawn(|| slot.claim(&id).unwrap());
            let results = [one.join().unwrap(), two.join().unwrap()];
            assert_eq!(results.iter().flatten().count(), 1);
            assert!(root.exists());
        });
        assert!(!root.exists());
    }
}
