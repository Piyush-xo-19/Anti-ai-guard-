//! Measures the real program on one computer: docs/m6-plan.md#m63-measurements.
//!
//! The AI programs are stand-ins: harmless copies of this file under the names that the
//! program knows. They show that a known name is noticed, and how fast. They do not show
//! that a real tool has that name.
#![cfg(any(windows, target_os = "linux"))]
#[path = "support/program.rs"]
mod program;
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::connection::{enroll, Client, Join};
use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::screen::{respond, summary};
use anti_ai_guard::session::Signal;
use anti_ai_guard::sync::{message, receive};
use program::{done_with_sudo, Event, Running, PROGRAM};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Every name in docs/process-snapshots.md#known-program-names for this system, by tool.
#[cfg(windows)]
const AI: [(&str, &[&str]); 12] = [
    (
        "codex-cli",
        &[
            "codex.exe",
            "codex-x86_64-pc-windows-msvc.exe",
            "codex-aarch64-pc-windows-msvc.exe",
        ],
    ),
    ("claude-code", &["claude.exe"]),
    ("opencode-unknown-generation", &["opencode.exe"]),
    ("chatgpt", &["ChatGPT.exe"]),
    ("copilot", &["Copilot.exe", "mscopilot.exe"]),
    ("gemini", &["Gemini.exe"]),
    ("perplexity", &["Perplexity.exe"]),
    ("ollama", &["ollama.exe", "ollama app.exe"]),
    ("lm-studio", &["LM Studio.exe", "llmster.exe"]),
    (
        "llama-cpp",
        &["llama-server.exe", "llama-cli.exe", "llama.exe"],
    ),
    ("jan", &["Jan-Desktop.exe", "jan.exe", "jan-cli.exe"]),
    (
        "koboldcpp",
        &[
            "koboldcpp.exe",
            "koboldcpp-nocuda.exe",
            "koboldcpp-oldpc.exe",
            "koboldcpp-arm64.exe",
        ],
    ),
];
#[cfg(target_os = "linux")]
const AI: [(&str, &[&str]); 10] = [
    (
        "codex-cli",
        &[
            "codex",
            "codex-x86_64-unknown-linux-musl",
            "codex-aarch64-unknown-linux-musl",
        ],
    ),
    ("claude-code", &["claude", "claude-desktop"]),
    (
        "opencode-unknown-generation",
        &["opencode", ".opencode", "opencode2-node", ".opencode-node"],
    ),
    ("chatgpt", &["ChatGPT"]),
    ("copilot", &["copilot"]),
    ("ollama", &["ollama"]),
    ("lm-studio", &["lm-studio", "llmster"]),
    ("llama-cpp", &["llama-server", "llama-cli", "llama"]),
    ("jan", &["Jan-Desktop", "jan", "jan-cli"]),
    (
        "koboldcpp",
        &[
            "koboldcpp.sh",
            "koboldcpp-linux-x64",
            "koboldcpp-linux-x64-nocuda",
            "koboldcpp-linux-x64-oldpc",
            "koboldcpp-linux-x64-rocm",
        ],
    ),
];
/// 60 starts: enough that one miss in twenty would rarely stay unseen.
const ROUNDS: usize = 60 / AI.len();
/// What people start while they program. One line names AI tools without starting one.
const ORDINARY: [&str; 27] = [
    "git --version",
    "git status --short",
    "node -e 0",
    "npm --version",
    "python -c pass",
    "pip --version",
    "java -version",
    "javac -version",
    "gcc --version",
    "g++ --version",
    "gdb --version",
    "clang --version",
    "cmake --version",
    "make --version",
    "cargo --version",
    "rustc --version",
    "go version",
    "dotnet --version",
    "php --version",
    "perl --version",
    "ruby --version",
    "powershell -NoProfile -Command exit",
    "pwsh -NoProfile -Command exit",
    "curl --version",
    "tar --version",
    "where cmd",
    "echo claude codex ollama",
];
/// Enough that two false alerts in a hundred would rarely all stay away.
const ORDINARY_STARTS: usize = 149;
const TARGET: Duration = Duration::from_secs(5);
/// Two measurements at the same time would slow each other down.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

