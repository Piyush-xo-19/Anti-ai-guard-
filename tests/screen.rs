//! The organizers' screen, with the real agent code as the laptop.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::screen::{new_key, respond, serve};
use anti_ai_guard::session::{OrganizerDecision, SessionStatus, Signal};
use anti_ai_guard::sync::{message, receive};
use serde_json::json;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use support::new_log;

const ID: &str = "example <session>";
const KEY: &str = "0123456789abcdef";
const NOW: u64 = 1_000_000;

fn get(organizer: &mut Organizer, path: &str) -> String {
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:8470\r\n\r\n");
    respond(organizer, &request, KEY, 8470, NOW)
}

/// Presses a button and says yes on the page that asks.
fn post(organizer: &mut Organizer, body: &str) -> String {
    press(organizer, &format!("{body}&sure=yes"))
}

fn press(organizer: &mut Organizer, body: &str) -> String {
    let request = format!(
        "POST /decide HTTP/1.1\r\nHost: localhost:8470\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    respond(organizer, &request, KEY, 8470, NOW)
}

/// The laptop sends what it has, and takes the reply.
fn exchange(organizer: &mut Organizer, laptop: &mut AuditedSession) {
    exchange_at(organizer, laptop, NOW);
}

fn exchange_at(organizer: &mut Organizer, laptop: &mut AuditedSession, now: u64) {
    let reply = organizer.receive(ID, &message(laptop), now).unwrap();
    receive(laptop, &reply).unwrap();
}

#[test]
fn only_this_computer_with_the_key_gets_in() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    organizer.enroll(ID).unwrap();
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
    assert!(page.contains("Content-Security-Policy: default-src 'none'"));
    assert!(page.contains("example &lt;session&gt;") && !page.contains(ID));
    for path in ["/", "/?key=", "/?key=wrong"] {
        assert!(
            get(&mut organizer, path).starts_with("HTTP/1.1 403"),
            "{path}"
        );
    }
    // Another site's name that points at this computer is refused.
    for host in ["example.org:8470", "127.0.0.1:1", ""] {
        let request = format!("GET /?key={KEY} HTTP/1.1\r\nHost: {host}\r\n\r\n");
        let page = respond(&mut organizer, &request, KEY, 8470, NOW);
        assert!(page.starts_with("HTTP/1.1 403"), "{host}");
    }
    let decision = "session=example+%3Csession%3E&seen=1&decision=GrantVerification";
    assert!(post(&mut organizer, decision).starts_with("HTTP/1.1 403"));
    assert!(get(&mut organizer, &format!("/decide?key={KEY}")).starts_with("HTTP/1.1 404"));
    let key = new_key().unwrap();
    assert!(key.len() == 32 && key != new_key().unwrap());
}

/// An alert has to lead to a chair, not to a code.
#[test]
fn a_participant_is_found_by_their_seat() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    for (id, seat) in [("without", None), ("back", Some(101)), (ID, Some(7))] {
        organizer.enroll(id).unwrap();
        if let Some(seat) = seat {
            organizer.seat(id, seat).unwrap();
        }
    }
    // Enrolled again, on the same chair. The older entry stays.
    organizer.enroll("again").unwrap();
    organizer.seat("again", 7).unwrap();
    let front = "<h2>Seat 7 <small>example &lt;session&gt;</small></h2>";
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    let headings = [
        front,
        "<h2>Seat 7 <small>again</small></h2>",
        "<h2>Seat 101 <small>back</small></h2>",
        "<h2>without</h2>",
    ];
    let places = headings.map(|heading| page.find(heading).expect(heading));
    assert!(places.is_sorted(), "{places:?}");
    // The question before a decision names the seat too.
    let grant = |session| format!("key={KEY}&seen=0&decision=GrantVerification&session={session}");
    let question = press(&mut organizer, &grant("example+%3Csession%3E"));
    assert!(question.contains(front), "{question}");
    assert!(press(&mut organizer, &grant("nobody")).starts_with("HTTP/1.1 400"));
}

