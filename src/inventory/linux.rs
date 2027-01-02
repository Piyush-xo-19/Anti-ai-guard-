//! The folders of Linux. No link is followed, not even one on the way to a folder: what is
//! behind it can be outside the folders that were named.
use super::*;
use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Component;

pub(super) fn valid_root(path: &Path) -> bool {
    path.is_absolute()
        && (2..=32).contains(&path.components().count())
        && path
            .components()
            .skip(1)
            .all(|part| matches!(part, Component::Normal(_)))
}

pub(super) struct NativeFs;

impl InventoryFs for NativeFs {
    fn open_root(&mut self, path: &Path) -> Result<Box<dyn RootReader>, GapReason> {
        let folder = open(None, path, libc::O_PATH | libc::O_DIRECTORY)?;
        Ok(Box::new(Root(folder.ok_or(GapReason::MissingRoot)?)))
    }
}

/// A named folder. Its files are looked up from here, so nobody can put another folder in its
/// place meanwhile.
struct Root(File);

impl RootReader for Root {
    fn probe(
        &mut self,
        selector: &Selector,
        max_bytes: usize,
        bytes_read: &mut usize,
    ) -> Result<Probe, GapReason> {
        let flags = if selector.package.is_some() {
            // So that it does not wait for the other end of a pipe.
            libc::O_RDONLY | libc::O_NONBLOCK
        } else {
            // Only what it is, not what is in it.
            libc::O_PATH | libc::O_NOFOLLOW
        };
        let Some(file) = open(Some(&self.0), Path::new(selector.relative), flags)? else {
            return Ok(Probe::Absent);
        };
        let about = file.metadata().map_err(|_| GapReason::CollectorFailed)?;
        if selector.package.is_none() {
            // Commands are often links to a file that is named after its version.
            return match about.is_file() || about.is_symlink() {
                true => Ok(Probe::Indicator),
                false => Err(GapReason::InvalidMetadata),
            };
        }
        if !about.is_file() {
            return Err(GapReason::InvalidMetadata);
        }
        if about.len() > max_bytes as u64 {
            return Err(GapReason::BudgetExceeded);
        }
        let mut bytes = Vec::new();
        let read = file.take(max_bytes as u64).read_to_end(&mut bytes);
        // What came before an error counts too.
        *bytes_read += bytes.len();
        read.map_err(|_| GapReason::CollectorFailed)?;
        Ok(Probe::Manifest(bytes))
    }
}

