//! A laptop and an organizer talking over this computer's own address, with the real
//! session log and organizers' store.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::connection::{serve, Client, Join};
use anti_ai_guard::organizer::{now_ms, Organizer};
use anti_ai_guard::session::{OrganizerDecision, SessionStatus, Signal};
use anti_ai_guard::sync::{message, receive};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::{new_log, Folder};

const ID: &str = "laptop-1";

struct Event {
    _folder: Folder,
    log: std::path::PathBuf,
    organizer: Arc<Mutex<Organizer>>,
    join: Join,
}

/// An event with one enrolled laptop, its organizer listening on this computer only.
/// Listening on the network would make Windows ask to change the firewall.
fn event() -> Event {
    let (folder, log) = new_log();
    let mut organizer = Organizer::create(&log.with_file_name("event.db")).unwrap();
    let token = organizer.enroll(ID).unwrap();
    let (certificate, _) = organizer.identity().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let join = Join::new(address, ID.into(), token, &certificate);
    let organizer = Arc::new(Mutex::new(organizer));
    let served = organizer.clone();
    std::thread::spawn(move || serve(listener, served));
    Event {
        _folder: folder,
        log,
        organizer,
        join,
    }
}

/// The join file as the laptop reads it, after one change.
fn changed(join: &Join, change: impl FnOnce(&mut Join)) -> Client {
    let mut copy: Join = serde_json::from_str(&serde_json::to_string(join).unwrap()).unwrap();
    change(&mut copy);
    Client::new(&copy).unwrap()
}

#[test]
fn a_check_and_a_grant_cross_the_encrypted_connection() {
    let event = event();
    let client = changed(&event.join, |_| {});
    let mut laptop = AuditedSession::create(&event.log, ID).unwrap();
    laptop
        .observe(Signal::PreflightPassed { installed: vec![] })
        .unwrap();
    let reply = client.exchange(&message(&laptop)).unwrap();
    receive(&mut laptop, &reply).unwrap();
    assert!(laptop.pending().is_empty());

    let now = now_ms();
    let mut organizer = event.organizer.lock().unwrap();
    let seen = &organizer.sessions(now).unwrap()[0];
    assert_eq!(seen.status, Some(SessionStatus::NotVerified));
    assert!(seen.current);
    organizer
        .decide(ID, 1, OrganizerDecision::GrantVerification, now)
        .unwrap();
    drop(organizer);
    let reply = client.exchange(&message(&laptop)).unwrap();
    receive(&mut laptop, &reply).unwrap();
    assert_eq!(laptop.session().status(), SessionStatus::Verified);
}

#[test]
fn a_stranger_gets_no_reply_and_stores_nothing() {
    let event = event();
    let laptop = AuditedSession::create(&event.log, ID).unwrap();
    let report = message(&laptop);
    let wrong_token = changed(&event.join, |join| join.token = "0".repeat(32));
    let unknown = changed(&event.join, |join| join.session_id = "laptop-2".into());
    // Another event's certificate: the organizer is not the one that the laptop trusts.
    let (_folder, path) = new_log();
    let other = Organizer::create(&path).unwrap().identity().unwrap().0;
    let other = Join::new(
        event.join.address,
        ID.into(),
        event.join.token.clone(),
        &other,
    );
    let other = Client::new(&other).unwrap();
    for client in [wrong_token, unknown, other] {
        assert_eq!(client.exchange(&report), None);
    }
    // Without encryption nothing is read either.
    let mut plain = TcpStream::connect(event.join.address).unwrap();
    plain.write_all(b"\x00\x00\x00\x02{}").unwrap();
    plain.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = Vec::new();
    let _ = plain.read_to_end(&mut answer);
    assert!(!answer.windows(7).any(|bytes| bytes == b"version"));

    let organizer = event.organizer.lock().unwrap();
    assert_eq!(organizer.sessions(0).unwrap()[0].status, None);
    let mut join: Join =
        serde_json::from_str(&serde_json::to_string(&event.join).unwrap()).unwrap();
    join.version = 2;
    assert!(Client::new(&join).is_err());
    join.version = 1;
    join.certificate = "not hex".into();
    assert!(Client::new(&join).is_err());
}

#[test]
fn silent_connections_keep_only_their_own_address_out_and_only_while_they_last() {
    let event = event();
    let client = changed(&event.join, |_| {});
    let report = message(&AuditedSession::create(&event.log, ID).unwrap());
    // The laptop has the same address here.
    let crowd: Vec<_> = (0..16)
        .map(|_| TcpStream::connect(event.join.address).unwrap())
        .collect();
    assert_eq!(client.exchange(&report), None);
    drop(crowd);
    let limit = Instant::now() + Duration::from_secs(5);
    while client.exchange(&report).is_none() {
        assert!(Instant::now() < limit);
    }
}

