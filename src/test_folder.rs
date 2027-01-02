//! A folder for one test. This module is not in the finished program.
use std::path::{Path, PathBuf};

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

/// Copies a program that a test starts. Linux starts no file that is open for writing, and a
/// test beside this one hands on all open files for a moment when it starts a program. So
/// another program makes the copy.
pub fn copy(program: &Path, to: &Path) {
    let copied = std::process::Command::new("cp")
        .args([program, to])
        .status();
    assert!(copied.unwrap().success());
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
