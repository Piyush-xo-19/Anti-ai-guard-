#![cfg(target_os = "linux")]
//! The real program on a real Linux. Copies of this test program stand in for the tools.
//! Other accounts and containers need administrator rights, so this runs only on the
//! computers of CI.
#[allow(dead_code)] // the full run in `end_to_end.rs` uses the rest
#[path = "support/program.rs"]
mod program;
mod support;

use anti_ai_guard::connection::Join;
use anti_ai_guard::model::{ObservationKind, ProcessInstance};
use anti_ai_guard::runtime::{source::EventSource, LiveSource, ProcessEventKind};
use anti_ai_guard::session::Signal;
use program::{Event, Running, JOIN_FILE};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::MetadataExt;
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

/// To tell its version, the file of a tool is read, but at most 1 GiB in one scan.
#[test]
fn a_tool_is_also_found_if_its_file_is_too_much_to_read() {
    let Some(folder) = Folder::new(&["codex"]) else {
        return;
    };
    // As large as the known version, but another program.
    let catalog: Value = serde_json::from_str(include_str!("../catalog/artifacts.json")).unwrap();
    let mut pins = catalog["artifacts"].as_array().unwrap().iter();
    let pin = pins.find(|pin| pin["os"] == "linux" && pin["tool_id"] == "codex-cli");
    let size = pin.unwrap()["bytes"].as_u64().unwrap();
    let file = fs::OpenOptions::new()
        .write(true)
        .open(folder.path.join("codex"));
    file.unwrap().set_len(size).unwrap();
    for (programs, state, gaps) in [
        (1, "Inspected", json!([])),
        (4, "Partial", json!(["BudgetExceeded"])),
    ] {
        let _running: Vec<_> = (0..programs).map(|_| folder.start("./codex")).collect();
        let report = folder.report("sudo", "processes");
        let collector = &report["collectors"][0];
        assert_eq!(collector["state"], state, "{report}");
        assert_eq!(collector["gaps"], gaps, "{report}");
        let findings = report["findings"].as_array().unwrap();
        assert_eq!(findings.len(), programs, "{report}");
        for finding in findings {
            assert_eq!(finding["tool_id"], "codex-cli");
            assert_eq!(finding["action"], "RequestReview");
            assert_eq!(finding.get("artifact_rule_id"), None);
        }
    }
}

/// A program has the number of its first thread, which can end before the others.
#[test]
fn a_tool_runs_until_its_last_thread_ends() {
    let Some(folder) = Folder::new(&[]) else {
        return;
    };
    let python = Path::new("/usr/bin/python3");
    let copy = folder.path.join("codex");
    fs::copy(python, &copy).unwrap();
    // Known by the name that it gives itself, and by its file alone.
    for (file, name) in [(python, "codex"), (copy.as_path(), "other")] {
        let tool = format!(
            "import ctypes, threading, time\n\
            threading.Thread(target=time.sleep, args=[60]).start()\n\
            open('/proc/self/comm', 'w').write('{name}')\n\
            ctypes.CDLL(None).pthread_exit(None)"
        );
        let mut tool = Command::new(file).args(["-c", &tool]).spawn().unwrap();
        let stat = format!("/proc/{}/stat", tool.id());
        assert!((0..500).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            let stat = fs::read_to_string(&stat).unwrap();
            stat.contains(&format!("({name}) Z "))
        }));
        let report = folder.report("sudo", "processes");
        tool.kill().unwrap();
        tool.wait().unwrap();
        assert_eq!(tools(&report), ["codex-cli"].into(), "{report}");
        assert_eq!(report["findings"][0]["action"], "RequestReview", "{report}");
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

