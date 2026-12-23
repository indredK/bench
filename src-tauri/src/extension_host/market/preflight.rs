use super::{records, AppHandle, AppResult, Path, Runtime};

#[derive(PartialEq, Eq)]
pub(super) struct Baseline {
    receipt: Option<records::Receipt>,
    installed: bool,
    manifest_hash: Option<String>,
    commands: Option<Vec<String>>,
}

impl Baseline {
    pub(super) fn capture<R: Runtime>(app: &AppHandle<R>, dir: &Path, id: &str) -> AppResult<Self> {
        let receipt = records::Receipt::read(app, id)?;
        let installed = dir
            .try_exists()
            .map_err(|e| super::AppError::io(e.to_string()))?;
        // Repairs remain possible even when the old manifest is damaged. Never
        // use unverified commands as a reason to suppress a new permission.
        let previous = if installed {
            super::super::commands::read_manifest(dir).ok()
        } else {
            None
        };
        let manifest_hash = previous
            .as_ref()
            .map(|(_, canonical)| records::digest(canonical));
        let commands = match (&receipt, previous) {
            (_, _) if !installed => Some(vec![]),
            (Some(old), Some((manifest, canonical)))
                if old.verify_open(&manifest, &canonical).is_ok() =>
            {
                Some(manifest.acl.commands)
            }
            _ => None,
        };
        Ok(Self {
            receipt,
            installed,
            manifest_hash,
            commands,
        })
    }
    pub(super) fn added(&self, next: &[String]) -> Option<Vec<String>> {
        let existing = self.commands.as_ref()?;
        Some(
            next.iter()
                .filter(|command| !existing.contains(command))
                .cloned()
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permission_difference_distinguishes_unverified_from_empty() {
        let mut old = Baseline {
            receipt: None,
            installed: true,
            manifest_hash: None,
            commands: None,
        };
        let next = vec!["existing".into(), "additional".into()];
        assert_eq!(old.added(&next), None);
        old.commands = Some(vec![]);
        assert_eq!(old.added(&next), Some(next.clone()));
        old.commands = Some(vec!["existing".into(), "obsolete".into()]);
        assert_eq!(old.added(&next), Some(vec!["additional".into()]));
        assert_eq!(old.added(&next[..1]), Some(vec![]));
    }
}
