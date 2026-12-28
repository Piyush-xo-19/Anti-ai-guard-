//! The whole product on one computer: the real program enrolls a laptop, runs the
//! organizer and joins as a participant, who is checked, verified and then flagged for
//! running a program that looks like a local AI runtime. The organizer settles it as
//! docs/guide-organizer.md says. Then everything that was stored and shown is searched for
//! what docs/privacy.md says is never there.
//!
//! Live process events need administrator rights, and a grant needs a computer on which
//! no AI tool runs. CI has both. Elsewhere the test stops once the check has arrived.
#![cfg(windows)]
mod support;

use std::cell::RefCell;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use support::new_log;

const PROGRAM: &str = env!("CARGO_BIN_EXE_anti-ai-guard");
const PATIENCE: Duration = Duration::from_secs(60);
/// In the folders of the tools that are found, and in the options of the running one.
const PRIVATE: &str = "private-7c6";

#[link(name = "kernel32")]
extern "system" {
    fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
}

/// A started program, the lines that it prints, and those already looked at. Stopped when
/// the test ends.
struct Running(Child, Receiver<String>, RefCell<Vec<String>>);

impl Running {
    fn start(program: impl AsRef<OsStr>, args: &[&OsStr]) -> Self {
        Self::spawn(Command::new(program).args(args))
    }

    fn spawn(command: &mut Command) -> Self {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // A group of its own, so that `stop` reaches nothing else.
            .creation_flags(0x200)
            .spawn()
            .unwrap();
        let (send, lines) = mpsc::channel();
        let outputs: [Box<dyn Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        for output in outputs {
            let send = send.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let _ = send.send(line);
                }
            });
        }
        Self(child, lines, RefCell::default())
    }

    /// The first line from now on that starts so.
    fn wait_for(&self, start: &str) -> String {
        let mut seen = self.2.borrow_mut();
        let end = Instant::now() + PATIENCE;
        while let Ok(line) = self
            .1
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            seen.push(line.clone());
            if line.starts_with(start) {
                return line;
            }
        }
        panic!("no line starting with {start:?}; got {seen:#?}");
    }

    /// Takes the rest of what it prints, until it has ended.
    fn read_to_end(&self) {
        loop {
            match self.1.recv_timeout(PATIENCE) {
                Ok(line) => self.2.borrow_mut().push(line),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("it has not ended"),
            }
        }
    }

    /// Ctrl+Break, which the program treats like Ctrl+C. Only this one can be sent to a
    /// single group.
    fn stop(&self) {
        // SAFETY: plain numbers. The group is the program that was started here.
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(1, self.0.id()) }, 0);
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

/// Fails if a text holds the user, the computer, or the mark.
fn assert_nothing_private(name: &str, text: &[u8]) {
    // A name can be stored in UTF-8, or in UTF-16 from an even or an odd byte.
    let wide = |text: &[u8]| {
        let (pairs, _) = text.as_chunks::<2>();
        let units: Vec<_> = pairs.iter().map(|two| u16::from_le_bytes(*two)).collect();
        String::from_utf16_lossy(&units)
    };
    let narrow = String::from_utf8_lossy(text).into_owned();
    let odd = text.get(1..).unwrap_or_default();
    let readings = [narrow, wide(text), wide(odd)].map(|text| text.to_lowercase());
    let person = ["USERNAME", "COMPUTERNAME"].map(|name| std::env::var(name).ok());
    for private in person.into_iter().flatten().chain([PRIVATE.into()]) {
        let private = private.to_lowercase();
        let found = readings.iter().any(|text| text.contains(&private));
        assert!(!found, "{private} is in {name}");
    }
}

#[test]
#[should_panic(expected = "is in the text")]
fn a_mark_is_found_in_wide_letters_at_an_odd_place() {
    let wide = PRIVATE.to_uppercase();
    let wide = wide.encode_utf16().flat_map(u16::to_le_bytes);
    let text: Vec<u8> = std::iter::once(b'x').chain(wide).collect();
    assert_nothing_private("the text", &text);
}

