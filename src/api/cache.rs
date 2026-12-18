//! Shortwave for Windows — file-based cache (TTL 30 days).
//!
//! Ports src/api/cache.rs from Linux (cacache → file cache).

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const TTL: Duration = Duration::from_secs(30 * 24 * 60 * 60);

pub fn data_dir() -> PathBuf {
    let base = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Shortwave")
}

pub fn cache_dir() -> PathBuf {
    data_dir().join("cache")
}

/// Get the API lookup domain from settings.
pub async fn get_lookup_domain() -> String {
    // For simplicity, use a default domain
    // In a full implementation, this would read from settings
    "all.api.radio-browser.info".to_string()
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    expires: u64,
    data: Vec<u8>,
}

pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        let path = self.dir.join(sanitize(key));
        let bytes = std::fs::read(&path).ok()?;
        let entry: CacheEntry = serde_json::from_slice(&bytes).ok()?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        if now > entry.expires {
            let _ = std::fs::remove_file(&path);
            return None;
        }
        Some(entry.data)
    }

    pub fn put(&self, key: &str, data: Vec<u8>) {
        let path = self.dir.join(sanitize(key));
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let entry = CacheEntry {
            expires: now + TTL.as_secs(),
            data,
        };
        if let Ok(bytes) = serde_json::to_vec(&entry) {
            let _ = std::fs::write(&path, bytes);
        }
    }

    pub fn prune(&self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        if let Ok(entries) = std::fs::read_dir(&self.dir) {
            for e in entries.flatten() {
                if let Ok(bytes) = std::fs::read(e.path()) {
                    if let Ok(entry) = serde_json::from_slice::<CacheEntry>(&bytes) {
                        if now > entry.expires {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                }
            }
        }
    }
}

fn sanitize(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}
