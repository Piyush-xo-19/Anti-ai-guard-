//! The real program on one computer: an event with its organizer and one participant.

use super::support::{free, new_log, Folder};
use anti_ai_guard::platform::with_sudo;
use std::cell::RefCell;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_anti-ai-guard");
const PATIENCE: Duration = Duration::from_secs(60);
/// The join file of the participant, beside the event's file.
pub const JOIN_FILE: &str = "seats/seat-012.json";

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
}

/// CI's Windows gives every test administrator rights. On CI's Linux, this starts a test once
/// more with `sudo`, and says that it did.
pub fn done_with_sudo(test: &str) -> bool {
    if cfg!(windows) || std::env::var_os("CI").is_none() || with_sudo() {
        return false;
    }
    let mut again = Command::new("sudo");
    let again = again
        .args(["env", "CI=1"])
        .arg(std::env::current_exe().unwrap());
    let output = again.args(["--exact", test, "--show-output"]).output();
    let output = output.unwrap();
    let said = String::from_utf8_lossy(&output.stdout);
    println!("{said}");
    assert!(said.contains("1 passed"), "{test} failed with sudo");
    true
}

/// A started program and the lines that it prints. Stopped when the test ends.
pub struct Running {
    pub child: Child,
    lines: Receiver<(Instant, String)>,
    pub seen: RefCell<Vec<String>>,
}

impl Running {
    pub fn start(program: impl AsRef<OsStr>, args: &[impl AsRef<OsStr>]) -> Self {
        Self::spawn(Command::new(program).args(args), 0)
    }

    /// `window` is for Windows only.
    pub fn spawn(command: &mut Command, window: u32) -> Self {
        // A group of its own, so that `stop` reaches nothing else.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(command, 0x200 | window);
        #[cfg(not(windows))]
        let _ = window;
        let command = command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let (send, lines) = mpsc::channel();
        let outputs: [Box<dyn Read + Send>; 2] = [
            Box::new(child.stdout.take().unwrap()),
            Box::new(child.stderr.take().unwrap()),
        ];
        for output in outputs {
            let send = send.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let _ = send.send((Instant::now(), line));
                }
            });
        }
        let seen = RefCell::default();
        Self { child, lines, seen }
    }

    /// The next line and when it came, if one comes in time.
    pub fn next_line(&self, patience: Duration) -> Option<(Instant, String)> {
        let (at, line) = self.lines.recv_timeout(patience).ok()?;
        self.seen.borrow_mut().push(line.clone());
        Some((at, line))
    }

    /// The first line from now on that starts so. A terminal can ring just before it.
    pub fn wait_for(&self, start: &str) -> String {
        let end = Instant::now() + PATIENCE;
        while let Some((_, line)) = self.next_line(end.saturating_duration_since(Instant::now())) {
            if line.trim_start_matches('\x07').starts_with(start) {
                return line;
            }
        }
        panic!("no line starting with {start:?}; got {:#?}", self.seen);
    }

    /// Takes the rest of what it prints, until it has ended.
    #[allow(dead_code)] // the measurements never read to the end
    pub fn read_to_end(&self) {
        loop {
            match self.lines.recv_timeout(PATIENCE) {
                Ok((_, line)) => self.seen.borrow_mut().push(line),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("it has not ended"),
            }
        }
    }

    /// Ctrl+C. On Windows it is Ctrl+Break, which the program treats the same: only this one
    /// can be sent to a single group.
    pub fn stop(&self) {
        // SAFETY: plain numbers. The group is the program that was started here.
        #[cfg(windows)]
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(1, self.child.id()) }, 0);
        // SAFETY: plain numbers. Nobody has waited for the program yet, so it still has this one.
        #[cfg(unix)]
        assert_eq!(
            unsafe { libc::kill(self.child.id() as i32, libc::SIGINT) },
            0
        );
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An event with one enrolled laptop and a running organizer.
pub struct Event {
    pub organizer: Running,
    /// PATH of the participant's laptop. At first the one of this computer.
    pub path: OsString,
    screen: u16,
    key: String,
    log: PathBuf,
    // Last, so that the organizer has closed its files when the folder goes.
    _folder: Folder,
}

impl Event {
    pub fn new() -> Self {
        let (folder, log) = new_log();
        let (laptops, screen) = (free().to_string(), free().port());
        let database = log.with_file_name("event.db");
        let enrolled = Command::new(PROGRAM)
            .args(["enroll", "--new", "--address", &laptops, "--database"])
            .arg(&database)
            .args(["--seats", "12", "--out"])
            .arg(log.with_file_name("seats"))
            .output()
            .unwrap();
        assert!(enrolled.status.success(), "{enrolled:?}");
        let port = screen.to_string();
        let text = OsStr::new;
        let organizer = Running::start(
            PROGRAM,
            &[
                text("organizer"),
                text("--database"),
                database.as_os_str(),
                text("--port"),
                text(&port),
                text("--listen"),
                text(&laptops),
            ],
        );
        let address = organizer.wait_for("Organizer screen:");
        let key = address.split("?key=").nth(1).unwrap().into();
        Self {
            organizer,
            path: std::env::var_os("PATH").unwrap_or_default(),
            screen,
            key,
            log,
            _folder: folder,
        }
    }

    pub fn file(&self, name: &str) -> OsString {
        self.log.with_file_name(name).into()
    }

    /// Starts the participant's program with the guide's command, and with a log of a known
    /// name. The same call again continues the session.
    pub fn join(&self) -> Running {
        Running::spawn(
            Command::new(PROGRAM)
                .args(["join", "--consent", "--include-path", "--file"])
                .arg(self.file(JOIN_FILE))
                .arg("--log")
                .arg(self.file("laptop.db"))
                .env("PATH", &self.path),
            0,
        )
    }

    fn http(&self, request: String) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", self.screen)).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    /// The organizer's page, once it shows all of `expected`.
    pub fn page(&self, expected: &[&str]) -> String {
        let (key, port) = (&self.key, self.screen);
        let end = Instant::now() + PATIENCE;
        loop {
            let page = self.http(format!(
                "GET /?key={key} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"
            ));
            if expected.iter().all(|text| page.contains(text)) {
                return page;
            }
            let said = &self.organizer.seen;
            assert!(Instant::now() < end, "no {expected:?} in {page}; {said:?}");
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Presses a button of the page, once it is there.
    pub fn decide(&self, decision: &str) {
        let page = self.page(&[&format!("value=\"{decision}\"")]);
        let body = format!(
            "key={}&session={}&seen={}&decision={decision}",
            self.key,
            field(&page, "session"),
            field(&page, "seen")
        );
        let press = |body: String| {
            self.http(format!(
                "POST /decide HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {}\r\n\r\n{body}",
                self.screen,
                body.len()
            ))
        };
        let asked = press(body.clone());
        assert!(asked.contains("name=\"sure\""), "{asked}");
        let answer = press(body + "&sure=yes");
        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
    }
}

/// The value of the first hidden field of that name.
fn field<'a>(page: &'a str, name: &str) -> &'a str {
    let start = format!("name=\"{name}\" value=\"");
    let rest = &page[page.find(&start).unwrap() + start.len()..];
    &rest[..rest.find('"').unwrap()]
}
