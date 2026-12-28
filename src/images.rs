//! Loads `image` element sources over HTTP with the session's credentials.
//!
//! zgui reads a `src` as a file path unless a [`SourceLoader`] is set. This loader fetches
//! `http(s)` sources through the API client, keeps the encoded bytes in a small memory cache and
//! on disk, and decodes off the UI thread at the size the element needs.

use crate::api::Api;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use zgui::reactive::blocking;
use zgui::runtime::{LoadedPixels, Loading, SourceLoader};

/// Encoded bytes kept in memory, in total.
const MEMORY_BUDGET: usize = 64 << 20;

#[derive(Default)]
struct Memory {
    entries: HashMap<String, Arc<Vec<u8>>>,
    order: VecDeque<String>,
    bytes: usize,
}

impl Memory {
    fn get(&self, url: &str) -> Option<Arc<Vec<u8>>> {
        self.entries.get(url).cloned()
    }

    fn put(&mut self, url: String, data: Arc<Vec<u8>>) {
        if data.len() > MEMORY_BUDGET || self.entries.contains_key(&url) {
            return;
        }
        self.bytes += data.len();
        self.order.push_back(url.clone());
        self.entries.insert(url, data);
        while self.bytes > MEMORY_BUDGET {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(gone) = self.entries.remove(&old) {
                self.bytes -= gone.len();
            }
        }
    }
}

#[derive(Clone)]
struct Fetcher {
    api: Api,
    memory: Arc<Mutex<Memory>>,
    disk: Option<Arc<DiskCache>>,
}

struct DiskCache {
    dir: PathBuf,
    budget: u64,
    /// Bytes in published entries, initialized on the first worker that needs the cache.
    bytes: Mutex<Option<u64>>,
}

impl DiskCache {
    fn path(&self, url: &str) -> PathBuf {
        let mut h = DefaultHasher::new();
        url.hash(&mut h);
        self.dir.join(format!("{:016x}", h.finish()))
    }

    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.bytes.lock().unwrap().get_or_insert_with(|| {
            let _ = fs::create_dir_all(&self.dir);
            trim_disk(&self.dir, self.budget)
        });
        fs::read(path).ok()
    }

    fn write(&self, path: &Path, data: &[u8]) -> std::io::Result<()> {
        let size = data.len() as u64;
        if size > self.budget {
            return Ok(());
        }

        let mut pending = tempfile::NamedTempFile::new_in(&self.dir)?;
        pending.write_all(data)?;
        let mut bytes = self.bytes.lock().unwrap();
        match pending.persist_noclobber(path) {
            Ok(_) => {}
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => return Ok(()),
            Err(error) => return Err(error.error),
        }
        let total = bytes.get_or_insert(0);
        *total += size;
        if *total > self.budget {
            // Leave room for new images so a full directory scan is infrequent.
            let target = self.budget - self.budget / 8;
            *total = trim_disk(&self.dir, target.max(size));
        }
        Ok(())
    }
}

/// Removes the oldest writes first. Reads need no filesystem metadata updates.
fn trim_disk(dir: &Path, target: u64) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut files = Vec::new();
    let mut total = 0;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.as_encoded_bytes();
        if name.len() != 16 || !name.iter().all(u8::is_ascii_hexdigit) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            let size = meta.len();
            total += size;
            files.push((meta.modified().ok(), entry.path(), size));
        }
    }
    if total > target {
        files.sort_unstable();
        for (_, path, size) in files {
            match fs::remove_file(path) {
                Ok(()) => total -= size,
                Err(error) if error.kind() == ErrorKind::NotFound => total -= size,
                Err(_) => {}
            }
            if total <= target {
                break;
            }
        }
    }
    total
}