/// `logman` fails when any trace ends while it lists them, so this asks again.
fn traces() -> String {
    let list = || Command::new("logman").args(["query", "-ets"]).output();
    let mut lists = std::iter::repeat_with(|| list().unwrap()).take(20);
    let list = lists.find(|list| list.status.success());
    String::from_utf8_lossy(&list.expect("logman fails").stdout).into_owned()
}

#[test]
fn a_participant_is_checked_verified_flagged_and_let_back_in() {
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
    let tools = folder.join(format!("{PRIVATE}-tools"));
    std::fs::create_dir(&tools).unwrap();
    std::fs::write(tools.join("claude.cmd"), "").unwrap();
    let path = std::env::join_paths([Path::new("not-absolute"), &tools]).unwrap();
    let join = || {
        Running::spawn(
            Command::new(PROGRAM)
                .args(["join", "--consent", "--include-path", "--file"])
                .arg(&join_file)
                .arg("--log")
                .arg(file("laptop.db"))
                .env("PATH", &path),
        )
    };
    let participant = join();
    participant.wait_for("Session laptop-");
    // The check arrives: the organizer now knows a status for the laptop.
    let arrived = page(screen, key, &["<td>"]);
    let search = |page: &str, participant: &Running| {
        assert_nothing_private("the page", page.as_bytes());
        for line in participant.2.borrow().iter() {
            assert_nothing_private("a line for the participant", line.as_bytes());
        }
        for name in ["join.json", "laptop.db", "event.db"] {
            assert_nothing_private(name, &std::fs::read(file(name)).unwrap());
        }
    };
    if std::env::var_os("CI").is_none() {
        // No line is waited for after this, so all that have come can be taken.
        participant.2.borrow_mut().extend(participant.1.try_iter());
        search(&arrived, &participant);
        return;
    }
    search(&arrived, &participant);
    participant.wait_for("The check passed.");
    assert!(arrived.contains("Preflight passed"));
    assert!(arrived.contains("Installed: claude-code"));
    let decide = |decision: &str| {
        let offered = page(screen, key, &[&format!("value=\"{decision}\"")]);
        let body = format!(
            "key={key}&session={}&seen={}&decision={decision}",
            field(&offered, "session"),
            field(&offered, "seen")
        );
        let request = format!(
            "POST /decide HTTP/1.1\r\nHost: 127.0.0.1:{screen}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        assert!(http(screen, request).starts_with("HTTP/1.1 303"));
    };
    decide("GrantVerification");
    participant.wait_for("An organizer verified your session.");
    assert!(traces().contains("Anti-AI Guard"));

    // A harmless program under the name of a local AI runtime: a second copy of this
    // product, serving an empty event of its own.
    let private = Path::new(folder).join(PRIVATE);
    std::fs::create_dir(&private).unwrap();
    let fixture = private.join("ollama.exe");
    std::fs::copy(PROGRAM, &fixture).unwrap();
    let port = free().port().to_string();
    let mut ollama = Running::start(
        &fixture,
        &[
            text("organizer"),
            text("--new"),
            text("--database"),
            private.join("other.db").as_os_str(),
            text("--port"),
            text(&port),
        ],
    );
    participant.wait_for("A program that looks like ollama is running.");
    let flagged = page(screen, key, &["Action required", "Open a review", "ollama"]);
    search(&flagged, &participant);
    decide("OpenReview");
    participant.wait_for("An organizer is reviewing your session.");
    decide("Reinstate");
    participant.wait_for("An organizer closed the review.");
    participant.stop();
    participant.wait_for("Monitoring has ended.");
    // Whatever it still prints as it ends.
    participant.read_to_end();
    search(&flagged, &participant);
    // It left the program alone, and nothing of its own behind.
    assert!(ollama.0.try_wait().unwrap().is_none());
    assert!(!traces().contains("Anti-AI Guard"));
    drop(ollama);

    let again = join();
    again.wait_for("The check passed.");
    decide("GrantVerification");
    again.wait_for("An organizer verified your session.");
    again.stop();
    again.wait_for("You stopped monitoring.");
    again.wait_for("Monitoring has ended.");
    let stopped = page(screen, key, &["Participant stopped"]);
    again.read_to_end();
    search(&stopped, &again);
    assert!(!traces().contains("Anti-AI Guard"));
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