/// The command that the program itself names, in a terminal, as a participant types it.
#[test]
fn one_command_in_a_terminal_asks_and_then_monitors_until_the_terminal_closes() {
    let Some(tools) = Folder::new(&["ollama"]) else {
        return;
    };
    // `sudo` has a PATH of its own, but this one counts.
    fs::write(tools.path.join("codex"), "").unwrap();
    let folders = format!(
        "{}:{}",
        tools.path.display(),
        std::env::var("PATH").unwrap()
    );
    let event = Event::new();
    let file = PathBuf::from(event.file(JOIN_FILE));
    let folder = file.parent().unwrap();
    fs::copy(program::PROGRAM, folder.join("anti-ai-guard")).unwrap();
    let id = Join::read(&file).unwrap().session_id;
    let log = folder.join(format!("{id}.db"));
    let said = |line: &str| {
        let output = shell(folder, line).output().unwrap();
        let text = [output.stdout, output.stderr].concat();
        String::from_utf8(text).unwrap()
    };
    // Without the rights, it says how to start it.
    let error = said("./anti-ai-guard");
    let command = error.split("Start it so: ").nth(1).expect(&error).trim();
    let guide = include_str!("../docs/guide-participant.md");
    assert!(guide.lines().any(|line| line.trim() == command), "{error}");
    // Without a yes, it does nothing. Without one file from the organizers, it does not ask.
    let no = said(&format!("echo no | {command}"));
    assert!(
        no.contains("nothing was read or sent") && !log.exists(),
        "{no}"
    );
    let [other, away] = ["seat-013.json", "12.json"].map(|name| folder.join(name));
    fs::write(&other, "").unwrap();
    assert!(said(command).contains("several files"));
    fs::remove_file(&other).unwrap();
    fs::rename(&file, &away).unwrap();
    assert!(said(command).contains("is not here"));
    fs::rename(&away, &file).unwrap();

    // `script` is a terminal for the command.
    let open = || {
        let mut terminal = Command::new("script");
        let terminal = terminal.args(["-qfc", command, "/dev/null"]);
        let terminal = terminal.env("PATH", &folders);
        let terminal = terminal.current_dir(folder).stdin(Stdio::piped());
        let mut terminal = Running::spawn(terminal, 0);
        let mut keys = terminal.child.stdin.take().unwrap();
        terminal.wait_for("Type yes and press Enter");
        keys.write_all(b"yes\n").unwrap();
        terminal.wait_for(&format!("Session {id}."));
        terminal.wait_for("The check passed.");
        (terminal, keys)
    };
    let (terminal, _keys) = open();
    event.page(&["Seat 12 ", "Preflight passed", "Installed: ", "codex-cli"]);
    // Someone closes the terminal. The program still tells the organizers, and ends by itself.
    drop(terminal);
    event.page(&["Participant stopped"]);
    let ended = "timeout 10 sh -c 'while pgrep --full --exact ./anti-ai-guard; do sleep 0.1; done'";
    assert!(shell(folder, ended).status().unwrap().success());
    let owner = |path: &Path| {
        let file = fs::metadata(path).unwrap();
        (file.uid(), file.gid())
    };
    assert_eq!(owner(&log), owner(&file));

    // The same command goes on with the same log. An alert rings, and Ctrl+C ends it.
    let (terminal, mut keys) = open();
    let _running = tools.start("./ollama");
    terminal.wait_for("A program that looks like ollama is running.");
    event.page(&["ollama"]);
    keys.write_all(b"\x03").unwrap();
    // The terminal shows the keys too.
    terminal.wait_for("^CMonitoring has ended.");
    terminal.read_to_end();
    let lines = terminal.seen.take().join("\n");
    assert_eq!(lines.matches('\x07').count(), 1, "{lines}");
    let files = fs::read_dir(folder).unwrap();
    let files: BTreeSet<_> = files.map(|file| file.unwrap().path()).collect();
    let expected = ["anti-ai-guard", "seat-012.json"].map(|name| folder.join(name));
    assert_eq!(files, expected.into_iter().chain([log]).collect());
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
    // Apart from itself, and from the libraries that every program needs.
    let opened = || -> BTreeSet<String> {
        let opened = fs::read_to_string(folder.path.join("opened")).unwrap();
        // After a pause in which another thread was busy, only the answer of a call comes.
        let calls = opened.lines().filter(|line| !line.contains(" resumed>"));
        let paths = calls.filter_map(|line| line.split('"').nth(1));
        let paths = paths.filter(|path| path.starts_with('/') && !path.contains(".so"));
        let general = |path: &str| {
            let number = |part| match str::parse::<u32>(part) {
                Ok(_) => "N",
                Err(_) => part,
            };
            path.split('/').map(number).collect::<Vec<_>>().join("/")
        };
        paths.map(general).collect()
    };
    for (command, scan) in [
        ("processes", ""),
        ("monitor --processes --duration-secs 1", "/latest_snapshot"),
    ] {
        let report = folder.report(watched, command);
        let found = tools(report.pointer(scan).unwrap());
        assert_eq!(found, ["claude-code"].into(), "{report}");
        let opened = opened();
        assert!(opened.is_subset(&listed), "{command}: {opened:?}");
    }
    // Before the yes, a participant's program looks only at the names beside it.
    let event = Event::new();
    let [file, log] = [JOIN_FILE, "laptop.db"].map(|name| PathBuf::from(event.file(name)));
    let beside = file.parent().unwrap();
    fs::copy(program::PROGRAM, beside.join("anti-ai-guard")).unwrap();
    let started = format!("echo no | {watched} '{}/anti-ai-guard'", beside.display());
    let output = folder.shell(&started).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("nothing was read or sent"), "{output:?}");
    let mut before = opened();
    assert!(before.remove(beside.to_str().unwrap()), "{before:?}");
    before.remove(beside.join("anti-ai-guard").to_str().unwrap());
    let own = ["/proc/self/exe", "/proc/self/maps"].map(String::from);
    assert_eq!(before, own.into());

    // The session has both of them in it, and its own two files.
    let join = format!(
        "{watched} ./guard join --consent --duration-secs 2 --file '{}' --log '{}' \
            --bin-root '{}'",
        file.display(),
        log.display(),
        folder.path.display()
    );
    let output = folder.shell(&join).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("looks like claude-code"), "{output:?}");
    event.page(&["claude-code", "Monitoring ended"]);
    let mut opened = opened();
    opened.retain(|path| !log.starts_with(path) && !path.starts_with(log.to_str().unwrap()));
    for named in [&file, &folder.path] {
        assert!(opened.remove(named.to_str().unwrap()), "{opened:?}");
    }
    opened.append(&mut before);
    assert_eq!(opened, listed);

    // Without the rights, the same command goes on with the same log, and says what to do.
    let output = folder.shell(&join.replace(watched, "")).output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("Start this with sudo."), "{output:?}");
}
