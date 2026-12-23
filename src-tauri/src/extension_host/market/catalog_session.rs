//! Volatile state only. Never store account tokens in shared results.
use super::{AppError, AppResult, CatalogSnapshot, MarketListing, MarketSource};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use tokio::sync::{Mutex as AsyncMutex, OnceCell};

type Listing = OnceCell<AppResult<MarketListing>>;
const MAX_SOURCES: usize = 4;

#[derive(Default)]
pub(super) struct Session {
    snapshots: Vec<CatalogSnapshot>,
    pending: Option<(MarketSource, Weak<Listing>)>,
    pub(super) requests: Arc<AsyncMutex<()>>,
}

pub(super) static SESSION: LazyLock<Mutex<Session>> = LazyLock::new(Mutex::default);

pub(super) fn session() -> AppResult<std::sync::MutexGuard<'static, Session>> {
    SESSION
        .lock()
        .map_err(|_| AppError::internal("Catalog lock unavailable"))
}

impl Session {
    pub(super) fn rotate(&mut self, generation: Option<u64>) {
        self.pending = None;
        self.requests = Arc::default();
        if let Some(next) = generation {
            // Only a source selection within the same unlocked credential context.
            // In-flight requests retain their old generation and cannot commit.
            for item in &mut self.snapshots {
                item.source.generation = next;
            }
        } else {
            self.snapshots.clear();
        }
    }

    pub(super) fn listing(&mut self, source: &MarketSource) -> Arc<Listing> {
        if let Some((owner, weak)) = &self.pending {
            if owner == source {
                if let Some(cell) = weak.upgrade().filter(|cell| !cell.initialized()) {
                    return cell;
                }
            }
        }
        let next = Arc::new(OnceCell::new());
        self.pending = Some((source.clone(), Arc::downgrade(&next)));
        next
    }

    pub(super) fn find(
        &self,
        source: &MarketSource,
        endpoint: &str,
        authenticated: bool,
    ) -> Option<&CatalogSnapshot> {
        self.snapshots
            .iter()
            .find(|s| s.matches(source, endpoint, authenticated))
    }

    pub(super) fn replace(&mut self, source: &MarketSource, snapshot: Option<CatalogSnapshot>) {
        self.snapshots.retain(|item| item.source.id != source.id);
        if let Some(item) = snapshot {
            self.snapshots.insert(0, item);
            self.snapshots.truncate(MAX_SOURCES);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_host::registry::RegistryDoc;

    fn source(id: &str) -> MarketSource {
        MarketSource {
            id: id.into(),
            builtin: false,
            base: format!("https://{id}.example.org"),
            generation: 1,
        }
    }

    fn remember(state: &mut Session, item: &MarketSource) {
        state.replace(
            item,
            Some(CatalogSnapshot {
                source: item.clone(),
                endpoint: item.base.clone(),
                authenticated: false,
                tag: reqwest::header::HeaderValue::from_static("\"one\""),
                doc: super::super::ValidatedCatalog {
                    revision: "sample".into(),
                    raw_json: None,
                    doc: RegistryDoc {
                        schema_version: 1,
                        updated_at: None,
                        extensions: vec![],
                        revoked: vec![],
                    },
                },
            }),
        );
    }

    #[test]
    fn rotate_reuses_only_validators_within_unlocked_session() {
        let mut state = Session::default();
        let old = source("alpha");
        remember(&mut state, &old);
        state.rotate(Some(2));
        let mut active = source("beta");
        active.generation = 2;
        remember(&mut state, &active);
        state.rotate(Some(3));
        let mut back = old.clone();
        back.generation = 3;
        assert!(state.find(&old, &old.base, false).is_none());
        assert!(state.find(&back, &old.base, true).is_none());
        assert!(state.find(&back, &old.base, false).is_some());
        state.rotate(None);
        assert!(state.snapshots.is_empty());
    }

    #[test]
    fn bounded_history_forgets_obsolete_validators() {
        let mut state = Session::default();
        for i in 0..=MAX_SOURCES {
            remember(&mut state, &source(&format!("item{i}")));
        }
        assert_eq!(state.snapshots.len(), MAX_SOURCES);
        let oldest = source("item0");
        assert!(state.find(&oldest, &oldest.base, false).is_none());
        let last = source(&format!("item{MAX_SOURCES}"));
        state.replace(&last, None);
        assert!(state.find(&last, &last.base, false).is_none());
    }

    #[tokio::test]
    async fn concurrent_callers_share_failure_then_can_retry() {
        let mut state = Session::default();
        let owner = source("alpha");
        let first = state.listing(&owner);
        let second = state.listing(&owner);
        let calls = std::cell::Cell::new(0);
        let load = || async {
            calls.set(calls.get() + 1);
            tokio::task::yield_now().await;
            Err(AppError::internal("offline"))
        };
        let (a, b) = tokio::join!(first.get_or_init(load), second.get_or_init(load));
        assert!(a.is_err() && b.is_err());
        assert_eq!(calls.get(), 1);
        let retry = state.listing(&owner);
        assert!(!Arc::ptr_eq(&retry, &first));
        assert!(retry.get_or_init(load).await.is_err());
        assert_eq!(calls.get(), 2);
    }

    #[tokio::test]
    async fn old_download_cannot_block_new_source_or_reuse_pending_result() {
        let mut state = Session::default();
        let owner = source("alpha");
        let pending = state.listing(&owner);
        let stalled = state.requests.clone().lock_owned().await;
        state.rotate(Some(2));
        let next = state.listing(&MarketSource {
            generation: 2,
            ..owner
        });
        assert!(!Arc::ptr_eq(&pending, &next));
        assert!(state.requests.try_lock().is_ok());
        drop(stalled);
    }
}
