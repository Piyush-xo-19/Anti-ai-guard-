//! The whole product on one computer: the real program enrolls a laptop, runs the
//! organizer and joins as a participant, who is checked, verified and then flagged for
//! running a program that looks like a local AI runtime.
//!
//! Live process events need administrator rights, and a grant needs a computer on which
//! no AI tool runs. CI has both. Elsewhere the test stops once the check has arrived.
#![cfg(windows)]
mod support;

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use support::new_log;

const PROGRAM: &str = env!("CARGO_BIN_EXE_anti-ai-guard");
const PATIENCE: Duration = Duration::from_secs(60);

/// A started program and the lines that it prints. Stopped when the test ends.
struct Running(Child, Receiver<String>);

impl Running {
    fn start(program: impl AsRef<OsStr>, args: &[&OsStr]) -> Self {
        Self::spawn(Command::new(program).args(args))
    }

    fn spawn(command: &mut Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let (send, lines) = mpsc::channel();
        let output = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        Self(child, lines)
    }

    /// The first line from now on that starts so.
    fn wait_for(&self, start: &str) -> String {
        let mut seen = Vec::new();
        let end = Instant::now() + PATIENCE;
        while let Ok(line) = self
            .1
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            if line.starts_with(start) {
                return line;
            }
            seen.push(line);
        }
        panic!("no line starting with {start:?}; got {seen:#?}");
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn http(port: u16, request: String) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// The organizer's page, once it shows all of `expected`.
fn page(port: u16, key: &str, expected: &[&str]) -> String {
    let end = Instant::now() + PATIENCE;
    loop {
        let request = format!("GET /?key={key} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
        let page = http(port, request);
        if expected.iter().all(|text| page.contains(text)) {
            return page;
        }
        assert!(Instant::now() < end, "no {expected:?} in {page}");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// The value of the first hidden field of that name.
fn field<'a>(page: &'a str, name: &str) -> &'a str {
    let start = format!("name=\"{name}\" value=\"");
    let rest = &page[page.find(&start).unwrap() + start.len()..];
    &rest[..rest.find('"').unwrap()]
}

#[test]
fn a_participant_is_checked_verified_and_flagged() {
    let (_folder, log) = new_log();
    let folder = log.parent().unwrap();
    let file = |name: &str| folder.join(name).into_os_string();
    // Ports on this computer only, so that Windows has nothing to ask about.
    let free = || {
        TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
    };
    let (laptops, screen) = (free().to_string(), free().port());
    let database = file("event.db");
    let join_file = file("join.json");
    let text = OsStr::new;
    let enrolled = Command::new(PROGRAM)
        .args(["enroll", "--new", "--address", &laptops, "--database"])
        .arg(&database)
        .arg("--out")
        .arg(&join_file)
        .output()
        .unwrap();
    assert!(enrolled.status.success(), "{enrolled:?}");
    let port = screen.to_string();
    let organizer = Running::start(
        PROGRAM,
        &[
            text("organizer"),
            text("--database"),
            &database,
            text("--port"),
            text(&port),
            text("--listen"),
            text(&laptops),
        ],
    );
    let address = organizer.wait_for("Organizer screen:");
    let key = address.split("?key=").nth(1).unwrap();
    // A tool that is installed but does not run, and an entry that cannot be searched.
    let tools = folder.join("tools");
    std::fs::create_dir(&tools).unwrap();
    std::fs::write(tools.join("claude.cmd"), "").unwrap();
    let path = std::env::join_paths([Path::new("not-absolute"), &tools]).unwrap();
    let participant = Running::spawn(
        Command::new(PROGRAM)
            .args(["join", "--consent", "--include-path", "--file"])
            .arg(&join_file)
            .arg("--log")
            .arg(file("laptop.db"))
            .args(["--duration-secs", "30"])
            .env("PATH", path),
    );
    participant.wait_for("Session laptop-");
    // The check arrives: the organizer now knows a status for the laptop.
    let arrived = page(screen, key, &["<td>"]);
    if std::env::var_os("CI").is_none() {
        return;
    }
    participant.wait_for("The check passed.");
    assert!(arrived.contains("Preflight passed"));
    assert!(arrived.contains("Installed: claude-code"));
    let ready = page(screen, key, &["value=\"GrantVerification\""]);
    let body = format!(
        "key={key}&session={}&seen={}&decision=GrantVerification",
        field(&ready, "session"),
        field(&ready, "seen")
    );
    let request = format!(
        "POST /decide HTTP/1.1\r\nHost: 127.0.0.1:{screen}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    assert!(http(screen, request).starts_with("HTTP/1.1 303"));
    participant.wait_for("An organizer verified your session.");

    // A harmless program under the name of a local AI runtime: a second copy of this
    // product, serving an empty event of its own.
    let fixture = Path::new(folder).join("ollama.exe");
    std::fs::copy(PROGRAM, &fixture).unwrap();
    let port = free().port().to_string();
    let ollama = Running::start(
        &fixture,
        &[
            text("organizer"),
            text("--new"),
            text("--database"),
            &file("other.db"),
            text("--port"),
            text(&port),
        ],
    );
    participant.wait_for("A program that looks like ollama is running.");
    page(screen, key, &["Action required", "Open a review", "ollama"]);
    drop(ollama);
    participant.wait_for("Monitoring has ended.");
}

#[test]
fn the_participant_command_needs_consent_and_a_join_file() {
    let run = |args: &[&str]| Command::new(PROGRAM).args(args).output().unwrap();
    let no_consent = run(&["join", "--file", "join.json", "--log", "laptop.db"]);
    assert_eq!(no_consent.status.code(), Some(2));
    let (_folder, log) = new_log();
    let missing = log.with_file_name("no-join-file.json");
    let log = log.with_file_name("never-made.db");
    let (missing, log_name) = (missing.to_str().unwrap(), log.to_str().unwrap());
    let output = run(&["join", "--consent", "--file", missing, "--log", log_name]);
    assert_eq!(output.status.code(), Some(2));
    assert!(!log.exists());
}
