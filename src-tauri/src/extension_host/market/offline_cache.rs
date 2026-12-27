//! Per-source persistent offline catalog snapshot & cross-restart unread tracking (M1.3).
//!
//! Security & privacy boundaries:
//! - Never stores credentials, tokens, or raw secrets.
//! - Each cached snapshot is bound to `(source_id, location_digest)` and verified against
//!   `sha256(raw_json) == revision` on load (tamper-evident).
//! - Bounded to `MAX_CACHED_SOURCES` entries; removed sources are explicitly purged.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MAX_CACHED_SOURCES: usize = 8;
const SNAPSHOT_PREFIX: &str = "catalog-snapshot-";
const SNAPSHOT_SUFFIX: &str = ".json";
/// Snapshots older than 15 minutes are considered stale/read-only (M1.3).
pub const STALE_AFTER_SECS: i64 = 15 * 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PersistedCatalogSnapshot {
    pub schema_version: u32,
    pub source_id: String,
    pub location_digest: String,
    pub revision: String,
    pub fetched_at_unix: i64,
    pub raw_json: String,
    #[serde(default)]
    pub seen_plugin_ids: Vec<String>,
}

fn sanitize_source_id(source_id: &str) -> AppResult<&str> {
    if source_id.is_empty()
        || source_id.len() > 64
        || !source_id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    {
        return Err(AppError::invalid_input(
            "Invalid source identifier for cache.",
        ));
    }
    Ok(source_id)
}

fn snapshot_path(cache_root: &Path, source_id: &str) -> AppResult<PathBuf> {
    let id = sanitize_source_id(source_id)?;
    Ok(cache_root.join(format!("{SNAPSHOT_PREFIX}{id}{SNAPSHOT_SUFFIX}")))
}

/// Save a validated catalog snapshot atomically, preserving previously seen plugin IDs
/// for the same `(source_id, location_digest)`. On the first-ever snapshot for a source,
/// seeds `seen_plugin_ids` with `initial_plugin_ids` so fresh installs do not flag the
/// entire initial catalog as unread.
pub fn save_snapshot(
    cache_root: &Path,
    source_id: &str,
    location_digest: &str,
    revision: &str,
    fetched_at_unix: i64,
    raw_json: &str,
    initial_plugin_ids: &[&str],
) -> AppResult<PersistedCatalogSnapshot> {
    if !super::super::manifest::is_valid_sha256_hex(location_digest)
        || !super::super::manifest::is_valid_sha256_hex(revision)
    {
        return Err(AppError::invalid_input(
            "Invalid digest for catalog snapshot.",
        ));
    }
    if super::super::records::digest(raw_json) != revision {
        return Err(AppError::invalid_input(
            "Catalog snapshot revision does not match payload digest.",
        ));
    }
    fs::create_dir_all(cache_root)
        .map_err(|e| AppError::io(format!("create catalog cache dir: {e}")))?;
    let existing_seen = match load_snapshot(cache_root, source_id, location_digest)
        .ok()
        .flatten()
    {
        Some(existing) => existing.seen_plugin_ids,
        None => {
            let seeded: BTreeSet<String> = initial_plugin_ids
                .iter()
                .filter(|id| !id.is_empty() && id.len() <= 128)
                .map(|id| (*id).to_owned())
                .collect();
            seeded.into_iter().collect()
        }
    };

    let snapshot = PersistedCatalogSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        source_id: source_id.to_owned(),
        location_digest: location_digest.to_owned(),
        revision: revision.to_owned(),
        fetched_at_unix,
        raw_json: raw_json.to_owned(),
        seen_plugin_ids: existing_seen,
    };
    let path = snapshot_path(cache_root, source_id)?;
    let bytes = serde_json::to_vec(&snapshot)
        .map_err(|e| AppError::internal(format!("serialize catalog snapshot: {e}")))?;
    crate::persistence::atomic_write(&path, &bytes)
        .map_err(|e| AppError::io(format!("write catalog snapshot: {e}")))?;
    prune_excess_snapshots(cache_root);
    Ok(snapshot)
}

