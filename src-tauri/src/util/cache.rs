use std::collections::{HashMap, VecDeque};
use std::future::Future;
use std::hash::Hash;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;

struct CacheEntry {
    data: Value,
    expires_at: Instant,
}

struct RequestCacheState {
    entries: HashMap<String, CacheEntry>,
    lru_order: VecDeque<String>,
    in_flight: HashMap<String, watch::Receiver<Option<Result<Value, String>>>>,
    last_cleanup: Instant,
}

// in-memory TTL/LRU cache that also dedupes concurrent fetches for the same key
pub struct RequestCache {
    cleanup_interval: Duration,
    max_entries: usize,
    state: Arc<Mutex<RequestCacheState>>,
}

impl RequestCache {
    pub fn new(cleanup_interval_ms: u64, max_entries: usize) -> Self {
        Self {
            cleanup_interval: Duration::from_millis(cleanup_interval_ms.max(1)),
            max_entries,
            state: Arc::new(Mutex::new(RequestCacheState {
                entries: HashMap::new(),
                lru_order: VecDeque::new(),
                in_flight: HashMap::new(),
                last_cleanup: Instant::now(),
            })),
        }
    }

    fn touch_lru(lru_order: &mut VecDeque<String>, key: &str) {
        if let Some(pos) = lru_order.iter().position(|k| k == key) {
            lru_order.remove(pos);
        }
        lru_order.push_back(key.to_string());
    }

    fn remove_from_lru(lru_order: &mut VecDeque<String>, key: &str) {
        if let Some(pos) = lru_order.iter().position(|k| k == key) {
            lru_order.remove(pos);
        }
    }

    fn maybe_cleanup_locked(&self, state: &mut RequestCacheState, now: Instant) {
        if now.duration_since(state.last_cleanup) < self.cleanup_interval {
            return;
        }
        state.last_cleanup = now;
        let expired_keys: Vec<String> = state
            .entries
            .iter()
            .filter(|&(_, v)| v.expires_at <= now)
            .map(|(k, _)| k.clone())
            .collect();
        for key in expired_keys {
            state.entries.remove(&key);
            Self::remove_from_lru(&mut state.lru_order, &key);
        }
    }

    pub async fn wrap<T, F, Fut>(&self, key: &str, ttl_ms: u64, fetcher: F) -> Result<T>
    where
        T: Serialize + DeserializeOwned,
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T>>,
    {
        struct InFlightGuard {
            state: Arc<Mutex<RequestCacheState>>,
            key: String,
            armed: bool,
        }

        impl Drop for InFlightGuard {
            fn drop(&mut self) {
                if self.armed {
                    self.state.lock().in_flight.remove(&self.key);
                }
            }
        }

        let tx_opt = {
            let mut state = self.state.lock();
            let now = Instant::now();
            self.maybe_cleanup_locked(&mut state, now);

            if let Some(cached) = state.entries.get(key) {
                if cached.expires_at > now {
                    let cloned_val = cached.data.clone();
                    if self.max_entries > 0 {
                        Self::touch_lru(&mut state.lru_order, key);
                    }
                    return serde_json::from_value(cloned_val)
                        .map_err(|e| anyhow!("Failed to deserialize cached value: {}", e));
                } else {
                    state.entries.remove(key);
                    Self::remove_from_lru(&mut state.lru_order, key);
                }
            }

            if let Some(existing_rx) = state.in_flight.get(key).cloned() {
                Err(existing_rx)
            } else {
                let (tx, rx) = watch::channel::<Option<Result<Value, String>>>(None);
                state.in_flight.insert(key.to_string(), rx);
                Ok(tx)
            }
        };

        let tx = match tx_opt {
            Ok(tx) => tx,
            Err(mut rx) => {
                while rx.borrow().is_none() {
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
                if let Some(res) = rx.borrow().clone() {
                    return match res {
                        Ok(val) => serde_json::from_value(val)
                            .map_err(|e| anyhow!("Failed to deserialize shared value: {}", e)),
                        Err(err_msg) => Err(anyhow!(err_msg)),
                    };
                }
                // the original fetcher was cancelled; claim a fresh in-flight slot
                let (new_tx, new_rx) = watch::channel::<Option<Result<Value, String>>>(None);
                self.state.lock().in_flight.insert(key.to_string(), new_rx);
                new_tx
            }
        };

        let mut guard = InFlightGuard {
            state: self.state.clone(),
            key: key.to_string(),
            armed: true,
        };

        let fetch_result = fetcher().await;

        match fetch_result {
            Ok(data) => {
                let serialized = serde_json::to_value(&data)?;
                {
                    let mut state = self.state.lock();
                    state.in_flight.remove(key);
                    guard.armed = false;

                    if ttl_ms > 0 {
                        if self.max_entries > 0
                            && !state.entries.contains_key(key)
                            && state.entries.len() >= self.max_entries
                        {
                            if let Some(oldest_key) = state.lru_order.pop_front() {
                                state.entries.remove(&oldest_key);
                            }
                        }

                        state.entries.insert(
                            key.to_string(),
                            CacheEntry {
                                data: serialized.clone(),
                                expires_at: Instant::now() + Duration::from_millis(ttl_ms),
                            },
                        );
                        Self::touch_lru(&mut state.lru_order, key);
                    }
                }
                let _ = tx.send(Some(Ok(serialized)));
                Ok(data)
            }
            Err(err) => {
                let err_msg = err.to_string();
                {
                    let mut state = self.state.lock();
                    state.in_flight.remove(key);
                    guard.armed = false;
                }
                let _ = tx.send(Some(Err(err_msg)));
                Err(err)
            }
        }
    }

    pub fn invalidate(&self, key_prefix: &str) {
        let mut state = self.state.lock();
        let matching_keys: Vec<String> = state
            .entries
            .keys()
            .filter(|k| k.starts_with(key_prefix))
            .cloned()
            .collect();

        for key in matching_keys {
            state.entries.remove(&key);
            Self::remove_from_lru(&mut state.lru_order, &key);
        }
    }

    pub fn invalidate_exact(&self, key: &str) {
        let mut state = self.state.lock();
        state.entries.remove(key);
        Self::remove_from_lru(&mut state.lru_order, key);
    }
}

struct SimpleLruInner<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
}

