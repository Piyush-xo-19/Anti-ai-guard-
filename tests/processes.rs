#![cfg(windows)]
//! Controlled self-built process fixture only; no genuine assistant is launched.
use anti_ai_guard::runtime::etw::EtwSource;
use anti_ai_guard::runtime::source::{EventSource, WmiSource};
use anti_ai_guard::runtime::{Loss, LossReporting, ProcessEventKind, SourceError};
use anti_ai_guard::session::Signal;
use anti_ai_guard::{model::*, processes::*};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::io::{AsRawHandle, RawHandle};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

// Collectors retain no-delete image guards. Keep these owned process trials
// separate so a neighboring test cannot still hold a guard during cleanup.
static PROCESS_TRIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
const SECRET: &str = "fixture-private-token-7c6";

#[link(name = "advapi32")]
extern "system" {
    fn SetKernelObjectSecurity(object: isize, part: u32, descriptor: *const u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    fn GetProcessTimes(
        process: RawHandle,
        start: *mut u64,
        exit: *mut u64,
        kernel: *mut u64,
        user: *mut u64,
    ) -> i32;
}

/// Waits like a program that runs without a window. Only the Windows task below starts it.
#[test]
#[ignore = "only launched as a controlled task by the test of another Windows session"]
fn fixture_service() {
    if std::env::current_exe().unwrap().ends_with("llmster.exe") {
        std::thread::sleep(Duration::from_secs(60));
    }
}

#[test]
#[ignore = "only launched as a controlled subprocess by the native fixture test"]
fn fixture_child() {
    if std::env::var_os("GUARD_FIXTURE_CHILD").is_none() {
        return;
    }
    if std::env::var_os("GUARD_FIXTURE_CLOSED").is_some() {
        // An access list without entries: nobody may open this program.
        let nobody: [u32; 7] = [0x8004_0001, 0, 0, 0, 20, 0x0008_0002, 0];
        // SAFETY: -1 is this process, and the complete descriptor is only read.
        assert_ne!(
            unsafe { SetKernelObjectSecurity(-1, 4, nobody.as_ptr()) },
            0
        );
    }
    println!("GUARD_FIXTURE_READY");
    std::io::stdout().flush().unwrap();
    let _ = std::io::stdin().read(&mut [0u8; 1]);
}

struct Fixture {
    child: Child,
    path: PathBuf,
}
impl Drop for Fixture {
    fn drop(&mut self) {
        // Only this controlled fixture is stopped by test cleanup; collector code
        // never requests process-control rights or invokes terminate APIs.
        self.child.stdin.take();
        let _ = self.child.wait();
        remove(&self.path);
    }
}

fn remove(path: &Path) {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/process-fixtures");
    assert!(path.starts_with(base));
    // Windows can still read the file of a program that just ended.
    let until = Instant::now() + Duration::from_secs(20);
    while let Err(error) = fs::remove_dir_all(path) {
        assert!(Instant::now() < until, "{error}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn controlled_candidate_is_observed_without_retaining_paths_or_arguments() {
    controlled_candidate(false, "codex-cli");
}

#[test]
fn a_same_name_same_size_benign_image_never_matches_the_artifact_pin() {
    controlled_candidate(true, "codex-cli");
}

#[test]
fn benign_images_cannot_impersonate_claude_or_either_opencode_generation() {
    for tool in ["claude-code", "opencode-v1", "opencode-v2"] {
        controlled_candidate(true, tool);
    }
}

#[test]
fn real_processes_named_like_a_chat_app_and_local_ai_need_review() {
    for tool in ["chatgpt", "ollama"] {
        controlled_candidate(false, tool);
    }
}

/// Windows refuses to open most programs of another account, also to an administrator.
#[test]
fn a_program_that_cannot_be_opened_is_still_identified() {
    let _trial = PROCESS_TRIAL.lock().unwrap();
    let fixture = start(false, "perplexity", "Perplexity.exe", true);
    let before = scan();
    let instance = |result: &ProcessResult| {
        let mut found = result.findings.iter().filter_map(|finding| {
            let tool = finding.observation.identity.tool.as_ref()?;
            match &finding.observation.kind {
                ObservationKind::Process { instance, .. } if instance.pid == fixture.child.id() => {
                    Some((tool.id.clone(), instance.clone()))
                }
                _ => None,
            }
        });
        found.next().expect("the program must be found")
    };
    let (tool, first) = instance(&before);
    assert_eq!(tool, "perplexity");
    // Whoever starts a program may ask for its times.
    let (mut start, mut exit, mut kernel, mut user) = (0, 0, 0, 0);
    let handle = fixture.child.as_raw_handle();
    // SAFETY: a handle that lives as long as the child, and four output pointers.
    assert_ne!(
        unsafe { GetProcessTimes(handle, &mut start, &mut exit, &mut kernel, &mut user) },
        0
    );
    assert_eq!(first.start_time, Some(start));
    // The finding says it all. A gap would end the monitoring of this laptop.
    let gaps = &before.coverage.gaps;
    assert!(!gaps.contains(&GapReason::AccessDenied), "{gaps:?}");
    assert_eq!(instance(&scan()).1, first);
}

/// A program that Windows runs for a service account, in a session without a desktop.
struct Service {
    task: String,
    path: PathBuf,
}
impl Service {
    fn start(tool: &str, name: &str) -> Self {
        let (path, binary) = copy(false, tool, name);
        let task = format!("Anti-AI Guard fixture {}", std::process::id());
        let service = Self { task, path };
        let run = format!("\"{}\" --ignored --exact fixture_service", binary.display());
        #[rustfmt::skip]
        service.tasks(&["/create", "/f", "/sc", "once", "/st", "00:00", "/ru", "SYSTEM", "/tr", &run]);
        service.tasks(&["/run"]);
        service
    }
    fn tasks(&self, args: &[&str]) {
        let mut command = Command::new("schtasks");
        let output = command.args(args).args(["/tn", &self.task]).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        self.tasks(&["/end"]);
        self.tasks(&["/delete", "/f"]);
        remove(&self.path);
    }
}

#[test]
fn a_program_of_another_windows_session_is_found() {
    // Needs an administrator, and leaves other computers alone.
    if std::env::var_os("CI").is_none() {
        return;
    }
    let _trial = PROCESS_TRIAL.lock().unwrap();
    let mut source = EtwSource::new(true).unwrap();
    source.start(Duration::from_secs(60)).unwrap();
    let service = Service::start("lm-studio", "llmster.exe");
    let until = Instant::now() + Duration::from_secs(20);
    let started = loop {
        assert!(Instant::now() < until, "no start event");
        source.poll(Duration::from_millis(100)).unwrap();
        let found = source.take_signals().into_iter().find_map(|signal| {
            let Signal::AmbiguousExecution {
                tool_id, instance, ..
            } = signal
            else {
                return None;
            };
            (tool_id == "lm-studio").then_some(instance)
        });
        if let Some(instance) = found {
            break instance;
        }
    };
    let session = |pid| {
        let mut session = 0;
        // SAFETY: a valid output pointer.
        assert_ne!(unsafe { ProcessIdToSessionId(pid, &mut session) }, 0);
        session
    };
    assert_ne!(session(started.pid), session(std::process::id()));
    // A complete scan identifies it the same way.
    source.snapshot(&AtomicBool::new(false)).unwrap();
    assert!(scan_finds(&mut source, &started));
    drop(service);
    arrives(&mut source, ProcessEventKind::Stopped, started.pid);
    source.stop().unwrap();
}

#[test]
fn live_events_include_a_known_program_where_windows_allows_them() {
    let _trial = PROCESS_TRIAL.lock().unwrap();
    let earlier = start_copy(false, "ollama", "ollama app.exe");
    let mut source = WmiSource::new(true).unwrap();
    if let Err(error) = source.start(Duration::from_secs(60)) {
        // Windows gives these events to administrators only, and CI runs as one.
        assert_eq!(error, SourceError::AccessDenied);
        assert!(std::env::var_os("CI").is_none(), "CI must check this");
        return;
    }
    // A partial scan is enough here: it still lists the copy.
    let _ = source.snapshot(&AtomicBool::new(false));
    // Windows shortens a name of this length when the program stops.
    let fixture = start_copy(false, "koboldcpp", "koboldcpp-nocuda.exe");
    let mut arrives = |kind, pid| {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            let event = source.poll(Duration::from_millis(100)).unwrap();
            if event.is_some_and(|event| event.kind == kind && event.instance.pid == pid) {
                return true;
            }
        }
        false
    };
    let (pid, earlier_pid) = (fixture.child.id(), earlier.child.id());
    assert!(arrives(ProcessEventKind::Started, pid), "no start event");
    drop(fixture);
    assert!(arrives(ProcessEventKind::Stopped, pid), "no stop event");
    drop(earlier);
    assert!(
        arrives(ProcessEventKind::Stopped, earlier_pid),
        "no stop event of a program that ran before"
    );
    source.stop().unwrap();
}

#[test]
fn traced_events_identify_known_programs_where_windows_allows_them() {
    let _trial = PROCESS_TRIAL.lock().unwrap();
    let mut source = EtwSource::new(true).unwrap();
    match source.start(Duration::from_secs(60)) {
        Ok(reporting) => assert_eq!(reporting, LossReporting::Observable),
        Err(error) => {
            // Windows gives these events to administrators only, and CI runs as one.
            assert_eq!(error, SourceError::AccessDenied);
            assert!(std::env::var_os("CI").is_none(), "CI must check this");
            return;
        }
    }
    // This program ends before any scan can see it.
    let short = start_copy(false, "jan", "jan-cli.exe");
    let short_pid = short.child.id();
    drop(short);
    let fixture = start_copy(false, "koboldcpp", "koboldcpp-nocuda.exe");
    let pid = fixture.child.id();
    let short_start = arrives(&mut source, ProcessEventKind::Started, short_pid);
    arrives(&mut source, ProcessEventKind::Stopped, short_pid);
    let started = arrives(&mut source, ProcessEventKind::Started, pid);
    let findings = source.take_signals();
    assert!(findings.iter().any(|signal| matches!(signal,
        Signal::AmbiguousExecution { tool_id, instance, .. }
            if tool_id == "jan" && instance == &short_start)));
    // A scan identifies the running program the same way as its event did.
    let _ = source.snapshot(&AtomicBool::new(false));
    assert!(scan_finds(&mut source, &started));
    drop(fixture);
    arrives(&mut source, ProcessEventKind::Stopped, pid);
    // A second monitor takes the session over, and the first one notices.
    let mut second = EtwSource::new(true).unwrap();
    second.start(Duration::from_secs(60)).unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while source.poll(Duration::from_millis(100)).is_ok() {
        assert!(Instant::now() < until, "the lost session was not noticed");
    }
    source.stop().unwrap();
    // `poll` only fails. The end records the loss, also if nobody polled after it.
    assert_eq!(source.transport_loss(), Some(Loss::TransportFailed));
    // Cleaning up the first one left the second one's session alone.
    second.poll(Duration::from_millis(100)).unwrap();
    // Windows usually reports a start about two seconds late, so only the wait in `stop`
    // catches this one.
    let last = start_copy(false, "jan", "jan-cli.exe");
    second.stop().unwrap();
    assert_eq!(second.transport_loss(), None);
    assert!(second.take_signals().iter().any(|signal| matches!(signal,
        Signal::AmbiguousExecution { instance, .. } if instance.pid == last.child.id())));
}

fn arrives(source: &mut EtwSource, kind: ProcessEventKind, pid: u32) -> ProcessInstance {
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        let event = source.poll(Duration::from_millis(100)).unwrap();
        if let Some(event) = event.filter(|e| e.kind == kind && e.instance.pid == pid) {
            return event.instance;
        }
    }
    panic!("no {kind:?} event of {pid}");
}

/// Whether the source's last scan found exactly this program.
fn scan_finds(source: &mut EtwSource, program: &ProcessInstance) -> bool {
    let scan = source.take_scan().unwrap();
    let mut found = scan.diagnostic.snapshot.observations.iter();
    found.any(|observation| {
        matches!(&observation.kind,
            ObservationKind::Process { instance, .. } if instance == program)
    })
}

fn scan() -> ProcessResult {
    let limits = Limits {
        max_elapsed: Duration::from_secs(10),
        ..Limits::default()
    };
    let request = ProcessRequest::new(true, ScopeId(1), limits).unwrap();
    collect(&request, &AtomicBool::new(false), None)
}

fn controlled_candidate(padded: bool, tool: &str) {
    let _trial = PROCESS_TRIAL.lock().unwrap();
    let mut fixture = start_copy(
        padded,
        tool,
        match tool {
            "codex-cli" => "codex.exe",
            "claude-code" => "claude.exe",
            "chatgpt" => "ChatGPT.exe",
            "ollama" => "ollama app.exe",
            _ => "opencode.exe",
        },
    );
    let result = scan();
    if !result.findings.iter().any(|f|matches!(&f.observation.kind,ObservationKind::Process {instance,..} if instance.pid==fixture.child.id())) {
        println!("NATIVE_FIXTURE_DIAGNOSTIC state={:?} gaps={:?}",result.coverage.state,result.coverage.gaps);
    }
    let finding=result.findings.iter().find(|f|matches!(&f.observation.kind,ObservationKind::Process {instance,..} if instance.pid==fixture.child.id())).expect("controlled candidate must be visible");
    assert_eq!(finding.observation.identity.class, EvidenceClass::Candidate);
    assert_eq!(finding.observation.identity.rule_match, None);
    assert!(
        matches!(&finding.observation.kind,ObservationKind::Process {instance,..} if instance.start_time.is_some())
    );
    let minimized = format!("{result:?}");
    assert!(!minimized.contains(SECRET));
    assert!(!minimized.contains(&fixture.path.to_string_lossy().to_string()));
    let ObservationKind::Process { instance, .. } = &finding.observation.kind else {
        panic!("process fixture")
    };
    assert_eq!(
        result
            .coverage
            .gaps
            .contains(&GapReason::MissingBootIdentity),
        !instance.has_boot_identity()
    );
    // Exercise the release-facing outputs once using the small owned
    // candidate. Padded variants are already checked above for identity.
    if !padded {
        let text = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"))
            .args(["processes", "--consent"])
            .output()
            .unwrap();
        let json = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"))
            .args(["processes", "--consent", "--json"])
            .output()
            .unwrap();
        for output in [&text, &json] {
            assert!(matches!(output.status.code(), Some(0 | 3)));
            for stream in [&output.stdout, &output.stderr] {
                let body = String::from_utf8_lossy(stream);
                assert!(!body.contains(SECRET));
                assert!(!body.contains("process-fixtures"));
            }
        }
        let wire: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        assert_eq!(wire["eligibility"], "NotIssued");
        let findings = wire["findings"].as_array().unwrap();
        let owned = findings
            .iter()
            .find(|finding| finding["process"]["pid"] == fixture.child.id())
            .expect("the public report must include the owned candidate");
        assert_eq!(owned["tool_id"], tool);
        assert_eq!(owned["evidence_class"], "Candidate");
        assert_eq!(owned["action"], "RequestReview");
        assert!(String::from_utf8_lossy(&text.stdout).contains("NotIssued"));
        assert!(fixture.child.try_wait().unwrap().is_none());
    }
}

/// A harmless copy of this test program under another program's file name, and its folder.
fn copy(padded: bool, tool: &str, name: &str) -> (PathBuf, PathBuf) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/process-fixtures")
        .join(format!(
            "{}-{}-{}",
            std::process::id(),
            if padded { "padded" } else { "normal" },
            tool
        ));
    fs::create_dir_all(&path).unwrap();
    let binary = path.join(name);
    fs::copy(std::env::current_exe().unwrap(), &binary).unwrap();
    if padded {
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../catalog/windows-artifacts.json")).unwrap();
        let length = catalog["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["tool_id"] == tool)
            .unwrap()["bytes"]
            .as_u64()
            .unwrap();
        // Preserve the self-built fixture code; a zero-filled PE overlay makes
        // its file size equal the pin without executing any third-party code.
        fs::OpenOptions::new()
            .write(true)
            .open(&binary)
            .unwrap()
            .set_len(length)
            .unwrap();
    }
    (path, binary)
}

fn start_copy(padded: bool, tool: &str, name: &str) -> Fixture {
    start(padded, tool, name, false)
}

/// Runs a copy. Nobody may open one that is `closed`.
fn start(padded: bool, tool: &str, name: &str, closed: bool) -> Fixture {
    let (path, binary) = copy(padded, tool, name);
    let mut command = Command::new(&binary);
    if closed {
        command.env("GUARD_FIXTURE_CLOSED", "1");
    }
    let child = command
        .args([
            "--ignored",
            "--exact",
            "fixture_child",
            SECRET,
            "--nocapture",
        ])
        .env("GUARD_FIXTURE_CHILD", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut fixture = Fixture { child, path };
    let stdout = fixture.child.stdout.take().unwrap();
    let mut ready = false;
    for line in BufReader::new(stdout).lines().take(20) {
        if line.unwrap().contains("GUARD_FIXTURE_READY") {
            ready = true;
            break;
        }
    }
    assert!(ready, "controlled subprocess did not become ready");
    fixture
}