/// Load a persisted snapshot only if schema, source_id, location_digest, and payload SHA-256 all match.
pub fn load_snapshot(
    cache_root: &Path,
    source_id: &str,
    location_digest: &str,
) -> AppResult<Option<PersistedCatalogSnapshot>> {
    let path = snapshot_path(cache_root, source_id)?;
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(AppError::io(format!("read catalog snapshot: {e}"))),
    };
    let snapshot: PersistedCatalogSnapshot = match serde_json::from_slice(&raw) {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION
        || snapshot.source_id != source_id
        || snapshot.location_digest != location_digest
        || super::super::records::digest(&snapshot.raw_json) != snapshot.revision
    {
        return Ok(None);
    }
    Ok(Some(snapshot))
}

/// Compute plugin IDs present in `current_ids` that have not yet been marked seen for this source.
pub fn unread_plugin_ids<'a>(
    seen_ids: &[String],
    current_ids: impl IntoIterator<Item = &'a str>,
) -> Vec<String> {
    let seen: BTreeSet<&str> = seen_ids.iter().map(String::as_str).collect();
    current_ids
        .into_iter()
        .filter(|id| !seen.contains(*id))
        .map(ToOwned::to_owned)
        .collect()
}

/// Persist acknowledged plugin IDs for a source (cross-restart unread clearing).
pub fn mark_seen(
    cache_root: &Path,
    source_id: &str,
    location_digest: &str,
    plugin_ids: &[String],
) -> AppResult<bool> {
    let Some(mut snapshot) = load_snapshot(cache_root, source_id, location_digest)? else {
        return Ok(false);
    };
    let mut seen: BTreeSet<String> = snapshot.seen_plugin_ids.iter().cloned().collect();
    let before = seen.len();
    for id in plugin_ids {
        if !id.is_empty() && id.len() <= 128 {
            seen.insert(id.clone());
        }
    }
    if seen.len() == before {
        return Ok(false);
    }
    snapshot.seen_plugin_ids = seen.into_iter().collect();
    let path = snapshot_path(cache_root, source_id)?;
    let bytes = serde_json::to_vec(&snapshot)
        .map_err(|e| AppError::internal(format!("serialize catalog snapshot: {e}")))?;
    crate::persistence::atomic_write(&path, &bytes)
        .map_err(|e| AppError::io(format!("write catalog snapshot: {e}")))?;
    Ok(true)
}

/// Check whether a persisted snapshot is past the read-only staleness threshold.
pub fn is_stale(snapshot: &PersistedCatalogSnapshot, now_unix: i64) -> bool {
    now_unix.saturating_sub(snapshot.fetched_at_unix) > STALE_AFTER_SECS
}

/// Purge cached snapshot for a removed or locked-out source.
pub fn purge_source(cache_root: &Path, source_id: &str) -> AppResult<()> {
    let path = snapshot_path(cache_root, source_id)?;
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(AppError::io(format!("purge catalog snapshot: {e}"))),
    }
}

