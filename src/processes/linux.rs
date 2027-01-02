//! The programs of every account, from `/proc`. Of each one it reads what it is called
//! (`comm`), which file it is (`exe`) and when it started (`stat`). Of a tool that is in the
//! catalog it also reads the file. Command lines, environments and memory are never opened.
use super::*;
use std::{fs, io};

/// The processes of the whole computer, as a constant of the kernel (`PROC_PID_INIT_INO`).
/// In a container there is another number here, and `/proc` has only what runs in there.
const WHOLE_COMPUTER: &str = "pid:[4026531836]";

#[derive(Default)]
pub(super) struct NativeProvider {
    entries: Option<fs::ReadDir>,
}

impl Provider for NativeProvider {
    fn capture(&mut self) -> Result<Context, GapReason> {
        sees_all()?;
        self.entries = Some(fs::read_dir("/proc").map_err(reason)?);
        Ok(Context {
            // Not needed: every name is read again together with the start time.
            checkpoint: 0,
            boot_id: crate::boot::current().ok(),
        })
    }
    fn next(&mut self) -> Result<Option<Row>, GapReason> {
        while let Some(entry) = self.entries.as_mut().and_then(Iterator::next) {
            let name = entry.map_err(reason)?.file_name();
            // What has no number is about the system.
            if let Some(pid) = name.to_str().and_then(|name| name.parse().ok()) {
                return Ok(Some(row(pid)));
            }
        }
        Ok(None)
    }
    fn metadata(
        &mut self,
        pid: u32,
        budget: &mut EnrichmentBudget<'_>,
    ) -> Result<Metadata, GapReason> {
        // The number can belong to another program by now. If the start is the same before and
        // after, the names between are those of the program that started then.
        let start = started(pid)?;
        let names = row(pid).names;
        if started(pid)? != start || !names.iter().any(|name| name == budget.expected_basename) {
            return Err(GapReason::ProcessIdentityChanged);
        }
        #[cfg(target_os = "linux")]
        let version = crate::catalog::get().and_then(|catalog| version(catalog, pid, budget));
        #[cfg(not(target_os = "linux"))]
        let version = Ok(None);
        let (identity, state, gaps) = match version {
            Ok(identity) => (identity, ProcessState::AliveAtSnapshot, vec![]),
            // The way to its file also ends with its first thread, while others can go on.
            Err(GapReason::ProcessExited) if started(pid).is_err() => {
                (None, ProcessState::ExitedDuringEnrichment, vec![])
            }
            // Without the fingerprint, it stays a program with that name.
            Err(reason) => (None, ProcessState::AliveAtSnapshot, vec![reason]),
        };
        Ok(Metadata {
            start: Some(start),
            // Its folder is not kept.
            image: Some(budget.expected_basename.into()),
            state,
            gaps,
            identity,
        })
    }
}

/// Which version in the catalog a program is, if its file is exactly that one.
#[cfg(target_os = "linux")]
fn version(
    catalog: &crate::catalog::Catalog,
    pid: u32,
    budget: &mut EnrichmentBudget<'_>,
) -> Result<Option<IdentityAssessment>, GapReason> {
    use crate::artifact::{matching, unless_denied};
    use std::os::unix::fs::MetadataExt;
    /// The tools that were recognized, by number, start and file. The same program can go on
    /// as another one (`exec`), and then only the file is new.
    type Program = (u32, u64, (u64, u64));
    static SEEN: Mutex<BTreeMap<Program, IdentityAssessment>> = Mutex::new(BTreeMap::new());
    // No path, but the very file that runs, even if an update has put another one in its place.
    let path = format!("/proc/{pid}/exe");
    let which = |file: io::Result<fs::Metadata>| {
        let file = file.map_err(reason)?;
        Ok((file.dev(), file.ino()))
    };
    let program = || Ok((pid, started(pid)?, which(fs::metadata(&path))?));
    let Some(now) = unless_denied(program())? else {
        return Ok(None);
    };
    let open = || Ok((fs::File::open(&path).map_err(reason)?, vec![]));
    let runs = |file: &fs::File| Ok(program()? == (pid, now.1, which(file.metadata())?));
    remembered(&SEEN, now, || matching(catalog, budget, open, runs))
}

