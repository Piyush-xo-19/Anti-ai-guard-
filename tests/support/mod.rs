//! A session log for one test, in a folder of its own, and free ports.
use std::net::{SocketAddr, TcpListener};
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

/// A free port on this computer only, so that Windows has nothing to ask about. Each one is
/// given out once, and they are below those that a system takes for its own connections.
/// Otherwise a test that runs at the same time can be on it before the program is.
#[allow(dead_code)] // not every test starts an organizer
pub fn free() -> SocketAddr {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    loop {
        // The process ID keeps test programs apart that run at the same time.
        let next = std::process::id() % 1500 * 8 + NEXT.fetch_add(1, Ordering::Relaxed);
        let address = SocketAddr::from(([127, 0, 0, 1], 20_000 + (next % 12_000) as u16));
        if TcpListener::bind(address).is_ok() {
            return address;
        }
    }
}