#[test]
fn a_decision_made_on_the_screen_reaches_the_laptop() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop
        .observe(Signal::PreflightPassed {
            installed: vec!["codex-cli".into()],
        })
        .unwrap();
    exchange(&mut organizer, &mut laptop);

    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("Installed: codex-cli"));
    assert!(page.contains("value=\"GrantVerification\">Grant verification</button>"));
    assert!(!page.contains("value=\"Reinstate\"") && !page.contains("Decided so far"));
    let decision =
        format!("key={KEY}&session=example+%3Csession%3E&seen=1&decision=GrantVerification");
    // The first press only asks, and names the participant.
    let asked = press(&mut organizer, &decision);
    assert!(asked.starts_with("HTTP/1.1 200"), "{asked}");
    assert!(asked.contains("<h2>example &lt;session&gt;</h2>") && !asked.contains(ID));
    assert!(asked.contains("name=\"seen\" value=\"1\"><input type=\"hidden\" name=\"sure\""));
    assert!(asked.contains("value=\"GrantVerification\">Grant verification</button>"));
    assert!(
        !asked.contains("http-equiv"),
        "it must stay until they answer"
    );
    assert!(organizer.decisions(ID).unwrap().is_empty());
    let sent = post(&mut organizer, &decision);
    assert!(
        sent.starts_with("HTTP/1.1 303") && sent.contains(&format!("Location: /?key={KEY}\r\n"))
    );
    assert!(get(&mut organizer, &format!("/?key={KEY}")).contains("Sent until the laptop takes it"));
    exchange(&mut organizer, &mut laptop);
    assert_eq!(laptop.session().status(), SessionStatus::Verified);
    // The laptop reports what it did with the decision.
    exchange(&mut organizer, &mut laptop);

    // The same button, pressed on an old page, decides nothing.
    let sent = post(&mut organizer, &decision);
    assert!(sent.contains("&note=stale"), "{sent}");
    let page = get(&mut organizer, &format!("/?key={KEY}&note=stale"));
    assert!(page.contains("no longer fitted"));
    // The decision that was made stays in view, with its time.
    let second = organizer.decisions(ID).unwrap()[0].at_ms / 1000 % 60;
    let made = format!(":{second:02} Grant verification. The table shows");
    assert!(page.contains(&made), "{page}");
    // The next reload is of the plain address, so the note goes away.
    assert!(page.contains(&format!("content=\"5;url=?key={KEY}\">")));
}

#[test]
fn the_page_keeps_the_warning_after_the_laptop_starts_again() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    for (revision, failed) in [(0, true), (1, false)] {
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
            "revision": revision, "log_failed": failed, "status": "NotVerified", "changes": []});
        organizer.receive(ID, &message.to_string(), NOW).unwrap();
    }
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("could not save a change"), "{page}");
}

#[test]
fn a_laptop_with_a_new_log_has_no_button_but_a_way_to_go_on() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    // It sent three changes. Then its file was deleted, and the new one has one.
    for (last, now) in [(3, NOW - 20_000), (1, NOW - 15_000), (1, NOW)] {
        let changes: Vec<_> = (1..=last)
            .map(|revision| {
                json!({"revision": revision, "at_ms": 1, "status": "ActionRequired",
                    "cause": "AmbiguousExecution", "alert": true, "tool_id": "ollama",
                    "rule_id": "example.rule", "installed": null})
            })
            .collect();
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
            "revision": last, "log_failed": false, "status": "ActionRequired",
            "changes": changes});
        organizer.receive(ID, &message.to_string(), now).unwrap();
    }
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("enroll them again"), "{page}");
    assert!(!page.contains("<button"), "{page}");
}

#[test]
fn a_button_counts_only_for_what_its_page_showed() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let review =
        |seen| format!("key={KEY}&session=example+%3Csession%3E&seen={seen}&decision=OpenReview");
    // Two versions of one change: the second arrives while the page shows the first.
    for tool in ["ollama", "claude-code"] {
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
        "revision": 1, "log_failed": false, "status": "ActionRequired", "changes": [{
            "revision": 1, "at_ms": 1, "status": "ActionRequired",
            "cause": "AmbiguousExecution", "alert": true, "tool_id": tool,
            "rule_id": "example.rule", "installed": null,
        }]});
        organizer.receive(ID, &message.to_string(), NOW).unwrap();
    }
    assert!(post(&mut organizer, &review(1)).contains("&note=stale"));
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("name=\"seen\" value=\"2\""), "{page}");
    assert!(!post(&mut organizer, &review(2)).contains("&note=stale"));
}

