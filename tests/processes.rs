#![cfg(windows)]
//! Controlled self-built process fixture only; no genuine assistant is launched.
use anti_ai_guard::runtime::etw::EtwSource;
use anti_ai_guard::runtime::source::{EventSource, WmiSource};
use anti_ai_guard::runtime::{Loss, LossReporting, ProcessEventKind, SourceError};
use anti_ai_guard::session::Signal;
use anti_ai_guard::{model::*, processes::*};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

// Collectors retain no-delete image guards. Keep these owned process trials
// separate so a neighboring test cannot still hold a guard during cleanup.
static PROCESS_TRIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
const SECRET: &str = "fixture-private-token-7c6";

#[test]
#[ignore = "only launched as a controlled subprocess by the native fixture test"]
fn fixture_child() {
    if std::env::var_os("GUARD_FIXTURE_CHILD").is_none() {
        return;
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
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/process-fixtures");
        assert!(self.path.starts_with(base));
        // Windows can still read the file of a program that just ended.
        let until = Instant::now() + Duration::from_secs(20);
        while let Err(error) = fs::remove_dir_all(&self.path) {
            assert!(Instant::now() < until, "{error}");
            std::thread::sleep(Duration::from_millis(100));
        }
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
    let arrives = |source: &mut EtwSource, kind, pid| {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            let event = source.poll(Duration::from_millis(100)).unwrap();
            if let Some(event) = event.filter(|e| e.kind == kind && e.instance.pid == pid) {
                return event.instance;
            }
        }
        panic!("no {kind:?} event of {pid}");
    };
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
    let scan = source.take_scan().unwrap();
    assert!(scan
        .diagnostic
        .snapshot
        .observations
        .iter()
        .any(|observation| {
            matches!(&observation.kind,
            ObservationKind::Process { instance, .. } if instance == &started)
        }));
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
    let request = ProcessRequest::new(
        true,
        ScopeId(1),
        Limits {
            max_elapsed: Duration::from_secs(10),
            ..Limits::default()
        },
    )
    .unwrap();
    let result = collect(&request, &AtomicBool::new(false), None);
    if !result.findings.iter().any(|f|matches!(&f.observation.kind,ObservationKind::Process {instance,..} if instance.pid==fixture.child.id())) {
        println!("NATIVE_FIXTURE_DIAGNOSTIC state={:?} gaps={:?}",result.coverage.state,result.coverage.gaps);
    }
    let finding=result.findings.iter().find(|f|matches!(&f.observation.kind,ObservationKind::Process {instance,..} if instance.pid==fixture.child.id())).expect("controlled current-session candidate must be visible");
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

/// Run a harmless copy of this test program under another program's file name.
fn start_copy(padded: bool, tool: &str, name: &str) -> Fixture {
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
    let child = Command::new(&binary)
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
