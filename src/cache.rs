use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedEntry {
    pub etag: Option<String>,
    pub body: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct CacheMeta {
    url: String,
    etag: Option<String>,
    updated_unix: u64,
}

#[derive(Debug, Clone)]
pub struct DiskCache {
    dir: PathBuf,
}

impl DiskCache {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn default_dir() -> Option<PathBuf> {
        if let Some(explicit) = env::var_os("YUZK_CACHE_DIR") {
            if !explicit.is_empty() {
                return Some(PathBuf::from(explicit));
            }
        }
        if let Some(xdg) = env::var_os("XDG_CACHE_HOME") {
            if !xdg.is_empty() {
                return Some(PathBuf::from(xdg).join("yuzk-mcp"));
            }
        }
        if let Some(home) = env::var_os("HOME") {
            if !home.is_empty() {
                return Some(PathBuf::from(home).join(".cache").join("yuzk-mcp"));
            }
        }
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
            if !local_app_data.is_empty() {
                return Some(PathBuf::from(local_app_data).join("yuzk-mcp"));
            }
        }
        None
    }

    pub fn read(&self, url: &str) -> Option<CachedEntry> {
        let key = hash_key(url);
        let body_path = self.dir.join(format!("{key}.body"));
        let meta_path = self.dir.join(format!("{key}.meta.json"));

        let body = fs::read_to_string(&body_path).ok()?;
        let etag = fs::read_to_string(&meta_path)
            .ok()
            .and_then(|raw| serde_json::from_str::<CacheMeta>(&raw).ok())
            .filter(|meta| meta.url == url)
            .and_then(|meta| meta.etag);

        Some(CachedEntry { etag, body })
    }

    pub fn write(&self, url: &str, etag: Option<&str>, body: &str) -> Result<(), String> {
        fs::create_dir_all(&self.dir)
            .map_err(|err| format!("failed creating cache dir {}: {err}", self.dir.display()))?;

        let key = hash_key(url);
        let body_path = self.dir.join(format!("{key}.body"));
        let meta_path = self.dir.join(format!("{key}.meta.json"));

        write_atomic(&body_path, body.as_bytes())?;

        let updated_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let meta = CacheMeta {
            url: url.to_string(),
            etag: etag.map(ToString::to_string),
            updated_unix,
        };
        let meta_bytes = serde_json::to_vec(&meta)
            .map_err(|err| format!("failed serializing cache metadata: {err}"))?;
        write_atomic(&meta_path, &meta_bytes)?;
        Ok(())
    }
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = target.with_extension(format!("tmp.{}.{nanos}", std::process::id()));
    fs::write(&tmp, bytes).map_err(|err| format!("failed writing {}: {err}", tmp.display()))?;
    fs::rename(&tmp, target).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        format!(
            "failed moving {} -> {}: {err}",
            tmp.display(),
            target.display()
        )
    })
}

/// Deterministic 64-bit FNV-1a hex hash for stable cross-platform cache filenames.
fn hash_key(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x00000100000001B3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        env::temp_dir().join(format!("yuzk_mcp_cache_{name}_{nanos}"))
    }

    #[test]
    fn round_trips_body_and_etag() {
        let dir = temp_cache_dir("roundtrip");
        let cache = DiskCache::new(dir.clone());
        let url = "https://yuzk.ai/api/theories.json";

        assert!(cache.read(url).is_none());
        cache
            .write(url, Some("\"abc123\""), "{\"count\":56}")
            .expect("write");

        let entry = cache.read(url).expect("read cached entry");
        assert_eq!(entry.etag.as_deref(), Some("\"abc123\""));
        assert_eq!(entry.body, "{\"count\":56}");

        // Overwriting updates both body and ETag cleanly.
        cache
            .write(url, Some("\"def456\""), "{\"count\":57}")
            .expect("overwrite");
        let updated = cache.read(url).expect("read updated entry");
        assert_eq!(updated.etag.as_deref(), Some("\"def456\""));
        assert_eq!(updated.body, "{\"count\":57}");

        let _ = fs::remove_dir_all(&dir);
    }
}