/// Whether `/proc` has every program of the computer.
pub(crate) fn sees_all() -> Result<(), GapReason> {
    let here = fs::read_link("/proc/self/ns/pid");
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    // WSL is Linux inside Windows. It does not see the programs of Windows.
    let wsl = kernel.to_ascii_lowercase().contains("microsoft");
    if wsl || !here.is_ok_and(|here| here == Path::new(WHOLE_COMPUTER)) {
        return Err(GapReason::Unsupported);
    }
    // The first program always runs. If it is not there, others are hidden too.
    started(1).map_err(|_| GapReason::AccessDenied)?;
    Ok(())
}

/// Which known tool a program is, by either of its names. `ProcessExited` if it was gone
/// before both were read.
pub(crate) fn tool(pid: u32) -> Result<Option<&'static str>, GapReason> {
    let Row { names, gap, .. } = row(pid);
    match (names.iter().find_map(|name| known_tool(name)), gap) {
        (Some((tool, _)), _) => Ok(Some(tool)),
        (None, Some(reason)) => Err(reason),
        (None, None) if names.len() < 2 => Err(GapReason::ProcessExited),
        (None, None) => Ok(None),
    }
}

fn row(pid: u32) -> Row {
    let comm = fs::read(format!("/proc/{pid}/comm")).map(|name| started_as(&name));
    let file = file(pid).map(|path| file_name(&path));
    let (mut names, mut gap) = (vec![], None);
    for name in [comm, file] {
        match name.map_err(reason) {
            Ok(name) => names.push(name),
            // It has ended, or it is a part of the kernel, which has no file.
            Err(GapReason::ProcessExited) => {}
            Err(reason) => gap = Some(reason),
        }
    }
    Row { pid, names, gap }
}

/// The name that a program was started with, or gave itself. One line end follows it, and
/// everything before belongs to it.
fn started_as(comm: &[u8]) -> OsString {
    let name = String::from_utf8_lossy(comm);
    name.strip_suffix('\n').unwrap_or(&name).into()
}

/// Which file a program is. The way to it ends with its first thread, while others can go on.
fn file(pid: u32) -> io::Result<PathBuf> {
    let first = fs::read_link(format!("/proc/{pid}/exe"));
    if !matches!(&first, Err(error) if error.kind() == io::ErrorKind::NotFound) {
        return first;
    }
    let mut threads = fs::read_dir(format!("/proc/{pid}/task"))?.flatten();
    let other = threads.find_map(|thread| fs::read_link(thread.path().join("exe")).ok());
    other.map_or(first, Ok)
}

/// The name of a program's file, which an update can have deleted since the start.
fn file_name(path: &Path) -> OsString {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.strip_suffix(" (deleted)").unwrap_or(&name).into()
}

pub(crate) fn started(pid: u32) -> Result<u64, GapReason> {
    start_time(&fs::read(format!("/proc/{pid}/stat")).map_err(reason)?)
}

/// Field 22 of proc_pid_stat(5), in ticks since the computer started. The fields before it say
/// whether the program still runs: 3 is the state of its first thread, and 20 counts all.
fn start_time(stat: &[u8]) -> Result<u64, GapReason> {
    let stat = String::from_utf8_lossy(stat);
    // The name before it can have spaces and brackets.
    let (_, fields) = stat.rsplit_once(')').ok_or(GapReason::InvalidMetadata)?;
    let mut fields = fields.split_ascii_whitespace();
    let (first, threads) = (fields.next(), fields.nth(16));
    // It has ended, and only its number is left until its parent takes note.
    if matches!(first, Some("Z" | "X")) && matches!(threads, Some("0" | "1")) {
        return Err(GapReason::ProcessExited);
    }
    let start = fields.nth(1).and_then(|start| start.parse().ok());
    start.ok_or(GapReason::InvalidMetadata)
}