#[test]
fn the_commands_enroll_a_laptop_and_take_its_message() {
    let (_folder, log) = new_log();
    let database = log.with_file_name("event.db");
    let file = log.with_file_name("join.json");
    // Free ports on this computer only, so that Windows has nothing to ask about.
    // Both are held at once, so that they differ.
    let free = [(), ()].map(|()| TcpListener::bind("127.0.0.1:0").unwrap());
    let [laptops, screen] = free.map(|listener| listener.local_addr().unwrap());
    let screen = screen.port();
    let command = |name: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"));
        command.arg(name).arg("--database").arg(&database);
        command
    };
    let address = laptops.to_string();
    let enroll = || {
        let mut command = command("enroll");
        command.args(["--address", &address, "--out"]).arg(&file);
        command
    };
    let enrolled = enroll().arg("--new").output().unwrap();
    assert!(enrolled.status.success(), "{enrolled:?}");
    // A join file is never written over.
    assert_eq!(enroll().output().unwrap().status.code(), Some(2));
    // An address where it cannot listen: there is no screen to open either.
    let taken = TcpListener::bind(laptops).unwrap();
    let screen = screen.to_string();
    let refused = command("organizer")
        .args(["--port", &screen, "--listen", &address])
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
    assert!(refused.stdout.is_empty(), "{refused:?}");
    drop(taken);

    let mut organizer = command("organizer")
        .args(["--port", &screen, "--listen", &address])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(organizer.stdout.take().unwrap()).lines();
    // Laptops can connect once the screen's address is printed.
    let ready = lines.any(|line| line.unwrap().starts_with("Organizer screen:"));
    let join = Join::read(&file).unwrap();
    let laptop = AuditedSession::create(&log, &join.session_id).unwrap();
    let reply = Client::new(&join).unwrap().exchange(&message(&laptop));
    organizer.kill().unwrap();
    organizer.wait().unwrap();
    assert!(ready && reply.unwrap().contains(&join.session_id));
}

/// A second try would find what a failed one left behind.
#[test]
fn one_command_enrolls_a_room_and_a_failed_one_leaves_nothing() {
    let (_folder, log) = new_log();
    let at = |name: &str| log.with_file_name(name);
    let run = |args: &[&str], out: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"));
        command.arg(args[0]).args(["--new", "--database"]);
        command.arg(at("event.db")).args(&args[1..]);
        if !out.is_empty() {
            command.arg("--out").arg(at(out));
        }
        command.output().unwrap()
    };
    let room = |out| {
        run(
            &["enroll", "--address", "127.0.0.1:8471", "--seats", "1-3"],
            out,
        )
    };
    let left = || {
        let mut left: Vec<_> = std::fs::read_dir(log.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        left
    };
    let before = left();

    // The name of the last seat is taken.
    std::fs::create_dir(at("taken")).unwrap();
    let mine = at("taken").join("seat-003.json");
    std::fs::write(&mine, "mine").unwrap();
    assert_eq!(room("taken").status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine");
    assert_eq!(std::fs::read_dir(at("taken")).unwrap().count(), 1);
    std::fs::remove_dir_all(at("taken")).unwrap();
    // One file cannot be the event and a join file.
    let both = ["enroll", "--address", "127.0.0.1:8471"];
    assert_eq!(run(&both, "event.db").status.code(), Some(2));
    // The port is in use.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = taken.local_addr().unwrap().port().to_string();
    assert_eq!(
        run(&["organizer", "--port", &port], "").status.code(),
        Some(2)
    );
    // An event that is there already stays as it is, and the new folder goes.
    std::fs::write(at("event.db"), "").unwrap();
    assert_eq!(room("seats").status.code(), Some(2));
    std::fs::remove_file(at("event.db")).unwrap();
    assert_eq!(left(), before);

    let enrolled = room("seats");
    assert!(enrolled.status.success(), "{enrolled:?}");
    assert!(enrolled.stdout.starts_with(b"Enrolled seats 1 to 3."));
    let known = Organizer::open(&at("event.db"))
        .unwrap()
        .sessions(0)
        .unwrap();
    assert_eq!(known.len(), 3);
    for (session, seat) in known.iter().zip(1..) {
        let file = at("seats").join(format!("seat-{seat:03}.json"));
        let join = Join::read(&file).unwrap();
        assert_eq!((&join.session_id, Some(seat)), (&session.id, session.seat));
    }
}
