//! Minimal per-tile disk cache (raw JSON strings).

use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct TileCache {
    pub dir: PathBuf,
    pub max_age: Duration,
}

impl TileCache {
    pub fn new<P: AsRef<Path>>(dir: P) -> Self {
        Self {
            dir: dir.as_ref().to_path_buf(),
            max_age: Duration::from_secs(24 * 3600),
        }
    }

    fn path(&self, z: u8, x: u32, y: u32) -> PathBuf {
        self.dir.join(format!("{z}_{x}_{y}.json"))
    }

    /// Cached payload if present and fresh enough.
    pub fn get(&self, z: u8, x: u32, y: u32) -> Option<String> {
        let p = self.path(z, x, y);
        let meta = std::fs::metadata(&p).ok()?;
        let age = meta.modified().ok()?.elapsed().ok()?;
        if age > self.max_age {
            return None;
        }
        std::fs::read_to_string(&p).ok()
    }

    pub fn put(&self, z: u8, x: u32, y: u32, body: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.path(z, x, y), body)
    }
}
