#![cfg(target_os = "linux")]
//! The real program on a real Linux. Copies of this test program stand in for the tools.
//! Other accounts and containers need administrator rights, so this runs only on the
//! computers of CI.

use anti_ai_guard::model::{ObservationKind, ProcessInstance};
use anti_ai_guard::runtime::{source::EventSource, LiveSource, ProcessEventKind};
use anti_ai_guard::session::Signal;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{atomic::AtomicBool, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A scan finds the stand-ins of every test, so there is one test at a time.
static TRIAL: Mutex<()> = Mutex::new(());

/// Waits like a tool until its input ends.
#[test]
#[ignore = "only started as a program by the tests below"]
fn stand_in() {
    if let Ok(name) = std::env::var("GUARD_NEW_NAME") {
        fs::write("/proc/self/comm", name).unwrap();
    }
    std::io::stdout().write_all(b"READY\n").unwrap();
    let _ = std::io::stdin().read(&mut [0]);
}

/// A folder that every account can enter, with the program and a stand-in for each name.
struct Folder {
    path: PathBuf,
    _trial: MutexGuard<'static, ()>,
}

impl Folder {
    /// None on a computer where a test may not become administrator.
    fn new(stand_ins: &[&str]) -> Option<Self> {
        std::env::var_os("CI")?;
        let _trial = TRIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let path = std::env::temp_dir().join(format!("guard-linux-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_anti-ai-guard"), path.join("guard")).unwrap();
        for name in stand_ins {
            fs::copy(std::env::current_exe().unwrap(), path.join(name)).unwrap();
        }
        Some(Self { path, _trial })
    }

    fn shell(&self, line: &str) -> Command {
        shell(&self.path, line)
    }

    fn start(&self, stand_in: &str) -> StandIn {
        start(&self.path, stand_in)
    }

    /// An image with a stand-in, made of files that are here already. Nothing is downloaded.
    fn container(&self) {
        let image = "tar -chf - ollama $(ldd ollama | grep -o '/lib[^ ]*') \
            | sudo docker import - guard-stand-in";
        assert!(self.shell(image).status().unwrap().success());
    }

    /// What the program reports, and with which commands around it.
    fn report(&self, around: &str, command: &str) -> Value {
        let line = format!("{around} ./guard {command} --consent --json");
        let output = self.shell(&line).output().unwrap();
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{line}: {output:?}"))
    }
}

fn shell(folder: &Path, line: &str) -> Command {
    let mut command = Command::new("sh");
    command.args(["-c", line]).current_dir(folder);
    command
}

fn start(folder: &Path, stand_in: &str) -> StandIn {
    let line = format!("{stand_in} --ignored --exact stand_in --nocapture");
    let mut command = shell(folder, &line);
    let command = command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = command.spawn().unwrap();
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut said = String::new();
    while !said.ends_with("READY\n") {
        said.clear();
        assert_ne!(output.read_line(&mut said).unwrap(), 0, "{line}");
    }
    StandIn { child, output }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct StandIn {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.output.read_to_end(&mut vec![]);
        let _ = self.child.wait();
    }
}

fn tools(report: &Value) -> BTreeSet<&str> {
    let findings = report["findings"].as_array().unwrap().iter();
    findings.map(|f| f["tool_id"].as_str().unwrap()).collect()
}

/// Ollama has an account of its own, and many people run it in Docker.
#[test]
fn programs_of_another_account_and_in_a_container_are_found() {
    let Some(folder) = Folder::new(&["claude", "ollama"]) else {
        return;
    };
    folder.container();
    let _running = [
        folder.start("sudo -u nobody ./claude"),
        folder.start("sudo docker run --rm -i guard-stand-in /ollama"),
    ];
    // Without the rights, it has the names, but it cannot tell which files the programs are.
    for (around, mode, state, gaps) in [
        ("sudo", "ElevatedDiagnostic", "Inspected", json!([])),
        ("", "StandardUser", "Partial", json!(["AccessDenied"])),
    ] {
        let report = folder.report(around, "processes");
        assert_eq!(report["platform"]["os"], "Linux");
        assert_eq!(report["platform"]["inspection_mode"], mode);
        assert_eq!(tools(&report), ["claude-code", "ollama"].into());
        let collector = &report["collectors"][0];
        assert_eq!(collector["state"], state, "{report}");
        assert_eq!(collector["gaps"], gaps, "{report}");
    }
}

#[test]
fn where_programs_are_hidden_it_does_not_say_that_it_saw_all() {
    let Some(folder) = Folder::new(&[]) else {
        return;
    };
    let container = "sudo unshare --pid --fork --mount-proc";
    let wsl = "sudo unshare --mount sh -c 'echo 6.6.87.2-microsoft-standard-WSL2 > wsl && \
        mount --bind wsl /proc/sys/kernel/osrelease && \"$@\"' sh";
    let hidden = "sudo unshare --mount sh -c \
        'mount -t proc -o hidepid=2 proc /proc && sudo -u nobody \"$@\"' sh";
    let monitor = "monitor --processes --duration-secs 5";
    for (around, gap) in [
        (container, "Unsupported"),
        (wsl, "Unsupported"),
        (hidden, "AccessDenied"),
    ] {
        let report = folder.report(around, "processes");
        let collector = &report["collectors"][0];
        assert_eq!(collector["state"], "Unavailable", "{around}: {report}");
        assert_eq!(collector["gaps"], json!([gap]), "{around}");
        let report = folder.report(around, monitor);
        assert_eq!(report["source_error"], gap, "{around}: {report}");
    }
    // Without the rights, it does not say that it watches either. Those for the messages
    // alone are not enough, because they do not show which files the programs are.
    for before in ["true", "sudo setcap cap_net_admin=ep guard"] {
        assert!(folder.shell(before).status().unwrap().success());
        let report = folder.report("", monitor);
        assert_eq!(report["source_error"], "AccessDenied", "{report}");
        assert_eq!(report["complete"], false, "{report}");
    }
}

/// The next start or end of a known program.
fn hears(source: &mut LiveSource, kind: ProcessEventKind) -> ProcessInstance {
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if let Some(event) = source.poll(Duration::from_millis(100)).unwrap() {
            assert_eq!(event.kind, kind);
            return event.instance;
        }
    }
    panic!("no {kind:?} within five seconds");
}