#[test]
fn a_prohibited_tool_is_shown_first_and_its_words_stay_text() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll("quiet").unwrap();
    organizer.enroll(ID).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop
        .observe(Signal::AmbiguousExecution {
            tool_id: "<script>alert(1)</script>".into(),
            rule_id: "example.rule".into(),
            instance: ProcessInstance {
                boot_id: None,
                pid: 7,
                start_time: None,
            },
        })
        .unwrap();
    exchange(&mut organizer, &mut laptop);
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("Needing attention: 1"));
    assert!(page.find("example &lt;session&gt;").unwrap() < page.find("quiet").unwrap());
    assert!(page.contains("class=\"alert\"") && page.contains("Ambiguous execution"));
    assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;") && !page.contains("<script"));
    assert!(page.contains("value=\"OpenReview\">Open a review</button>"));
    // A hand-written message cannot add markup either.
    let message = json!({"version": 1, "session_id": "quiet", "catalog_version": "<b>",
        "revision": 0, "log_failed": false, "status": "NotVerified", "changes": []});
    organizer
        .receive("quiet", &message.to_string(), NOW)
        .unwrap();
    assert!(!get(&mut organizer, &format!("/?key={KEY}")).contains("<b>"));
}

#[test]
fn an_alert_stays_marked_until_the_laptop_takes_a_decision() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    let decide = |organizer: &mut Organizer, seen, decision| {
        let body =
            format!("key={KEY}&session=example+%3Csession%3E&seen={seen}&decision={decision}");
        assert!(!post(organizer, &body).contains("&note=stale"));
    };
    let marked = |organizer: &mut Organizer| {
        let page = get(organizer, &format!("/?key={KEY}"));
        let marked = page.contains("Needing attention: 1");
        assert_eq!(
            marked,
            page.contains("An alert is still waiting for a decision.")
        );
        marked
    };
    let found = Signal::AmbiguousExecution {
        tool_id: "ollama".into(),
        rule_id: "example.rule".into(),
        instance: ProcessInstance {
            boot_id: None,
            pid: 7,
            start_time: None,
        },
    };
    laptop.observe(found).unwrap();
    exchange(&mut organizer, &mut laptop);
    assert!(marked(&mut organizer));
    // The participant stops before the laptop hears of the decision, which is then dropped.
    decide(&mut organizer, 1, "OpenReview");
    laptop.observe(Signal::ParticipantStopped).unwrap();
    exchange(&mut organizer, &mut laptop);
    assert_eq!(laptop.session().status(), SessionStatus::NotVerified);
    assert!(marked(&mut organizer));
    // Nor does a new check answer the alert.
    let passed = Signal::PreflightPassed { installed: vec![] };
    laptop.observe(passed).unwrap();
    exchange(&mut organizer, &mut laptop);
    assert!(marked(&mut organizer));
    decide(&mut organizer, 4, "GrantVerification");
    exchange(&mut organizer, &mut laptop);
    exchange(&mut organizer, &mut laptop);
    assert_eq!(laptop.session().status(), SessionStatus::Verified);
    assert!(!marked(&mut organizer));
    // Someone who was verified and stops is marked too, although no tool was found.
    laptop.observe(Signal::ParticipantStopped).unwrap();
    exchange(&mut organizer, &mut laptop);
    assert_eq!(laptop.session().status(), SessionStatus::NotVerified);
    assert!(marked(&mut organizer));
}

#[test]
fn a_laptop_that_was_away_says_so_and_comes_before_the_others() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll("other").unwrap();
    organizer.enroll(ID).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    let passed = Signal::PreflightPassed { installed: vec![] };
    laptop.observe(passed).unwrap();
    let start = NOW - 345_000;
    exchange_at(&mut organizer, &mut laptop, start);
    let grant = OrganizerDecision::GrantVerification;
    organizer.decide(ID, 1, grant, start).unwrap();
    exchange_at(&mut organizer, &mut laptop, start);
    exchange_at(&mut organizer, &mut laptop, start);
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("Needing attention: 1") && !page.contains("was silent"));
    for (back, silence) in [(start + 45_000, "45 seconds"), (NOW, "5 minutes")] {
        exchange_at(&mut organizer, &mut laptop, back);
        let page = get(&mut organizer, &format!("/?key={KEY}"));
        assert!(
            page.contains(&format!("was silent for {silence} in total")),
            "{page}"
        );
        assert!(page.find("example &lt;session&gt;").unwrap() < page.find("other").unwrap());
    }
    // It is back, so nobody has to go there now.
    assert!(get(&mut organizer, &format!("/?key={KEY}")).contains("Needing attention: 0"));
}