fn reason(error: io::Error) -> GapReason {
    /// The program ended between opening and reading.
    const ESRCH: i32 = 3;
    match error.kind() {
        io::ErrorKind::NotFound => GapReason::ProcessExited,
        io::ErrorKind::PermissionDenied => GapReason::AccessDenied,
        _ if error.raw_os_error() == Some(ESRCH) => GapReason::ProcessExited,
        _ => GapReason::CollectorFailed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_start_is_read_behind_any_name_and_only_while_the_program_runs() {
        let stat = |name: &str, state: &str, threads: u32| {
            let text = format!(
                "77 ({name}) {state} 1 77 77 34816 77 4194304 1040 0 5 0 2 1 0 0 20 0 {threads} 0 \
                 918273 2703360 501 18446744073709551615"
            );
            start_time(text.as_bytes())
        };
        for name in ["claude", "a b", "x) S 1 (y", ") R", ""] {
            assert_eq!(stat(name, "S", 1), Ok(918273), "{name}");
            assert_eq!(stat(name, "Z", 1), Err(GapReason::ProcessExited), "{name}");
            // Only its first thread has ended.
            assert_eq!(stat(name, "Z", 2), Ok(918273), "{name}");
        }
        for broken in ["", "77 (claude", "77 (claude) S 1 77", "77 (claude) S"] {
            let start = start_time(broken.as_bytes());
            assert_eq!(start, Err(GapReason::InvalidMetadata), "{broken}");
        }
    }

    #[test]
    fn a_space_at_the_end_belongs_to_the_name() {
        for (comm, name) in [
            ("ollama\n", "ollama"),
            ("ollama \n", "ollama "),
            ("a\n\n", "a\n"),
        ] {
            assert_eq!(started_as(comm.as_bytes()), name);
        }
    }

    #[test]
    fn an_updated_program_keeps_the_name_of_its_file() {
        for (path, name) in [
            ("/usr/bin/ollama", "ollama"),
            ("/usr/bin/ollama (deleted)", "ollama"),
            ("/opt/a (deleted)/LM Studio", "LM Studio"),
            ("/", ""),
        ] {
            assert_eq!(file_name(Path::new(path)), name);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_that_ends_while_it_is_read_is_no_gap() {
        use std::io::Read;
        let mut child = std::process::Command::new("sleep")
            .arg("60")
            .spawn()
            .unwrap();
        let mut stat = fs::File::open(format!("/proc/{}/stat", child.id())).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        let error = stat.read_to_string(&mut String::new()).unwrap_err();
        assert_eq!(reason(error), GapReason::ProcessExited);
        assert_eq!(started(child.id()), Err(GapReason::ProcessExited));
        let row = row(child.id());
        assert!(row.names.is_empty() && row.gap.is_none());
    }

    /// The number of a tool that has ended can belong to any other program.
    #[cfg(target_os = "linux")]
    #[test]
    fn another_program_with_the_number_is_not_the_tool() {
        let mut budget = EnrichmentBudget {
            cancelled: &AtomicBool::new(false),
            deadline: Instant::now(),
            selected_tool_id: "ollama",
            expected_basename: "ollama".as_ref(),
            checkpoint: 0,
            remaining_artifact_bytes: &mut 0,
        };
        let answer = NativeProvider::default().metadata(std::process::id(), &mut budget);
        assert_eq!(answer.err(), Some(GapReason::ProcessIdentityChanged));
    }

    /// Stands in for a tool until its input ends. It never is one.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "only started as a program by the test below"]
    fn stand_in() {
        use std::io::{Read, Write};
        if let Ok(name) = std::env::var("GUARD_STAND_IN") {
            if !name.is_empty() {
                fs::write("/proc/self/comm", name).unwrap();
            }
            io::stdout().write_all(b"READY\n").unwrap();
            let _ = io::stdin().read(&mut [0]);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_is_a_known_version_by_the_very_file_that_runs() {
        use std::io::{BufRead, BufReader, Write};
        use std::process::{Command, Stdio};
        let folder = &crate::test_folder::Folder::new("version").0;
        let file = folder.join("codex");
        crate::test_folder::copy(Path::new("/bin/sh"), &file);
        let bytes = fs::read(&file).unwrap();
        let mut child = Command::new(&file)
            .args(["-c", "echo ready; read go; exec sleep 60"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        output.read_line(&mut String::new()).unwrap();
        // An update puts another file in its place while it runs.
        fs::remove_file(&file).unwrap();
        fs::write(&file, "abc").unwrap();
        let pid = child.id();
        let look = |file: &[u8], mut room: u64| {
            let mut budget = EnrichmentBudget {
                cancelled: &AtomicBool::new(false),
                deadline: Instant::now() + Duration::from_secs(20),
                selected_tool_id: "codex-cli",
                expected_basename: "codex".as_ref(),
                checkpoint: 0,
                remaining_artifact_bytes: &mut room,
            };
            let found = version(&crate::artifact::catalog_of(file), pid, &mut budget);
            found.map(|found| found.map(|tool| tool.rule_match.unwrap().rule_id))
        };
        let all = bytes.len() as u64;
        assert_eq!(look(b"abc", all), Ok(None));
        let mut other = bytes.clone();
        other[0] ^= 1;
        assert_eq!(look(&other, all), Ok(None));
        let rule = Some("codex-linux-x64-0.166.0-sha256-v1".into());
        assert_eq!(look(&bytes, all), Ok(rule.clone()));
        // It is the same program as before, so its file is not read again.
        assert_eq!(look(&bytes, 0), Ok(rule));

        // Another program takes its place, with the same number and start.
        let image = || fs::read_link(format!("/proc/{pid}/exe")).unwrap();
        let (before, start) = (image(), started(pid));
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
        while image() == before {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(started(pid), start);
        assert_eq!(look(&bytes, all), Ok(None));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(look(&bytes, all), Err(GapReason::ProcessExited));
    }

    /// A tool is known by the name it was started with, which Linux cuts to 15 letters, and
    /// also by the name of its file.
    #[cfg(target_os = "linux")]
    #[test]
    fn every_known_name_is_found_through_a_link_and_by_its_file() {
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        // In a container, a scan finds nothing. CI is the whole computer.
        if sees_all().is_err() && std::env::var_os("CI").is_none() {
            return;
        }
        let folder = &crate::test_folder::Folder::new("names").0;
        // Like Claude Code, whose command is a link to a file that is named after its version.
        let file = folder.join("2.1.34");
        crate::test_folder::copy(&std::env::current_exe().unwrap(), &file);
        let mut programs = vec![];
        for (kind, linked) in [("links", true), ("files", false)] {
            fs::create_dir(folder.join(kind)).unwrap();
            for name in KNOWN_TOOLS.iter().flat_map(|(.., names)| *names) {
                let path = folder.join(kind).join(name);
                if linked {
                    std::os::unix::fs::symlink(&file, &path).unwrap();
                } else {
                    fs::hard_link(&file, &path).unwrap();
                }
                let mut child = Command::new(path)
                    .args(["--ignored", "--exact", "processes::linux::tests::stand_in"])
                    .arg("--nocapture")
                    // Started through the link, it keeps the name that Linux gave it.
                    .env("GUARD_STAND_IN", if linked { "" } else { "other" })
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .spawn()
                    .unwrap();
                let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
                let ready = |line: io::Result<String>| line.unwrap().ends_with("READY");
                assert!(lines.any(ready), "{name}");
                programs.push((*name, child, lines));
            }
        }
        let request = ProcessRequest::new(true, ScopeId(1), Limits::default()).unwrap();
        let result = collect(&request, &AtomicBool::new(false), None);
        for (name, mut child, _lines) in programs {
            let found = result.findings.iter().find(|finding| {
                let ObservationKind::Process { instance, .. } = &finding.observation.kind else {
                    return false;
                };
                instance.pid == child.id() && instance.has_stable_identity()
            });
            let found = found.unwrap_or_else(|| panic!("{name} was not found"));
            let tool = found.observation.identity.tool.as_ref().unwrap();
            assert_eq!(Some(&*tool.id), known_tool(name.as_ref()).map(|(id, _)| id));
            drop(child.stdin.take());
            child.wait().unwrap();
        }
    }
}
