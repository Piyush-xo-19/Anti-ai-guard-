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

use program::{free, Event, Running, PROGRAM};
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use support::new_log;

/// In the folders of the tools that are found, and in the options of the running one.
const PRIVATE: &str = "private-7c6";

/// Fails if a text holds the user, the computer, or the mark.
fn assert_nothing_private(name: &str, text: &[u8]) {
    let small = |byte: &u8| char::from(byte.to_ascii_lowercase());
    let text: String = text.iter().map(small).collect();
    let person = ["USERNAME", "COMPUTERNAME"].map(|name| std::env::var(name).ok());
    for private in person.into_iter().flatten().chain([PRIVATE.into()]) {
        let private = private.to_lowercase();
        let wide: String = private.chars().flat_map(|letter| [letter, '\0']).collect();
        let found = text.contains(&private) || text.contains(&wide);
        assert!(!found, "{private} is in {name}");
    }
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
    let search = |page: &str, participant: &Running| {
        assert_nothing_private("the page", page.as_bytes());
        for line in participant.seen.borrow().iter() {
            assert_nothing_private("a line for the participant", line.as_bytes());
        }
        for name in ["join.json", "laptop.db", "event.db"] {
            assert_nothing_private(name, &std::fs::read(event.file(name)).unwrap());
        }
    };
    search(&arrived, &participant);
    if std::env::var_os("CI").is_none() {
        return;
    }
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
    let port = free().port().to_string();
    let text = OsStr::new;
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
    let flagged = event.page(&["Action required", "Open a review", "ollama"]);
    search(&flagged, &participant);
    event.decide("OpenReview");
    participant.wait_for("An organizer is reviewing your session.");
    event.decide("Reinstate");
    participant.wait_for("An organizer closed the review.");
    participant.stop();
    participant.wait_for("Monitoring has ended.");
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
