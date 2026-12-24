//! A laptop and an organizer talking over this computer's own address, with the real
//! session log and organizers' store.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::connection::{serve, Client, Join};
use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::session::{OrganizerDecision, SessionStatus, Signal};
use anti_ai_guard::sync::{message, receive};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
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

    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let now = now.as_millis() as u64;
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