fn hears_start(source: &mut LiveSource, tool: &str) -> ProcessInstance {
    let started = hears(source, ProcessEventKind::Started);
    let signals = source.take_signals();
    let [Signal::AmbiguousExecution { tool_id, .. }] = &signals[..] else {
        panic!("{tool}: {signals:?}");
    };
    assert_eq!(tool_id, tool);
    started
}

#[test]
#[ignore = "only started as administrator by the test below"]
fn live_events() {
    let here = Path::new(".");
    let before = start(here, "./claude");
    let mut source = LiveSource::new(true).unwrap();
    source.start().unwrap();
    // It ran already, so only the scan can have told of it.
    source.snapshot(&AtomicBool::new(false)).unwrap();
    drop(before);
    hears(&mut source, ProcessEventKind::Stopped);
    for (line, tool) in [
        ("./claude", "claude-code"),
        ("GUARD_NEW_NAME=claude ./other", "claude-code"),
        ("sudo -u nobody ./claude", "claude-code"),
        ("docker run --rm -i guard-stand-in /ollama", "ollama"),
    ] {
        let program = start(here, line);
        let started = hears_start(&mut source, tool);
        // A scan identifies it the same way.
        source.snapshot(&AtomicBool::new(false)).unwrap();
        let scan = source.take_scan().unwrap();
        let mut seen = scan.diagnostic.snapshot.observations.iter();
        assert!(seen.any(|seen| matches!(&seen.kind,
            ObservationKind::Process { instance, .. } if *instance == started)));
        drop(program);
        let ended = hears(&mut source, ProcessEventKind::Stopped);
        assert_eq!(ended, started, "{line}");
    }
    // A tool can take the place of another one. The system calls that the same program.
    let both = "./codex -c 'sleep 0.1; exec ./llama -c \"sleep 0.1; :\"'";
    assert!(shell(here, both).status().unwrap().success());
    let first = hears_start(&mut source, "codex-cli");
    assert_eq!(hears_start(&mut source, "llama-cpp"), first);
    assert_eq!(hears(&mut source, ProcessEventKind::Stopped), first);
    // Unlike on Windows, a second monitor does not take over.
    let mut second = LiveSource::new(true).unwrap();
    second.start().unwrap();
    second.stop().unwrap();

    // 2,000 ordinary programs, between them 200 tools that end at once and 10 that stay.
    let run = |program| {
        let _ = Command::new(program)
            .stderr(Stdio::null())
            .status()
            .unwrap();
    };
    let flood = std::thread::spawn(move || {
        let mut staying = vec![];
        for round in 0..2000 {
            run("/bin/true");
            if round % 10 == 0 {
                run("./jan");
            }
            if round % 200 == 0 {
                staying.push((Instant::now(), start(here, "./claude")));
            }
        }
        for (since, _running) in staying {
            std::thread::sleep(Duration::from_secs(1).saturating_sub(since.elapsed()));
        }
    });
    let mut found = BTreeMap::new();
    let mut count = |signals: Vec<Signal>| {
        for signal in signals {
            let Signal::AmbiguousExecution { tool_id, .. } = signal else {
                panic!("{signal:?}");
            };
            *found.entry(tool_id).or_insert(0) += 1;
        }
    };
    while !flood.is_finished() {
        source.poll(Duration::from_millis(100)).unwrap();
        count(source.take_signals());
    }
    flood.join().unwrap();
    // Nobody waits for the event of this one.
    run("./opencode");
    source.stop().unwrap();
    count(source.take_signals());
    println!("SAY {found:?}, {} too short to read", source.too_short());
    assert_eq!(source.transport_loss(), None);
    assert_eq!(found["claude-code"], 10);
    assert_eq!(found["opencode-unknown-generation"], 1);
    assert!(found["jan"] >= 190);
}

