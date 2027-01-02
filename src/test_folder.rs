//! A folder for one test. This module is not in the finished program.
use std::path::PathBuf;

/// Goes away when the test ends, also if it fails.
pub struct Folder(pub PathBuf);

impl Folder {
    /// An empty one. No part of its path is a link.
    pub fn new(name: &str) -> Self {
        let name = format!("guard-{name}-{}", std::process::id());
        let path = std::env::temp_dir().canonicalize().unwrap().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