fn prune_excess_snapshots(cache_root: &Path) {
    let Ok(entries) = fs::read_dir(cache_root) else {
        return;
    };
    let mut files: Vec<(i64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let text = name.to_str()?;
            if !text.starts_with(SNAPSHOT_PREFIX) || !text.ends_with(SNAPSHOT_SUFFIX) {
                return None;
            }
            let path = entry.path();
            let raw = fs::read(&path).ok()?;
            let fetched = serde_json::from_slice::<PersistedCatalogSnapshot>(&raw)
                .map(|s| s.fetched_at_unix)
                .unwrap_or(0);
            Some((fetched, path))
        })
        .collect();
    if files.len() <= MAX_CACHED_SOURCES {
        return;
    }
    files.sort_by_key(|(ts, _)| *ts);
    let excess = files.len() - MAX_CACHED_SOURCES;
    for (_, path) in files.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_host::records::digest;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "bench-offline-cache-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_load_mark_seen_and_tamper_rejection() {
        let root = temp_root("roundtrip");
        let loc = digest("https://example.org/catalog");
        let raw = r#"{"schemaVersion":1,"extensions":[]}"#;
        let rev = digest(raw);

        let saved = save_snapshot(&root, "src-alpha", &loc, &rev, 1_700_000_000, raw, &[]).unwrap();
        assert_eq!(saved.revision, rev);
        assert!(saved.seen_plugin_ids.is_empty());

        assert_eq!(
            unread_plugin_ids(&saved.seen_plugin_ids, ["a", "b"]),
            vec!["a".to_owned(), "b".to_owned()]
        );

        assert!(mark_seen(&root, "src-alpha", &loc, &["a".into()]).unwrap());
        assert!(!mark_seen(&root, "src-alpha", &loc, &["a".into()]).unwrap());

        let reloaded = load_snapshot(&root, "src-alpha", &loc).unwrap().unwrap();
        assert_eq!(reloaded.seen_plugin_ids, vec!["a".to_owned()]);
        assert_eq!(
            unread_plugin_ids(&reloaded.seen_plugin_ids, ["a", "b"]),
            vec!["b".to_owned()]
        );

        // Saving a newer revision preserves seen_plugin_ids across restarts.
        let raw2 = r#"{"schemaVersion":1,"extensions":[{"id":"a"}]}"#;
        let rev2 = digest(raw2);
        let saved2 = save_snapshot(
            &root,
            "src-alpha",
            &loc,
            &rev2,
            1_700_000_100,
            raw2,
            &["a", "b"],
        )
        .unwrap();
        assert_eq!(saved2.seen_plugin_ids, vec!["a".to_owned()]);

        // Fresh source seeds seen_plugin_ids with initial catalog IDs, so only newly added IDs are unread.
        let seeded = save_snapshot(
            &root,
            "src-seeded",
            &loc,
            &rev2,
            1_700_000_200,
            raw2,
            &["a"],
        )
        .unwrap();
        assert_eq!(seeded.seen_plugin_ids, vec!["a".to_owned()]);
        assert!(unread_plugin_ids(&seeded.seen_plugin_ids, ["a"]).is_empty());
        assert_eq!(
            unread_plugin_ids(&seeded.seen_plugin_ids, ["a", "new-plugin"]),
            vec!["new-plugin".to_owned()]
        );

        // Wrong location digest returns None.
        let other_loc = digest("https://other.example.org/catalog");
        assert!(load_snapshot(&root, "src-alpha", &other_loc)
            .unwrap()
            .is_none());

        // Tampered payload on disk is rejected.
        let path = snapshot_path(&root, "src-alpha").unwrap();
        let tampered = fs::read_to_string(&path)
            .unwrap()
            .replace(r#"\"id\":\"a\""#, r#"\"id\":\"x\""#);
        fs::write(&path, tampered).unwrap();
        assert!(load_snapshot(&root, "src-alpha", &loc).unwrap().is_none());

        // Purge removes file cleanly.
        purge_source(&root, "src-alpha").unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn staleness_and_bounded_eviction() {
        let root = temp_root("evict");
        let loc = digest("https://example.org");
        let raw = r#"{"schemaVersion":1,"extensions":[]}"#;
        let rev = digest(raw);

        for i in 0..(MAX_CACHED_SOURCES + 2) {
            save_snapshot(
                &root,
                &format!("src-{i}"),
                &loc,
                &rev,
                1_700_000_000 + i as i64,
                raw,
                &[],
            )
            .unwrap();
        }
        assert!(load_snapshot(&root, "src-0", &loc).unwrap().is_none());
        assert!(load_snapshot(&root, "src-1", &loc).unwrap().is_none());
        let newest = load_snapshot(&root, "src-9", &loc).unwrap().unwrap();
        assert!(!is_stale(&newest, newest.fetched_at_unix + 60));
        assert!(is_stale(
            &newest,
            newest.fetched_at_unix + STALE_AFTER_SECS + 1
        ));

        let _ = fs::remove_dir_all(&root);
    }
}
