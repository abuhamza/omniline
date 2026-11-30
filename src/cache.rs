use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Serialize, Deserialize)]
struct CacheRecord<T> {
    stored_at_unix: i64,
    fingerprint: String,
    value: T,
}

pub struct TtlCache {
    root: Option<PathBuf>,
}

impl TtlCache {
    pub fn new(root: Option<PathBuf>) -> Self {
        Self { root }
    }

    pub fn get<T: DeserializeOwned>(
        &self,
        namespace: &str,
        key: &str,
        expected_fingerprint: &str,
        ttl_secs: u64,
        now_unix: i64,
    ) -> Option<T> {
        if ttl_secs == 0 {
            return None;
        }
        let path = self.entry_path(namespace, key)?;
        let raw = std::fs::read_to_string(&path).ok()?;
        let record: CacheRecord<T> = serde_json::from_str(&raw).ok()?;
        if record.fingerprint != expected_fingerprint {
            return None;
        }
        let age = now_unix.checked_sub(record.stored_at_unix)?;
        if age < 0 || (age as u64) >= ttl_secs {
            return None;
        }
        Some(record.value)
    }

    pub fn put<T: Serialize>(
        &self,
        namespace: &str,
        key: &str,
        fingerprint: &str,
        now_unix: i64,
        value: &T,
    ) {
        let Some(path) = self.entry_path(namespace, key) else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if std::fs::create_dir_all(parent).is_err() {
            return;
        }
        let record = CacheRecord {
            stored_at_unix: now_unix,
            fingerprint: fingerprint.to_string(),
            value,
        };
        let Ok(payload) = serde_json::to_string(&record) else {
            return;
        };
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp_name = format!(
            ".{}.{}.{}.tmp",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("cache"),
            std::process::id(),
            seq
        );
        let tmp_path = parent.join(tmp_name);
        if std::fs::write(&tmp_path, payload).is_ok() && std::fs::rename(&tmp_path, &path).is_err()
        {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }

    fn entry_path(&self, namespace: &str, key: &str) -> Option<PathBuf> {
        let root = self.root.as_ref()?;
        let hash = fnv1a_hex(key);
        Some(root.join(namespace).join(format!("{hash}.json")))
    }
}

fn fnv1a_hex(input: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}
