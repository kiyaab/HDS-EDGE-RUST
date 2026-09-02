use bytes::Bytes;
use chrono::{DateTime, Duration, Utc};
use http::{HeaderMap, StatusCode};
use hundaf_common::CacheConfig;
use lru::LruCache;
use parking_lot::RwLock;
use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct CachedResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Bytes,
    pub expires_at: DateTime<Utc>,
    pub etag: Option<String>,
}

pub struct ResponseCache {
    store: RwLock<LruCache<String, CachedResponse>>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl ResponseCache {
    pub fn new(capacity: usize) -> Self {
        let cap = NonZeroUsize::new(capacity.max(100)).unwrap();
        Self {
            store: RwLock::new(LruCache::new(cap)),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    pub fn get(&self, cache_key: &str) -> Option<CachedResponse> {
        let mut store = self.store.write();
        if let Some(entry) = store.get(cache_key) {
            if Utc::now() <= entry.expires_at {
                self.hits.fetch_add(1, Ordering::Relaxed);
                return Some(entry.clone());
            } else {
                store.pop(cache_key);
            }
        }
        self.misses.fetch_add(1, Ordering::Relaxed);
        None
    }

    pub fn put(
        &self,
        cache_key: String,
        status: StatusCode,
        headers: HeaderMap,
        body: Bytes,
        config: &CacheConfig,
    ) {
        if !config.enabled {
            return;
        }

        let expires_at = Utc::now() + Duration::seconds(config.ttl_secs as i64);
        let etag = headers
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let entry = CachedResponse {
            status,
            headers,
            body,
            expires_at,
            etag,
        };

        self.store.write().put(cache_key, entry);
    }

    pub fn invalidate(&self, key_prefix: &str) {
        let mut store = self.store.write();
        let keys_to_remove: Vec<String> = store
            .iter()
            .filter(|(k, _)| k.starts_with(key_prefix))
            .map(|(k, _)| k.clone())
            .collect();

        for k in keys_to_remove {
            store.pop(&k);
        }
    }

    pub fn stats(&self) -> (u64, u64, usize) {
        let hits = self.hits.load(Ordering::Relaxed);
        let misses = self.misses.load(Ordering::Relaxed);
        let count = self.store.read().len();
        (hits, misses, count)
    }

    pub fn generate_cache_key(method: &str, uri: &str) -> String {
        format!("{}:{}", method, uri)
    }
}

impl Default for ResponseCache {
    fn default() -> Self {
        Self::new(10000)
    }
}