#[test]
#[ignore = "only started as a stand-in by the measurement"]
fn stand_in() {
    if std::env::var_os("GUARD_STAND_IN").is_some() {
        let _ = std::io::stdin().read(&mut [0u8; 1]);
    }
}

/// A harmless program under the name of an AI tool.
struct StandIn(Child);

impl StandIn {
    fn start(folder: &Path, name: &str) -> Self {
        let path = folder.join(name);
        if !path.exists() {
            std::fs::copy(std::env::current_exe().unwrap(), &path).unwrap();
        }
        let mut command = Command::new(path);
        command.args(["--ignored", "--exact", "stand_in"]);
        command.env("GUARD_STAND_IN", "1");
        command.stdin(Stdio::piped()).stdout(Stdio::null());
        Self(command.spawn().unwrap())
    }
}

impl Drop for StandIn {
    fn drop(&mut self) {
        // `wait` closes its input first, which ends it.
        let _ = self.0.wait();
    }
}

/// Starts ordinary programs, eight at a time, until enough ran. Returns how many did. A
/// computer needs only some of them.
fn ordinary_work() -> usize {
    let [shell, option] = if cfg!(windows) {
        ["cmd", "/c"]
    } else {
        ["sh", "-c"]
    };
    let (next, ran) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| loop {
                let line = next.fetch_add(1, Ordering::Relaxed);
                let enough = ran.load(Ordering::Relaxed) >= ORDINARY_STARTS;
                if enough || line >= 50 * ORDINARY.len() {
                    return;
                }
                let mut command = Command::new(shell);
                command.args([option, ORDINARY[line % ORDINARY.len()]]);
                command.stdin(Stdio::null());
                if command.output().unwrap().status.success() {
                    ran.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    ran.into_inner()
}

/// Milliseconds of processor time so far, and the most memory in KB.
#[cfg(windows)]
fn cost(program: &Running) -> [u64; 2] {
    let script = format!(
        "$p = Get-Process -Id {}; [long]$p.TotalProcessorTime.TotalMilliseconds; \
         [long]($p.PeakWorkingSet64 / 1KB)",
        program.child.id()
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    let mut numbers = text.lines().map(|line| line.trim().parse().unwrap());
    [numbers.next().unwrap(), numbers.next().unwrap()]
}

/// The same from `/proc`: https://man7.org/linux/man-pages/man5/proc_pid_stat.5.html
#[cfg(target_os = "linux")]
fn cost(program: &Running) -> [u64; 2] {
    let id = program.child.id();
    let [stat, status] = ["stat", "status"]
        .map(|name| std::fs::read_to_string(format!("/proc/{id}/{name}")).unwrap());
    // Behind the name in brackets comes the third field. The 14th and 15th are the time in
    // the program and in the kernel, in hundredths of a second.
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    let times = fields.split(' ').skip(11).take(2);
    let hundredths: u64 = times.map(|time| time.parse::<u64>().unwrap()).sum();
    let most = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let most = most.unwrap().trim().trim_end_matches(" kB");
    [10 * hundredths, most.parse().unwrap()]
}

#[test]
fn the_participant_program_is_quick_exact_and_small() {
    // Live process events need administrator rights and a grant needs a computer without
    // AI tools. CI has both. Only the optimized program is worth measuring.
    if std::env::var_os("CI").is_none() || cfg!(debug_assertions) {
        return;
    }
    let _alone = ONE_AT_A_TIME.lock();
    if done_with_sudo("the_participant_program_is_quick_exact_and_small") {
        return;
    }
    let event = Event::new();
    let sizes =
        || ["laptop.db", "event.db"].map(|name| std::fs::metadata(event.file(name)).unwrap().len());
    let began = Instant::now();
    let participant = event.join();
    participant.wait_for("The check passed.");
    let check = began.elapsed();
    event.decide("GrantVerification");
    participant.wait_for("An organizer verified your session.");
    event.page(&["Verified"]);

    // Ordinary work. The laptop reports every five seconds meanwhile.
    let before = sizes();
    let ordinary = ordinary_work();
    assert!(ordinary >= ORDINARY_STARTS, "only {ordinary} programs ran");
    let line = participant.next_line(TARGET);
    assert_eq!(line, None, "a false alert");
    assert_eq!(sizes(), before, "a quiet session fills the disk");

    // Every line is looked at, so that no alert goes unnoticed. Returns its rest.
    let next = |start: &str| {
        let line = participant.next_line(4 * TARGET);
        let (at, line) = line.unwrap_or_else(|| panic!("missed: {start}"));
        let rest = line.strip_prefix(start);
        (at, rest.unwrap_or_else(|| panic!("{line}")).to_owned())
    };

    let folder = event.file("stand-ins");
    let folder = Path::new(&folder);
    std::fs::create_dir(folder).unwrap();
    let (mut delays, mut shown) = (Vec::new(), Duration::ZERO);
    // Only the start of a run is of a verified session: the first alert ends the verification.
    for round in 0..ROUNDS {
        let all = Instant::now();
        let running = AI.map(|(tool, names)| {
            let began = Instant::now();
            let name = names[round % names.len()];
            (tool, began, StandIn::start(folder, name))
        });
        let mut waiting: Vec<_> = running.iter().collect();
        for _ in AI {
            let (at, rest) = next("A program that looks like ");
            let place = waiting
                .iter()
                .position(|(tool, ..)| rest.starts_with(&format!("{tool} is running.")));
            let (_, started, _) = waiting.swap_remove(place.expect("a false or second alert"));
            delays.push(at.checked_duration_since(*started).expect("a false alert"));
        }
        // The page keeps the earlier rounds, so each tool needs one row more than before.
        let new = |page: &str, tool| page.matches(&format!("<td>{tool}</td></tr>")).count() > round;
        loop {
            let page = event.page(&[]);
            if AI.iter().all(|(tool, _)| new(&page, tool)) {
                break;
            }
            assert!(all.elapsed() < 4 * TARGET, "not on the page: {page}");
            std::thread::sleep(Duration::from_millis(200));
        }
        shown = shown.max(all.elapsed());
        drop(running);
        event.decide("OpenReview");
        next("An organizer is reviewing your session.");
        event.decide("Reinstate");
        next("An organizer closed the review.");
    }
    delays.sort();
    let (typical, slowest) = (delays[delays.len() / 2], delays[delays.len() - 1]);
    let run = began.elapsed();
    let [laptop, organizer] = [&participant, &event.organizer].map(|program| {
        let [busy, memory] = cost(program);
        (100.0 * busy as f64 / run.as_millis() as f64, memory / 1024)
    });
    let after = sizes();
    let changes = 2 + ROUNDS * (AI.len() + 2);
    println!(
        "MEASURED check {check:.1?}, ordinary {ordinary} with 0 alerts, AI {} with typical \
         {typical:.1?} and slowest {slowest:.1?}, screen {shown:.1?}, laptop {:.2}% {} MB, \
         organizer {:.2}% {} MB, files {before:?} to {after:?} bytes with {changes} changes in \
         {run:.0?}",
        delays.len(),
        laptop.0,
        laptop.1,
        organizer.0,
        organizer.1,
    );
    participant.stop();
    participant.wait_for("Monitoring has ended.");
    assert!(slowest <= TARGET && shown <= TARGET, "too slow");
    for (busy, memory) in [laptop, organizer] {
        // Far above what was measured, and still nothing that a person notices.
        assert!(busy < 2.0 && memory < 50, "too heavy");
    }
}

#[test]
fn one_organizer_serves_a_full_hall() {
    const LAPTOPS: usize = 40;
    const MESSAGES: usize = 10;
    // They all share this computer's address, which gets only 16 connections.
    const AT_ONCE: usize = 8;
    let _alone = ONE_AT_A_TIME.lock();
    let (_folder, log) = support::new_log();
    let database = log.with_file_name("event.db");
    let address = support::free();
    let mut organizer = Organizer::create(&database).unwrap();
    let mut laptops: Vec<_> = (0..LAPTOPS)
        .map(|laptop| {
            let file = log.with_file_name(format!("{laptop}.json"));
            let places = [(None, File::create_new(&file).unwrap())];
            let id = enroll(&mut organizer, address, places).unwrap().remove(0);
            let session = AuditedSession::create(&file.with_extension("db"), &id).unwrap();
            (Client::new(&Join::read(&file).unwrap()).unwrap(), session)
        })
        .collect();
    drop(organizer);
    let port = support::free().port().to_string();
    let listen = address.to_string();
    let program = Running::start(
        PROGRAM,
        &[
            "organizer",
            "--database",
            database.to_str().unwrap(),
            "--port",
            &port,
            "--listen",
            &listen,
        ],
    );
    program.wait_for("Laptops connect to");
    let began = Instant::now();
    let slowest = std::thread::scope(|scope| {
        let groups: Vec<_> = laptops
            .chunks_mut(LAPTOPS / AT_ONCE)
            .map(|group| {
                scope.spawn(move || {
                    for (_, session) in group.iter_mut() {
                        let passed = Signal::PreflightPassed { installed: vec![] };
                        session.observe(passed).unwrap();
                    }
                    let mut slowest = Duration::ZERO;
                    for _ in 0..MESSAGES {
                        for (client, session) in group.iter_mut() {
                            let began = Instant::now();
                            let reply = client.exchange(&message(session)).expect("no reply");
                            receive(session, &reply).unwrap();
                            slowest = slowest.max(began.elapsed());
                        }
                    }
                    slowest
                })
            })
            .collect();
        let slowest = groups.into_iter().map(|group| group.join().unwrap());
        slowest.max().unwrap()
    });
    // A laptop sends one message every five seconds.
    let served = (LAPTOPS * MESSAGES) as f64 / began.elapsed().as_secs_f64() * 5.0;
    println!("MEASURED one organizer serves {served:.0} laptops, slowest reply {slowest:.1?}");
    assert!(served >= 200.0 || cfg!(debug_assertions), "too few");
}

/// 100 laptops with 1,000 changes each. An alert must not get lost among those who are fine.
#[test]
fn the_page_of_a_full_hall_is_quick_and_starts_with_the_alerts() {
    if cfg!(debug_assertions) {
        return;
    }
    let _alone = ONE_AT_A_TIME.lock();
    let (_folder, path) = support::new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    for laptop in 0..100 {
        let id = format!("laptop-{laptop}");
        organizer.enroll(&id).unwrap();
        let flagged = laptop % 10 == 9;
        let (status, cause) = if flagged {
            ("ActionRequired", "AmbiguousExecution")
        } else {
            ("NotVerified", "PreflightPassed")
        };
        for before in (0..1000).step_by(100) {
            let changes: Vec<_> = (before + 1..=before + 100)
                .map(|revision| {
                    // Other tools by turns, so that the rows cannot be counted as one.
                    let tool = flagged.then(|| format!("tool-{}", revision % 7));
                    serde_json::json!({
                        "revision": revision, "at_ms": revision * 1000, "status": status,
                        "cause": cause, "alert": flagged && revision % 100 == 1,
                        "tool_id": tool, "rule_id": tool, "installed": null,
                    })
                })
                .collect();
            let message = serde_json::json!({
                "version": 1, "session_id": id, "catalog_version": null,
                "revision": before + 100, "log_failed": false, "status": status,
                "changes": changes,
            });
            organizer.receive(&id, &message.to_string(), 1).unwrap();
        }
    }
    let request = "GET /?key=k HTTP/1.1\r\nHost: 127.0.0.1:1\r\n\r\n";
    let began = Instant::now();
    let page = respond(&mut organizer, request, "k", 1, 1000);
    let took = began.elapsed();
    let size = page.len() / 1024;
    println!("MEASURED the page of 100 laptops takes {took:.1?} and has {size} KB");
    let (top, rest) = page.split_once("<h2>Not verified: 90</h2>").expect(&page);
    assert_eq!(top.matches("<section class=\"attention\">").count(), 10);
    assert!(!rest.contains("<section"));
    assert!(took < Duration::from_secs(1), "too slow");
    let began = Instant::now();
    let page = summary(&organizer).unwrap();
    let (took, size) = (began.elapsed(), page.len() / 1024);
    println!("MEASURED the summary of these laptops takes {took:.1?} and has {size} KB");
    assert_eq!(page.matches("<section").count(), 100);
}
