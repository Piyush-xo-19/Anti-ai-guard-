//! The program is opened without options, as by a double-click:
//! docs/m7-plan.md#m74-start-with-a-double-click.
//!
//! A yes leads to a question of Windows in front of everything else. It is typed here only if
//! the program then cannot go on, or in CI, where the tests have administrator rights already.
#![cfg(windows)]
#[allow(dead_code)] // the full run in `end_to_end.rs` uses the rest
#[path = "support/program.rs"]
mod program;
mod support;

use anti_ai_guard::connection::Join;
use anti_ai_guard::start::with_full_rights;
use program::{Event, Running, JOIN_FILE, PROGRAM};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use support::{new_log, Folder};

/// A folder with a copy of the program and these files.
fn folder(files: &[(&str, &str)]) -> (Folder, PathBuf) {
    let (folder, log) = new_log();
    let program = log.with_file_name("anti-ai-guard.exe");
    std::fs::copy(PROGRAM, &program).unwrap();
    for (name, text) in files {
        std::fs::write(log.with_file_name(name), text).unwrap();
    }
    (folder, program)
}

/// Opens the program in a window of its own, which nobody sees here, and types this. The
/// window has to stay until Enter is pressed. Returns what it said and the exit code.
fn open(program: &Path, options: &[&OsStr], typed: &str) -> (String, Option<i32>) {
    const INVISIBLE_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command.args(options).stdin(Stdio::piped());
    let mut opened = Running::spawn(&mut command, INVISIBLE_WINDOW);
    let mut input = opened.child.stdin.take().unwrap();
    input.write_all(typed.as_bytes()).unwrap();
    opened.wait_for("Press Enter to close this window.");
    std::thread::sleep(Duration::from_millis(300));
    let ended = opened.child.try_wait().unwrap();
    assert!(ended.is_none(), "the window closed by itself");
    input.write_all(b"\n").unwrap();
    opened.read_to_end();
    let code = opened.child.wait().unwrap().code();
    (opened.seen.take().join("\n"), code)
}

fn names(program: &Path) -> Vec<OsString> {
    let files = std::fs::read_dir(program.parent().unwrap()).unwrap();
    let mut names: Vec<_> = files.map(|file| file.unwrap().file_name()).collect();
    names.sort();
    names
}

const ASKS: &str = "Type yes and press Enter if you agree:";

#[test]
fn without_a_yes_nothing_happens() {
    // Reading this file is an error.
    let (_folder, program) = folder(&[("seat-012.json", "not a join file")]);
    let before = names(&program);
    let check = |said: &str| {
        let agreed = said.split_once(ASKS).expect(said).1;
        assert_eq!(agreed.lines().nth(1), Some(NOTHING), "{said}");
        assert!(!said.contains("error"), "{said}");
    };
    const NOTHING: &str = "You did not agree, so nothing was read or sent.";
    for typed in ["no\n", "\n", "y\n", "yes please\n"] {
        let (said, code) = open(&program, &[], typed);
        check(&said);
        assert_eq!(code, Some(0));
    }
    // Nobody is there to answer.
    let said = Command::new(&program).output().unwrap();
    check(&String::from_utf8(said.stdout).unwrap());
    // With a yes it is read.
    let (said, code) = open(&program, &[], "yes\n");
    let error = "could not read the file from the organizers";
    assert!(said.contains(error), "{said}");
    assert_eq!(code, Some(2));
    assert_eq!(names(&program), before);
}

#[test]
fn without_one_join_file_it_says_what_to_do() {
    let none = [
        ("package.json", ""),
        ("seat-012.db", ""),
        ("my-seat-1.json", ""),
    ];
    let several = [("seat-012.json", ""), ("Seat-012 (1).JSON", "")];
    for (files, expected) in [
        (&none[..], "such as seat-012.json, is not here"),
        (&several[..], "there are several files from the organizers"),
    ] {
        let (_folder, program) = folder(files);
        let (said, code) = open(&program, &[], "");
        assert!(said.contains(expected) && !said.contains(ASKS), "{said}");
        assert_eq!(code, Some(2));
    }
}

/// Started as administrator, the program has a window of its own. The last lines stay.
#[test]
fn the_window_waits_when_monitoring_has_ended() {
    let event = Event::new();
    let file = event.file(JOIN_FILE);
    let join = ["join", "--consent", "--duration-secs", "1", "--file"].map(OsStr::new);
    let options = [&join[..], &[&file]].concat();
    let (said, _) = open(Path::new(PROGRAM), &options, "");
    assert!(said.contains("Monitoring has ended."), "{said}");
    // The log is beside the join file, wherever the program was started.
    let id = Join::read(file.as_ref()).unwrap().session_id;
    assert!(said.starts_with(&format!("Session {id}.")), "{said}");
    assert_eq!(names(file.as_ref()), [&format!("{id}.db"), "seat-012.json"]);
}

#[test]
fn a_yes_leads_to_monitoring() {
    if std::env::var_os("CI").is_none() {
        return;
    }
    let event = Event::new();
    let file = event.file(JOIN_FILE);
    let program = Path::new(&file).with_file_name("anti-ai-guard.exe");
    std::fs::copy(PROGRAM, &program).unwrap();
    let id = Join::read(Path::new(&file)).unwrap().session_id;
    // A second double-click goes on with the same log.
    for times in 1..=2 {
        let mut opened = Running::spawn(Command::new(&program).stdin(Stdio::piped()), 0);
        let mut input = opened.child.stdin.take().unwrap();
        input.write_all(b"yes\n").unwrap();
        opened.wait_for(ASKS);
        opened.wait_for(&format!("Session {id}."));
        opened.wait_for("The check passed.");
        event.page(&["Seat 12 ", "Preflight passed"]);
        opened.stop();
        opened.wait_for("Monitoring has ended.");
        opened.read_to_end();
        let expected = ["anti-ai-guard.exe", &format!("{id}.db"), "seat-012.json"];
        assert_eq!(names(&program), expected, "start {times}");
    }
}

/// What Windows is asked for after a yes. In CI it has nothing to ask the person.
#[test]
fn windows_starts_the_program_with_every_option_whole() {
    if std::env::var_os("CI").is_none() {
        return;
    }
    let (_folder, program) = folder(&[]);
    let place = program.with_file_name("a folder of its own");
    std::fs::create_dir(&place).unwrap();
    let [database, file] = ["event.db", "laptop.json"].map(|name| place.join(name));
    let enroll = [
        "enroll",
        "--new",
        "--address",
        "127.0.0.1:8471",
        "--database",
    ];
    let mut options: Vec<OsString> = enroll.map(Into::into).into();
    options.extend([database.into(), "--out".into(), file.clone().into()]);
    assert!(with_full_rights(&program, &options));
    // While it runs, Windows does not let its file go.
    let end = Instant::now() + Duration::from_secs(60);
    while Join::read(&file).is_err() || std::fs::remove_file(&program).is_err() {
        assert!(
            Instant::now() < end,
            "it did not start, or not with these options"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
