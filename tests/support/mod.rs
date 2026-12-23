//! A session log for one test, in a folder of its own.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Removes the folder when the test ends. Keep it until the log is closed.
pub struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn new_log() -> (Folder, PathBuf) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    // The process ID keeps two runs of the same tests apart.
    let name = format!(
        "log-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    // Left over from a stopped run that had the same process ID.
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("session.db");
    (Folder(folder), path)
}