#[test]
fn a_long_history_shows_its_newest_rows_every_alert_and_one_row_for_equal_changes() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    organizer.enroll(ID).unwrap();
    // 22 tools, and then one app that is three processes. The first of them is an alert, and
    // so is the oldest tool.
    let change = |revision: u64| {
        let tool = format!("tool-{}", revision.min(23));
        json!({"revision": revision, "at_ms": revision * 1000, "status": "ActionRequired",
            "cause": "AmbiguousExecution", "alert": matches!(revision, 1 | 23), "tool_id": tool,
            "rule_id": "example.rule", "installed": null})
    };
    let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
        "revision": 25, "log_failed": false, "status": "ActionRequired",
        "changes": (1..=25).map(change).collect::<Vec<_>>()});
    organizer.receive(ID, &message.to_string(), NOW).unwrap();
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    // Times are those of this computer's time zone, wherever the test runs.
    let zone = organizer.time_zone().unwrap();
    assert!(zone % 900 == 0 && zone.abs() <= 14 * 3600, "{zone}");
    let time = |second: i64| {
        let at = (second + zone).rem_euclid(86_400);
        format!("{:02}:{:02}:{:02}", at / 3600, at / 60 % 60, at % 60)
    };
    let app = format!(
        "<tr class=\"alert\"><td>{} to {}</td><td>Action required</td>\
         <td>Ambiguous execution (3 processes)</td><td>tool-23</td></tr>",
        time(23),
        time(25)
    );
    assert!(page.contains(&app), "{page}");
    assert_eq!(page.matches("tool-").count(), 21);
    let oldest = format!("<tr><td>{}</td>", time(4));
    let alert = format!("<tr class=\"alert\"><td>{}</td>", time(1));
    assert!(page.find(&app).unwrap() < page.find(&oldest).unwrap());
    assert!(page.find(&oldest).unwrap() < page.find(&alert).unwrap());
    assert_eq!(organizer.changes(ID).unwrap().len(), 25);
}

#[test]
fn a_flood_of_alerts_hides_no_newer_change_and_is_announced() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    organizer.enroll(ID).unwrap();
    // 1,000 tools, then one more, and then the participant stops.
    let change = |revision: u64| {
        let stop = revision == 1002;
        json!({"revision": revision, "at_ms": 1,
            "status": if stop { "NotVerified" } else { "ActionRequired" },
            "cause": if stop { "ParticipantStopped" } else { "AmbiguousExecution" },
            "alert": !stop, "tool_id": (!stop).then(|| format!("tool-{revision}.")),
            "rule_id": (!stop).then_some("example.rule"), "installed": null})
    };
    let mut send = |changes: std::ops::RangeInclusive<u64>| {
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
            "revision": changes.end(), "log_failed": false, "status": "NotVerified",
            "changes": changes.map(change).collect::<Vec<_>>()});
        organizer.receive(ID, &message.to_string(), NOW).unwrap();
        get(&mut organizer, &format!("/?key={KEY}"))
    };
    for hundred in 0..9 {
        send(hundred * 100 + 1..=hundred * 100 + 100);
    }
    let all = send(901..=999);
    assert!(all.contains("tool-1.") && !all.contains("Only the newest"));
    let page = send(1000..=1002);
    assert!(page.contains("Participant stopped"));
    assert!(page.contains("tool-1001.") && page.contains("tool-2.") && !page.contains("tool-1."));
    assert!(page.contains("Only the newest 1000 alerts are shown"));
}

#[test]
fn silent_connections_hold_their_places_only_while_they_last() {
    let (_folder, path) = new_log();
    let organizer = Arc::new(Mutex::new(Organizer::create(&path).unwrap()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || serve(listener, organizer, KEY.into()));
    let answered = || {
        let mut stream = TcpStream::connect(address).unwrap();
        // A refused connection may be closed before all of this has happened.
        let _ = write!(
            stream,
            "GET /?key={KEY} HTTP/1.1\r\nHost: {address}\r\n\r\n"
        );
        let mut page = String::new();
        let _ = stream.read_to_string(&mut page);
        page.starts_with("HTTP/1.1 200 OK")
    };
    let silent: Vec<_> = (0..16).map(|_| TcpStream::connect(address)).collect();
    assert!(!answered());
    drop(silent);
    // They end within moments, long before their own 5 seconds are over.
    assert!((0..200).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        answered()
    }));
}

#[test]
fn the_screen_answers_over_a_connection() {
    let (_folder, path) = new_log();
    let organizer = Arc::new(Mutex::new(Organizer::create(&path).unwrap()));
    // Never listen on the network here: Windows would ask to change the firewall.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || serve(listener, organizer, KEY.into()));
    // A spare connection that says nothing must not block the page.
    let _idle = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let request = format!("GET /?key={KEY} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).unwrap();
    assert!(page.starts_with("HTTP/1.1 200 OK") && page.contains("Participants: 0"));
}