impl Fetcher {
    fn bytes(&self, src: &str) -> Result<Arc<Vec<u8>>, String> {
        if let Some(hit) = self.memory.lock().unwrap().get(src) {
            return Ok(hit);
        }
        let data = if src.starts_with("http://") || src.starts_with("https://") {
            let cached = self.disk.as_ref().map(|disk| (disk, disk.path(src)));
            match cached.as_ref().and_then(|(disk, path)| disk.read(path)) {
                Some(b) => b,
                None => {
                    let b = self.api.fetch_bytes(src).map_err(|e| format!("{e:#}"))?;
                    if let Some((disk, path)) = cached {
                        let _ = disk.write(&path, &b);
                    }
                    b
                }
            }
        } else {
            std::fs::read(src).map_err(|e| e.to_string())?
        };
        let data = Arc::new(data);
        self.memory
            .lock()
            .unwrap()
            .put(src.to_owned(), data.clone());
        Ok(data)
    }
}

pub struct HttpImages(Fetcher);

impl HttpImages {
    pub fn new(api: Api, disk_budget: u64) -> Self {
        let disk = if disk_budget == 0 {
            None
        } else {
            dirs::cache_dir().map(|dir| {
                Arc::new(DiskCache {
                    dir: dir.join("vyoo").join("images"),
                    budget: disk_budget,
                    bytes: Mutex::default(),
                })
            })
        };
        Self(Fetcher {
            api,
            memory: Default::default(),
            disk,
        })
    }
}

impl SourceLoader for HttpImages {
    fn size(&self, src: String) -> Loading<(u32, u32)> {
        let f = self.0.clone();
        Box::pin(async move {
            blocking(move || {
                let bytes = f.bytes(&src)?;
                let size = zgui_image::probe(&bytes).map_err(|e| e.to_string())?;
                Ok((size.width, size.height))
            })
            .await
        })
    }

    fn pixels(&self, src: String, long_edge: u32) -> Loading<LoadedPixels> {
        let f = self.0.clone();
        Box::pin(async move {
            blocking(move || {
                let bytes = f.bytes(&src)?;
                let decoded =
                    zgui_image::decode_scaled(&bytes, long_edge, zgui_image::Limits::default())
                        .map_err(|e| e.to_string())?;
                Ok(LoadedPixels {
                    width: decoded.size.width,
                    height: decoded.size.height,
                    texels: Arc::unwrap_or_clone(decoded.texels),
                })
            })
            .await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn cached_file(path: &Path, size: u64, modified: SystemTime) {
        let file = fs::File::create(path).unwrap();
        file.set_len(size).unwrap();
        file.set_times(fs::FileTimes::new().set_modified(modified))
            .unwrap();
    }

    #[test]
    fn first_read_trims_an_existing_cache_without_removing_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let disk = DiskCache {
            dir: dir.path().to_owned(),
            budget: 16,
            bytes: Mutex::default(),
        };
        let old = disk.path("old");
        let recent = disk.path("recent");
        let unrelated = dir.path().join("unrelated");
        let now = SystemTime::now();
        cached_file(&old, disk.budget, now - Duration::from_secs(60));
        cached_file(&recent, 1, now);
        fs::write(&unrelated, b"keep").unwrap();

        assert_eq!(disk.read(&recent), Some(vec![0]));
        assert!(!old.exists());
        assert_eq!(fs::read(unrelated).unwrap(), b"keep");
    }

    #[test]
    fn publishing_an_image_over_budget_evicts_older_files() {
        let dir = tempfile::tempdir().unwrap();
        let disk = DiskCache {
            dir: dir.path().to_owned(),
            budget: 16,
            bytes: Mutex::default(),
        };
        let old = disk.path("old");
        let new = disk.path("new");
        cached_file(
            &old,
            disk.budget,
            SystemTime::now() - Duration::from_secs(60),
        );
        assert_eq!(disk.read(&new), None);
        assert!(old.exists());

        disk.write(&new, b"image").unwrap();
        disk.write(&new, b"duplicate").unwrap();
        assert!(!old.exists());
        assert_eq!(disk.read(&new).unwrap(), b"image");
        assert_eq!(*disk.bytes.lock().unwrap(), Some(5));
    }
}