/// Opens what is at `path`, seen from the folder `at`, if it is there. A link is refused, apart
/// from one at the end with `O_PATH | O_NOFOLLOW`, which is then opened itself.
fn open(at: Option<&File>, path: &Path, flags: libc::c_int) -> Result<Option<File>, GapReason> {
    let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| GapReason::InvalidScope)?;
    // SAFETY: only numbers, and zero is a valid value of each.
    let mut how: libc::open_how = unsafe { std::mem::zeroed() };
    how.flags = (flags | libc::O_CLOEXEC) as u64;
    how.resolve = libc::RESOLVE_NO_SYMLINKS;
    // SAFETY: a text that ends with a zero, and a value with its size. Both outlive the call.
    let file = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            at.map_or(libc::AT_FDCWD, |folder| folder.as_raw_fd()),
            path.as_ptr(),
            &how,
            std::mem::size_of_val(&how),
        )
    };
    if file >= 0 {
        // SAFETY: a new file that belongs to nothing else.
        return Ok(Some(unsafe { File::from_raw_fd(file as i32) }));
    }
    match io::Error::last_os_error().raw_os_error() {
        Some(libc::ENOENT) => Ok(None),
        Some(libc::ELOOP) => Err(GapReason::ScopeBoundary),
        Some(libc::ENOTDIR) => Err(GapReason::InvalidMetadata),
        Some(libc::EACCES) => Err(GapReason::AccessDenied),
        _ => Err(GapReason::CollectorFailed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    /// An empty folder. None of its path is a link.
    fn folder(name: &str) -> PathBuf {
        let name = format!("guard-{name}-{}", std::process::id());
        let path = std::env::temp_dir().canonicalize().unwrap().join(name);
        std::fs::create_dir(&path).unwrap();
        path
    }

    /// Where npm describes a package, in a folder that is made for it.
    fn package(folder: &Path, name: &str) -> PathBuf {
        let folder = folder.join("lib/node_modules").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder.join("package.json")
    }

    /// The tools that are found in a folder, and what could not be looked at.
    fn look(path: &Path) -> (Vec<String>, Vec<GapReason>) {
        let root = InventoryRoot {
            path: path.into(),
            kind: RootKind::NpmPrefix,
        };
        let request = InventoryRequest::new(true, vec![root], Limits::default()).unwrap();
        let mut result = collect(&request, &AtomicBool::new(false));
        let tools = result.findings.into_iter().map(|finding| {
            let version = finding.package_version.unwrap_or_default();
            finding.observation.identity.tool.unwrap().id + &version
        });
        (tools.collect(), result.coverage.remove(0).gaps)
    }

    #[test]
    fn a_file_or_a_link_with_a_known_name_is_an_installed_tool() {
        let folder = folder("installed");
        std::fs::write(folder.join("Claude"), "").unwrap();
        std::fs::write(folder.join("codex2"), "").unwrap();
        assert_eq!(look(&folder), (vec![], vec![]));
        for (name, tool) in [
            ("codex-x86_64-unknown-linux-musl", "codex-cli"),
            ("codex-aarch64-unknown-linux-musl", "codex-cli"),
            ("codex", "codex-cli"),
            ("claude", "claude-code"),
            ("opencode", "opencode-unknown-generation"),
        ] {
            let file = folder.join(name);
            std::fs::write(&file, "").unwrap();
            assert_eq!(look(&folder), (vec![tool.into()], vec![]), "{name}");
            std::fs::remove_file(&file).unwrap();
            // As Claude Code does it. Where the link leads does not matter, and nobody looks.
            symlink("versions/2.1.34", &file).unwrap();
            assert_eq!(look(&folder), (vec![tool.into()], vec![]), "{name}");
            std::fs::remove_file(&file).unwrap();
        }
        for (name, tool) in [
            ("@openai/codex", "codex-cli"),
            ("@anthropic-ai/claude-code", "claude-code"),
            ("opencode-ai", "opencode-v1"),
            ("@opencode/cli", "opencode-v2"),
        ] {
            let file = package(&folder, name);
            let text = format!(r#"{{"name":"{name}","version":"1.2.3"}}"#);
            std::fs::write(&file, text).unwrap();
            let found = format!("{tool}1.2.3");
            assert_eq!(look(&folder), (vec![found], vec![]), "{name}");
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn anything_else_is_a_gap_and_no_link_leads_to_another_folder() {
        let folder = folder("gaps");
        let gap = |reason| (vec![], vec![reason]);
        assert_eq!(look(&folder.join("none")), gap(GapReason::MissingRoot));
        std::fs::create_dir(folder.join("opencode")).unwrap();
        assert_eq!(look(&folder), gap(GapReason::InvalidMetadata));
        std::fs::remove_dir(folder.join("opencode")).unwrap();

        // The same tool, seen directly, and through a link at the end and on the way.
        let real = folder.join("real");
        std::fs::create_dir_all(real.join("bin")).unwrap();
        std::fs::write(real.join("bin/claude"), "").unwrap();
        symlink(&real, folder.join("link")).unwrap();
        symlink(real.join("bin"), folder.join("bin")).unwrap();
        assert_eq!(look(&real.join("bin")).0, ["claude-code"]);
        for linked in ["link/bin", "bin"] {
            let seen = look(&folder.join(linked));
            assert_eq!(seen, gap(GapReason::ScopeBoundary), "{linked}");
        }
        assert_eq!(
            look(&real.join("bin/claude")),
            gap(GapReason::InvalidMetadata)
        );

        // The description of a package is a file of limited size, and no link or pipe.
        let package = package(&folder, "@openai/codex");
        symlink("other.json", &package).unwrap();
        assert_eq!(look(&folder), gap(GapReason::ScopeBoundary));
        std::fs::remove_file(&package).unwrap();
        std::fs::write(&package, " ".repeat(64 * 1024 + 1)).unwrap();
        assert_eq!(look(&folder), gap(GapReason::BudgetExceeded));
        std::fs::remove_file(&package).unwrap();
        let pipe = std::process::Command::new("mkfifo").arg(&package).status();
        assert!(pipe.unwrap().success());
        assert_eq!(look(&folder), gap(GapReason::InvalidMetadata));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_has_a_full_path_without_steps_back() {
        for path in ["/usr/bin", "/a", "/opt/my tools/bin/", "//usr/./bin"] {
            assert!(valid_root(Path::new(path)), "{path}");
        }
        for path in ["/", "", "bin", "~/bin", "./bin", "/usr/../bin", "/.."] {
            assert!(!valid_root(Path::new(path)), "{path}");
        }
        assert!(!valid_root(&PathBuf::from("/a".repeat(32))));
        // Unlike on Windows, these are two.
        let folders = ["/opt/tools", "/opt/Tools", "/opt//tools/"].map(|path| InventoryRoot {
            path: path.into(),
            kind: RootKind::BinDirectory,
        });
        let request = InventoryRequest::new(true, folders.into(), Limits::default());
        assert_eq!(request.unwrap().roots.len(), 2);
    }
}
