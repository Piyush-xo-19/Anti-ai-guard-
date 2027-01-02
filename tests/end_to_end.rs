//! The whole product on one computer: the real program enrolls a laptop, runs the
//! organizer and joins as a participant, who is checked, verified and then flagged for
//! running a program that looks like a local AI runtime. The organizer settles it as
//! docs/guide-organizer.md says. Then everything that was stored and shown is searched for
//! what docs/privacy.md says is never there.
//!
//! Live process events need administrator rights, and a grant needs a computer on which
//! no AI tool runs. CI has both. Elsewhere the test stops once the check has arrived.
#![cfg(windows)]
#[path = "support/program.rs"]
mod program;
mod support;

use program::{Event, Running, JOIN_FILE, PROGRAM};
use std::ffi::{c_void, OsStr};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use support::{free, new_log};

/// In the folders of the tools that are found, and in the options of the running one.
const PRIVATE: &str = "private-7c6";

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

/// Whether the message for an alert is there, in front of the other windows.
fn message_in_front() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
        fn GetWindowLongW(window: *mut c_void, index: i32) -> i32;
    }
    const STYLE: i32 = -20;
    const IN_FRONT: i32 = 8;
    let title: Vec<u16> = "Anti-AI Guard\0".encode_utf16().collect();
    // SAFETY: the title ends with a zero. Without a window, the second call is not made.
    unsafe {
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        !window.is_null() && GetWindowLongW(window, STYLE) & IN_FRONT != 0
    }
}

#[test]
fn a_participant_is_checked_verified_flagged_and_let_back_in() {
    let mut event = Event::new();
    // A tool that is installed but does not run, and an entry that cannot be searched.
    let tools = event.file(&format!("{PRIVATE}-tools"));
    std::fs::create_dir(&tools).unwrap();
    std::fs::write(Path::new(&tools).join("claude.cmd"), "").unwrap();
    event.path = std::env::join_paths([OsStr::new("not-absolute"), &tools]).unwrap();
    let participant = event.join();
    participant.wait_for("Session laptop-");
    // The check arrives: the organizer now knows a status for the laptop.
    let arrived = event.page(&["<td>"]);
    assert!(arrived.contains("Seat 12 <small>laptop-"));
    let search = |page: &str, participant: &Running| {
        assert_nothing_private("the page", page.as_bytes());
        for line in participant.seen.borrow().iter() {
            assert_nothing_private("a line for the participant", line.as_bytes());
        }
        for line in event.organizer.seen.borrow().iter() {
            assert_nothing_private("a line for the organizers", line.as_bytes());
        }
        for name in [JOIN_FILE, "laptop.db", "event.db"] {
            assert_nothing_private(name, &std::fs::read(event.file(name)).unwrap());
        }
    };
    if std::env::var_os("CI").is_none() {
        // No line is waited for after this, so all that have come can be taken.
        while participant.next_line(Duration::ZERO).is_some() {}
        search(&arrived, &participant);
        return;
    }
    search(&arrived, &participant);
    participant.wait_for("The check passed.");
    assert!(arrived.contains("Preflight passed"));
    assert!(arrived.contains("Installed: claude-code"));
    event.decide("GrantVerification");
    participant.wait_for("An organizer verified your session.");
    assert!(traces().contains("Anti-AI Guard"));

    // A harmless program under the name of a local AI runtime: a second copy of this
    // product, serving an empty event of its own.
    let private = event.file(PRIVATE);
    let private = Path::new(&private);
    std::fs::create_dir(private).unwrap();
    let fixture = private.join("ollama.exe");
    std::fs::copy(PROGRAM, &fixture).unwrap();
    let start_ollama = || {
        let (port, database) = (free().port().to_string(), free().port().to_string());
        let database = private.join(database);
        let text = OsStr::new;
        let options = [
            text("organizer"),
            text("--new"),
            text("--database"),
            database.as_os_str(),
            text("--port"),
            text(&port),
        ];
        Running::start(&fixture, &options)
    };
    let mut ollama = start_ollama();
    participant.wait_for("A program that looks like ollama is running.");
    // The organizers hear it: the line ends with the bell of the terminal.
    let line = event.organizer.wait_for("Seat 12 (laptop-");
    assert!(
        line.ends_with("): Ambiguous execution, ollama\x07"),
        "{line:?}"
    );
    let flagged = event.page(&["Action required", "Open a review", "ollama"]);
    search(&flagged, &participant);
    event.decide("OpenReview");
    participant.wait_for("An organizer is reviewing your session.");
    event.decide("Reinstate");
    participant.wait_for("An organizer closed the review.");
    participant.stop();
    participant.wait_for("Monitoring has ended.");
    // Whatever it still prints as it ends.
    participant.read_to_end();
    search(&flagged, &participant);
    // It left the program alone, and nothing of its own behind.
    assert!(ollama.child.try_wait().unwrap().is_none());
    assert!(!traces().contains("Anti-AI Guard"));
    drop(ollama);

    let again = event.join();
    again.wait_for("The check passed.");
    event.decide("GrantVerification");
    again.wait_for("An organizer verified your session.");
    again.stop();
    again.wait_for("You stopped monitoring.");
    again.wait_for("Monitoring has ended.");
    let stopped = event.page(&["Participant stopped"]);
    let line = event.organizer.wait_for("Seat 12 (laptop-");
    assert!(line.ends_with("): Participant stopped\x07"), "{line:?}");
    again.read_to_end();
    search(&stopped, &again);
    assert!(!traces().contains("Anti-AI Guard"));

    // Only in a window, as people start it, does it show an alert in front of the other
    // windows. Nobody closes that message here, and the run goes on to its end. The second
    // `cmd` shares the window, which therefore closes without someone who presses Enter.
    assert!(!message_in_front());
    let _ollama = start_ollama();
    let [file, log] = [JOIN_FILE, "laptop.db"].map(|name| event.file(name));
    let (file, log) = (file.to_str().unwrap(), log.to_str().unwrap());
    let join = format!("join --consent --duration-secs 5 --file \"{file}\" --log \"{log}\"");
    let mut window = Command::new("cmd")
        .raw_arg(format!(
            "/c start /wait \"\" cmd /c \"\"{PROGRAM}\" {join}\""
        ))
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(60);
    while !message_in_front() {
        assert!(Instant::now() < end, "no message in front");
        std::thread::sleep(Duration::from_millis(100));
    }
    event.page(&["Monitoring ended"]);
    window.wait().unwrap();

    // Afterwards, the page about the whole event.
    event.organizer.stop();
    event.organizer.read_to_end();
    let page = event.file("event.html");
    let mut summary = Command::new(PROGRAM);
    summary.args(["summary", "--database"]);
    summary.arg(event.file("event.db")).arg("--out").arg(&page);
    assert!(summary.status().unwrap().success());
    let page = std::fs::read_to_string(page).unwrap();
    assert_nothing_private("the summary", page.as_bytes());
    for expected in [
        "With an alert: Seat 12 <small>laptop-",
        "Installed: claude-code",
        "Ambiguous execution",
        "ollama",
        "Open review",
        "Reinstate",
        "Participant stopped",
        "Monitoring ended",
    ] {
        assert!(page.contains(expected), "no {expected} in {page}");
    }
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