pub struct SimpleLRUCache<K, V> {
    max_entries: usize,
    inner: Mutex<SimpleLruInner<K, V>>,
}

impl<K, V> SimpleLRUCache<K, V>
where
    K: Eq + Hash + Clone,
    V: Clone,
{
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries,
            inner: Mutex::new(SimpleLruInner {
                map: HashMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    pub fn get(&self, key: &K) -> Option<V> {
        let mut guard = self.inner.lock();
        let val = guard.map.get(key)?.clone();
        if let Some(pos) = guard.order.iter().position(|k| k == key) {
            guard.order.remove(pos);
        }
        guard.order.push_back(key.clone());
        Some(val)
    }

    pub fn set(&self, key: K, value: V) {
        if self.max_entries == 0 {
            return;
        }
        let mut guard = self.inner.lock();
        if guard.map.contains_key(&key) {
            if let Some(pos) = guard.order.iter().position(|k| k == &key) {
                guard.order.remove(pos);
            }
        } else if guard.map.len() >= self.max_entries {
            if let Some(oldest) = guard.order.pop_front() {
                guard.map.remove(&oldest);
            }
        }
        guard.order.push_back(key.clone());
        guard.map.insert(key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn request_cache_caches_deduplicates_in_flight_and_invalidates() {
        let cache = Arc::new(RequestCache::new(60_000, 2));
        let calls = Arc::new(AtomicUsize::new(0));

        // same key fetched in parallel should only hit the loader once
        let c1 = cache.clone();
        let calls1 = calls.clone();
        let h1 = tokio::spawn(async move {
            c1.wrap("k1", 5_000, || async move {
                calls1.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(30)).await;
                Ok::<String, anyhow::Error>("v1".to_string())
            })
            .await
            .unwrap()
        });

        let c2 = cache.clone();
        let calls2 = calls.clone();
        let h2 = tokio::spawn(async move {
            c2.wrap("k1", 5_000, || async move {
                calls2.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(30)).await;
                Ok::<String, anyhow::Error>("v1".to_string())
            })
            .await
            .unwrap()
        });

        let (r1, r2) = tokio::join!(h1, h2);
        assert_eq!(r1.unwrap(), "v1");
        assert_eq!(r2.unwrap(), "v1");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        let r3 = cache
            .wrap("k1", 5_000, || async {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok("v1_new".to_string())
            })
            .await
            .unwrap();
        assert_eq!(r3, "v1");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        cache.invalidate_exact("k1");
        let r4 = cache
            .wrap("k1", 5_000, || async {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok("v1_reloaded".to_string())
            })
            .await
            .unwrap();
        assert_eq!(r4, "v1_reloaded");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn request_cache_cleans_up_in_flight_when_future_is_cancelled() {
        let cache = Arc::new(RequestCache::new(60_000, 4));
        let c1 = cache.clone();
        let handle = tokio::spawn(async move {
            let _ = c1
                .wrap("cancel-key", 5_000, || async {
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    Ok::<String, anyhow::Error>("never".to_string())
                })
                .await;
        });

        tokio::time::sleep(Duration::from_millis(15)).await;
        handle.abort();
        let _ = handle.await;

        let result = cache
            .wrap("cancel-key", 5_000, || async {
                Ok::<String, anyhow::Error>("recovered".to_string())
            })
            .await
            .unwrap();
        assert_eq!(result, "recovered");
    }

    #[test]
    fn simple_lru_cache_evicts_least_recently_used_entry() {
        let lru = SimpleLRUCache::new(2);
        lru.set("a", 1);
        lru.set("b", 2);

        assert_eq!(lru.get(&"a"), Some(1));

        lru.set("c", 3);
        assert_eq!(lru.get(&"a"), Some(1));
        assert_eq!(lru.get(&"b"), None);
        assert_eq!(lru.get(&"c"), Some(3));
    }
}