#[test]
fn every_start_is_heard_of_also_in_a_flood_of_programs() {
    let Some(folder) = Folder::new(&["claude", "ollama", "other"]) else {
        return;
    };
    folder.container();
    for (program, names) in [
        ("/bin/true", ["jan", "opencode"]),
        ("/bin/sh", ["codex", "llama"]),
    ] {
        for name in names {
            fs::copy(program, folder.path.join(name)).unwrap();
        }
    }
    let tests = std::env::current_exe().unwrap();
    let line = format!(
        "sudo {} --ignored --exact live_events --nocapture",
        tests.display()
    );
    let output = folder.shell(&line).output().unwrap();
    print!("{}", String::from_utf8_lossy(&output.stdout));
    assert!(output.status.success(), "{output:?}");
}

/// For a while, nobody reads the messages of the kernel.
#[test]
fn held_up_it_notices_what_it_missed_and_looks_at_everything_again() {
    let Some(folder) = Folder::new(&["claude"]) else {
        return;
    };
    for (renames, seconds, loss, error) in [
        // Every new name is a message. These are more than the queue can hold.
        (40_000, "0", json!("QueueOverflow"), json!("QueueOverflow")),
        // Nobody can tell what this program was, and it was there for long enough.
        (0, "1.5", json!("SourceReported"), json!("Failed")),
        // These fit into the queue, and a program that ends at once is no AI tool in use.
        (12_000, "0", Value::Null, Value::Null),
    ] {
        // The shell between them, because `sudo` stops together with the program that it
        // started.
        let monitor = "sudo sh -c './guard monitor --processes --duration-secs 5 --consent \
            --json; exit $?'";
        let monitor = folder.shell(monitor).stdout(Stdio::piped()).spawn();
        // It listens once its socket is there.
        let hold = "until grep -q \" 11 *$(pgrep -x guard) *00000001\" /proc/net/netlink; \
            do sleep 0.1; done; sleep 0.5; sudo pkill -STOP -x guard";
        assert!(folder.shell(hold).status().unwrap().success());
        for _ in 0..renames {
            fs::write("/proc/self/comm", "other").unwrap();
        }
        let gone = folder.shell(&format!("sleep {seconds}")).status();
        assert!(gone.unwrap().success());
        let _running = folder.start("./claude");
        let go_on = folder.shell("sudo pkill -CONT -x guard").status();
        assert!(go_on.unwrap().success());
        let output = monitor.unwrap().wait_with_output().unwrap();
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["source"], "process-connector");
        assert_eq!(report["loss"], loss, "{report}");
        assert_eq!(report["source_error"], error, "{report}");
        assert_eq!(report["health_at_stop"], "Healthy", "{report}");
        assert_eq!(report["complete"], loss.is_null(), "{report}");
        if loss.is_null() {
            assert_eq!(report["generations"], 1, "{report}");
            assert_eq!(report["received_events"], "1", "{report}");
            assert_ne!(report["too_short_to_read"], "0", "{report}");
        } else {
            assert_eq!(report["generations"], 2, "{report}");
            assert_eq!(tools(&report["latest_snapshot"]), ["claude-code"].into());
        }
    }
}

#[test]
fn it_opens_exactly_the_files_that_the_privacy_page_names() {
    let Some(folder) = Folder::new(&["claude"]) else {
        return;
    };
    let _running = folder.start("./claude");
    let page = include_str!("../docs/privacy.md");
    let (_, listed) = page.split_once("## What it reads on Linux").unwrap();
    let words = listed.split('`').map(String::from);
    let listed: BTreeSet<String> = words.filter(|word| word.starts_with('/')).collect();
    let watched = "sudo strace --follow-forks --trace=%file --output=opened";
    for (command, scan) in [
        ("processes", ""),
        ("monitor --processes --duration-secs 1", "/latest_snapshot"),
    ] {
        let report = folder.report(watched, command);
        let found = tools(report.pointer(scan).unwrap());
        assert_eq!(found, ["claude-code"].into(), "{report}");
        let opened = fs::read_to_string(folder.path.join("opened")).unwrap();
        let opened: BTreeSet<String> = opened
            .lines()
            // Only the answer of a call that another thread interrupted.
            .filter(|line| !line.contains(" resumed>"))
            .filter_map(|line| line.split('"').nth(1))
            // Itself, a file that is open already, and the libraries that every program needs.
            .filter(|path| path.starts_with('/') && !path.contains(".so"))
            .map(|path| {
                let number = |part| match str::parse::<u32>(part) {
                    Ok(_) => "N",
                    Err(_) => part,
                };
                path.split('/').map(number).collect::<Vec<_>>().join("/")
            })
            .collect();
        assert_eq!(opened, listed, "{command}");
    }
}
