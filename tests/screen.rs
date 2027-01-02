//! The organizers' screen, with the real agent code as the laptop.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::organizer::{Organizer, LEASE_MS};
use anti_ai_guard::screen::{new_key, news, respond, serve, summary};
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
    get_at(organizer, path, NOW)
}

fn get_at(organizer: &mut Organizer, path: &str, now: u64) -> String {
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:8470\r\n\r\n");
    respond(organizer, &request, KEY, 8470, now)
}

/// Follows the link that starts with this name.
fn follow(organizer: &mut Organizer, page: &str, name: &str) -> String {
    let end = page.find(&format!("\">{name}")).expect(name);
    let start = page[..end].rfind("<a href=\"").unwrap() + 9;
    get(organizer, &page[start..end].replace("&amp;", "&"))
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
    assert!(page.contains("<title>Anti-AI Guard: organizer</title>"));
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

/// One alert, one sound: the organizers' terminal rings when this says something.
#[test]
fn each_reason_is_told_once_and_again_only_after_it_was_settled() {
    let (_folder, path) = new_log();
    let database = path.with_file_name("event.db");
    let mut organizer = Organizer::create(&database).unwrap();
    organizer.enroll(ID).unwrap();
    organizer.seat(ID, 12).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    let mut told = Vec::new();
    // What is new, asked twice, as the page is loaded again and again.
    let mut new = |organizer: &Organizer, now| {
        let lines = news(organizer, now, &mut told).unwrap();
        assert!(news(organizer, now, &mut told).unwrap().is_empty());
        let start = format!("Seat 12 ({ID}): ");
        let what = |line: &String| line.strip_prefix(&start).expect(line).to_owned();
        lines.iter().map(what).collect::<Vec<_>>()
    };
    // The laptop takes the decision with one message and reports it with the next.
    let decide = |organizer: &mut Organizer, laptop: &mut AuditedSession, decision| {
        let seen = organizer.sessions(NOW).unwrap()[0].stored;
        organizer.decide(ID, seen, decision, NOW).unwrap();
        exchange(organizer, laptop);
        exchange(organizer, laptop);
    };
    let nothing: [&str; 0] = [];
    #[rustfmt::skip]
    let others = [
        "codex-cli", "claude-code", "opencode-v1", "opencode-v2", "chatgpt", "copilot", "gemini",
        "perplexity", "lm-studio", "llama-cpp", "jan", "koboldcpp",
    ];
    assert_eq!(new(&organizer, NOW), nothing);
    for _ in 0..2 {
        let passed = Signal::PreflightPassed { installed: vec![] };
        laptop.observe(passed).unwrap();
        exchange(&mut organizer, &mut laptop);
        let grant = OrganizerDecision::GrantVerification;
        decide(&mut organizer, &mut laptop, grant);
        assert_eq!(new(&organizer, NOW), nothing);
        // The second process of an app is no alert of its own, and each other app is one,
        // although one message brings them all.
        for (pid, tools, lines) in [
            (1, &["ollama"][..], 1),
            (2, &["ollama"], 0),
            (3, &others, others.len()),
        ] {
            for tool in tools {
                let found = Signal::AmbiguousExecution {
                    tool_id: tool.to_string(),
                    rule_id: "example.rule".into(),
                    instance: ProcessInstance {
                        boot_id: None,
                        pid,
                        start_time: None,
                    },
                };
                laptop.observe(found).unwrap();
            }
            exchange(&mut organizer, &mut laptop);
            let line = |tool: &&str| format!("Ambiguous execution, {tool}");
            let expected: Vec<_> = tools.iter().rev().take(lines).map(line).collect();
            assert_eq!(new(&organizer, NOW), expected);
        }
        // The organizers know their own decisions, also while the laptop does not.
        for decision in [OrganizerDecision::OpenReview, OrganizerDecision::Reinstate] {
            let seen = organizer.sessions(NOW).unwrap()[0].stored;
            organizer.decide(ID, seen, decision, NOW).unwrap();
            for _ in 0..3 {
                assert_eq!(new(&organizer, NOW), nothing);
                exchange(&mut organizer, &mut laptop);
            }
        }
    }
    // A verified laptop that turns silent.
    let passed = Signal::PreflightPassed { installed: vec![] };
    laptop.observe(passed).unwrap();
    exchange(&mut organizer, &mut laptop);
    let grant = OrganizerDecision::GrantVerification;
    decide(&mut organizer, &mut laptop, grant);
    let silent = "No message for 30 seconds or more";
    assert_eq!(new(&organizer, NOW + LEASE_MS - 1), nothing);
    assert_eq!(new(&organizer, NOW + LEASE_MS), [silent]);
    // The time counts from zero when the organizers' program starts again. No laptop has been
    // silent for long then, for the sound and for the page.
    drop(organizer);
    let mut organizer = Organizer::open(&database).unwrap();
    let mut told = Vec::new();
    for (now, lines, attention) in [
        (LEASE_MS - 1, 0, "attention: 0"),
        (LEASE_MS, 1, "attention: 1"),
    ] {
        let page = get_at(&mut organizer, &format!("/?key={KEY}"), now);
        assert_eq!(news(&organizer, now, &mut told).unwrap().len(), lines);
        assert!(page.contains(attention), "{page}");
        // Nor does it look as if it were reporting.
        let early = "No message yet since this program was started again.";
        assert_eq!(page.contains(early), lines == 0, "{page}");
        assert_eq!(page.contains(silent), lines == 1, "{page}");
    }
}

/// A modified program on a laptop can claim any name for a tool.
#[test]
fn a_laptop_cannot_steer_the_terminal() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    organizer.enroll(ID).unwrap();
    let mut told = Vec::new();
    let mut new = |changes: serde_json::Value, revision| {
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
            "revision": revision, "log_failed": false, "status": "ActionRequired",
            "changes": changes});
        organizer.receive(ID, &message.to_string(), NOW).unwrap();
        news(&organizer, NOW, &mut told).unwrap()
    };
    // The change behind the status is still on its way.
    assert_eq!(new(json!([]), 0), [format!("{ID}: Action required")]);
    let tool = "\u{1b}]0;title\u{7}\nSeat 1\u{9b}2J\u{202e}".to_owned() + &"x".repeat(100);
    let claim = |revision| {
        json!([{"revision": revision, "at_ms": 1, "status": "ActionRequired",
            "cause": "AmbiguousExecution", "alert": true, "tool_id": tool,
            "rule_id": "example.rule", "installed": null}])
    };
    let shown = format!("]0;titleSeat12J{}", "x".repeat(45));
    assert_eq!(shown.len(), 60);
    let line = format!("{ID}: Ambiguous execution, {shown}");
    assert_eq!(new(claim(1), 1), [line]);
    // Nor does it ring again with the same claim.
    assert!(new(claim(2), 2).is_empty());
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
    let names = [
        "Seat 7 <small>example &lt;session&gt;</small>",
        "Seat 7 <small>again</small>",
        "Seat 101 <small>back</small>",
        "without",
    ];
    let places = names.map(|name| page.find(&format!("\">{name}</a>")).expect(name));
    assert!(places.is_sorted(), "{places:?}");
    assert!(page.contains("<h2>No message yet: 4</h2>") && !page.contains("<section"));
    // Each name leads to that participant alone, whatever letters it has.
    let own = follow(&mut organizer, &page, names[0]);
    assert!(own.contains(front) && !own.contains("again"), "{own}");
    let nobody = get(&mut organizer, &format!("/?key={KEY}&laptop=nobody"));
    assert!(nobody.starts_with("HTTP/1.1 404"), "{nobody}");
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
    assert!(!page.contains("value=\"Reinstate\""));
    let name = "example &lt;session&gt;";
    assert!(!follow(&mut organizer, &page, name).contains("Decisions ("));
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
    // The next reload is of the plain address, so the note goes away.
    assert!(page.contains(&format!("content=\"5;url=/?key={KEY}\">")));
    // The decision that was made can be read later, with its time.
    let own = follow(&mut organizer, &page, name);
    let second = organizer.decisions(ID).unwrap()[0].at_ms / 1000 % 60;
    let made = format!(":{second:02} Grant verification. The table shows");
    assert!(own.contains(&made), "{own}");
}

/// In a full room, the page shows who needs someone, and not everything about everyone.
#[test]
fn whoever_is_fine_takes_one_line_below_those_who_need_someone() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path).unwrap();
    // By seat: waits for the participant, never heard from, verified, can be verified, flagged.
    let mut laptops = ["one", "two", "three", "four", "five"].map(|id| {
        organizer.enroll(id).unwrap();
        let log = path.with_file_name(format!("{id}.db"));
        (id, AuditedSession::create(&log, id).unwrap())
    });
    for (seat, (id, _)) in (1..).zip(&laptops) {
        organizer.seat(id, seat).unwrap();
    }
    let passed = Signal::PreflightPassed {
        installed: vec!["codex-cli".into()],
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
    let mut report = |organizer: &mut Organizer, place: usize, signal: Option<Signal>| {
        let (id, laptop) = &mut laptops[place];
        if let Some(signal) = signal {
            laptop.observe(signal).unwrap();
        }
        let reply = organizer.receive(id, &message(laptop), NOW).unwrap();
        receive(laptop, &reply).unwrap();
    };
    report(&mut organizer, 0, Some(Signal::MonitoringEnded));
    report(&mut organizer, 3, Some(passed.clone()));
    report(&mut organizer, 2, Some(passed));
    let grant = OrganizerDecision::GrantVerification;
    organizer.decide("three", 1, grant, NOW).unwrap();
    report(&mut organizer, 2, None);
    report(&mut organizer, 2, None);
    report(&mut organizer, 4, Some(found.clone()));

    let page = get(&mut organizer, &format!("/?key={KEY}"));
    let order = [
        "<section class=\"attention\"><h2>Seat 5 ",
        "<h2>Not verified: 2</h2>",
        "\">Seat 4 ",
        "\">Seat 1 ",
        "<h2>Verified: 1</h2>",
        "\">Seat 3 ",
        "<h2>No message yet: 1</h2>",
        "\">Seat 2 ",
    ];
    let places = order.map(|text| page.find(text).expect(text));
    assert!(places.is_sorted(), "{places:?} in {page}");
    assert_eq!(page.matches("<section").count(), 1);
    // The line has what somebody needs for the decision.
    let line = &page[places[2]..places[3]];
    assert!(line.contains("<td>Preflight passed</td><td>Installed: codex-cli</td>"));
    assert!(line.contains("value=\"GrantVerification\""), "{line}");
    let line = &page[places[3]..places[4]];
    assert!(line.contains("<td>Monitoring ended</td>") && !line.contains("<button"));
    // Everything else is on the page of that participant. Others still show in its title.
    let own = follow(&mut organizer, &page, "Seat 3 ");
    assert!(own.contains("<section><h2>Seat 3 ") && own.contains("Decisions ("));
    assert!(own.contains("<title>(1) ") && !own.contains("Seat 4 "));
    // That is for the page after the event.
    assert!(!page.contains("never reported") && !own.contains("never reported"));
    assert!(follow(&mut organizer, &own, "All participants").contains("Seat 4 "));

    // Once it is decided, the next one is on top. An alert that is settled is still told.
    organizer.decide("four", 1, grant, NOW).unwrap();
    for decision in [OrganizerDecision::OpenReview, OrganizerDecision::Reinstate] {
        let seen = organizer.sessions(NOW).unwrap()[4].stored;
        organizer.decide("five", seen, decision, NOW).unwrap();
        report(&mut organizer, 4, None);
        report(&mut organizer, 4, None);
    }
    let passed = Signal::PreflightPassed { installed: vec![] };
    report(&mut organizer, 4, Some(passed));
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    let places = ["Seat 5 ", "Seat 1 ", "Seat 4 "].map(|seat| page.find(seat).unwrap());
    assert!(places.is_sorted(), "{places:?} in {page}");
    assert!(page[places[0]..places[1]].contains("There was an alert before."));
    assert!(page[places[2]..].contains("Sent until the laptop takes it: Grant verification."));
    assert_eq!(page.matches("There was an alert before.").count(), 1);

    // Someone who left with an open alert does not hide the one where a tool runs now.
    report(&mut organizer, 0, Some(found.clone()));
    report(&mut organizer, 0, Some(Signal::ParticipantStopped));
    report(&mut organizer, 4, Some(found.clone()));
    let in_order = |organizer: &mut Organizer| {
        let page = get(organizer, &format!("/?key={KEY}"));
        let places = ["<h2>Seat 5 ", "<h2>Seat 1 "].map(|seat| page.find(seat).expect(seat));
        assert!(places.is_sorted(), "{page}");
    };
    in_order(&mut organizer);
    // Nor does someone who is under review already.
    report(&mut organizer, 0, Some(found));
    let seen = organizer.sessions(NOW).unwrap()[0].stored;
    organizer
        .decide("one", seen, OrganizerDecision::OpenReview, NOW)
        .unwrap();
    report(&mut organizer, 0, None);
    report(&mut organizer, 0, None);
    in_order(&mut organizer);
}

/// A reload puts someone with a keyboard or a screen reader back to the top of the page.
#[test]
fn the_page_can_stand_still() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    let passed = Signal::PreflightPassed { installed: vec![] };
    laptop.observe(passed).unwrap();
    exchange(&mut organizer, &mut laptop);
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("http-equiv") && !page.contains("name=\"still\""));
    let page = follow(&mut organizer, &page, "Stop reloading");
    assert!(page.contains("does not reload by itself"));
    let own = follow(&mut organizer, &page, "example &lt;session&gt;");
    let all = follow(&mut organizer, &own, "All participants");
    // It stays so on every way through the screen.
    for page in [&page, &own, &all] {
        assert!(!page.contains("http-equiv"), "{page}");
        assert!(page.contains("name=\"still\" value=\"yes\""), "{page}");
    }
    let body = format!(
        "key={KEY}&session=example+%3Csession%3E&seen=1&decision=GrantVerification&still=yes"
    );
    let asked = press(&mut organizer, &body);
    assert!(asked.contains("name=\"still\" value=\"yes\""));
    let back = format!("<a href=\"/?key={KEY}&amp;still=yes\">Back");
    assert!(asked.contains(&back), "{asked}");
    for note in ["", "&note=stale"] {
        let sent = post(&mut organizer, &body);
        let next = format!("Location: /?key={KEY}&still=yes{note}\r\n");
        assert!(sent.contains(&next), "{sent}");
        // Once the laptop has taken the decision, the same button no longer fits.
        exchange(&mut organizer, &mut laptop);
        exchange(&mut organizer, &mut laptop);
    }
    // The page of one participant reloads as that page.
    let own = follow(&mut organizer, &own, "Reload every 5 seconds");
    let same = format!("content=\"5;url=/?key={KEY}&amp;laptop=example%20%3csession%3e\">");
    assert!(own.contains(&same), "{own}");
}

#[test]
fn the_page_keeps_the_warning_after_the_laptop_starts_again() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut told = vec![];
    for (revision, failed, new) in [
        (0, true, "The laptop could not save a change"),
        (1, false, "Some changes never arrived"),
    ] {
        let message = json!({"version": 1, "session_id": ID, "catalog_version": null,
            "revision": revision, "log_failed": failed, "status": "NotVerified", "changes": []});
        organizer.receive(ID, &message.to_string(), NOW).unwrap();
        let lines = news(&organizer, NOW, &mut told).unwrap();
        assert_eq!(lines, [format!("{ID}: {new}")]);
    }
    assert_eq!(told.len(), 2);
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
    let lines = news(&organizer, NOW, &mut vec![]).unwrap();
    assert!(lines[1].ends_with(": The laptop's log is behind what it sent before"));
    // It counts after the event too, however short before its end it was found.
    let page = summary(&organizer).unwrap();
    assert!(page.contains("The laptop's log is behind what it sent before."));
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
    let lines = news(&organizer, NOW, &mut vec![]).unwrap();
    assert!(lines[2].ends_with(": The laptop contradicts what it sent before"));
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
    assert!(page.contains("<title>(1) Anti-AI Guard: organizer</title>"));
    assert!(page.find("example &lt;session&gt;").unwrap() < page.find("quiet").unwrap());
    assert!(page.contains("class=\"alert\"") && page.contains("Ambiguous execution"));
    assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt;") && !page.contains("<script"));
    assert!(page.contains("value=\"OpenReview\">Open a review</button>"));
    // A hand-written message cannot add markup either.
    let written = json!({"version": 1, "session_id": "quiet", "catalog_version": "<b>",
        "revision": 0, "log_failed": false, "status": "NotVerified", "changes": []});
    organizer
        .receive("quiet", &written.to_string(), NOW)
        .unwrap();
    assert!(!get(&mut organizer, &format!("/?key={KEY}")).contains("<b>"));
    let mut quiet = AuditedSession::create(&path.with_file_name("quiet.db"), "quiet").unwrap();
    let installed = vec!["<i>".into()];
    quiet
        .observe(Signal::PreflightPassed { installed })
        .unwrap();
    organizer.receive("quiet", &message(&quiet), NOW).unwrap();
    let page = get(&mut organizer, &format!("/?key={KEY}"));
    assert!(page.contains("<td>Installed: &lt;i&gt;</td>"), "{page}");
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
        // The terminal and the page agree on who needs someone.
        let told = news(organizer, NOW, &mut vec![]).unwrap();
        assert_eq!(marked, !told.is_empty());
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
    // The grant settled the tool, so only what came after it is told.
    let (mut told, stopped) = (vec![], [format!("{ID}: Participant stopped")]);
    assert_eq!(news(&organizer, NOW, &mut told).unwrap(), stopped);
    // Verified and stopped again before the terminal asks the next time.
    let passed = Signal::PreflightPassed { installed: vec![] };
    laptop.observe(passed).unwrap();
    exchange(&mut organizer, &mut laptop);
    let seen = organizer.sessions(NOW).unwrap()[0].stored;
    decide(&mut organizer, seen, "GrantVerification");
    exchange(&mut organizer, &mut laptop);
    laptop.observe(Signal::ParticipantStopped).unwrap();
    exchange(&mut organizer, &mut laptop);
    assert_eq!(news(&organizer, NOW, &mut told).unwrap(), stopped);
}

#[test]
fn a_laptop_that_was_away_says_so_and_comes_before_the_others() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    let start = NOW - 345_000;
    // Without the silence, the first one would come first.
    let verified = |organizer: &mut Organizer, id, now| {
        organizer.enroll(id).unwrap();
        let log = path.with_file_name(format!("{}.db", organizer.sessions(now).unwrap().len()));
        let mut laptop = AuditedSession::create(&log, id).unwrap();
        let passed = Signal::PreflightPassed { installed: vec![] };
        laptop.observe(passed).unwrap();
        let mut send = |organizer: &mut Organizer| {
            let reply = organizer.receive(id, &message(&laptop), now).unwrap();
            receive(&mut laptop, &reply).unwrap();
        };
        send(organizer);
        let grant = OrganizerDecision::GrantVerification;
        organizer.decide(id, 1, grant, now).unwrap();
        send(organizer);
        send(organizer);
        laptop
    };
    verified(&mut organizer, "other", NOW);
    let mut laptop = verified(&mut organizer, ID, start);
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
    // The summary has the other rows too, and the day. In 1970 the clocks of this time zone
    // could stand differently than today.
    let page = summary(&organizer).unwrap();
    assert_eq!(page.matches("tool-").count(), 23);
    let clock = rusqlite::Connection::open_in_memory().unwrap();
    let moment = |second: i64| -> String {
        let text = "SELECT datetime(?1, 'unixepoch', 'localtime')";
        clock.query_row(text, [second], |row| row.get(0)).unwrap()
    };
    let app = format!(
        "<td>{} to {}</td><td>Action required</td>\
         <td>Ambiguous execution (3 processes)</td><td>tool-23</td></tr>",
        moment(23),
        moment(25)
    );
    assert!(page.contains(&app), "{page}");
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
    let page = summary(&organizer).unwrap();
    assert!(page.contains("tool-1.") && !page.contains("Only the newest"));
}

/// What people read who decide about a result after the event.
#[test]
fn the_summary_has_everyone_by_seat_and_nothing_to_press() {
    let (_folder, path) = new_log();
    let database = path.with_file_name("event.db");
    let mut organizer = Organizer::create(&database).unwrap();
    for (id, seat) in [
        ("away", Some(27)),
        ("without-seat", None),
        (ID, Some(12)),
        ("absent", Some(3)),
        ("fine", Some(5)),
    ] {
        organizer.enroll(id).unwrap();
        if let Some(seat) = seat {
            organizer.seat(id, seat).unwrap();
        }
    }
    // One is verified and never says that it ends. One was checked and stopped. One was
    // flagged by a tool whose name is markup, and cleared. A laptop can claim any time.
    let change = |revision: u64, status: &str, cause: &str, tool: Option<&str>| {
        json!({"revision": revision, "at_ms": i64::MAX, "status": status, "cause": cause,
            "alert": tool.is_some(), "tool_id": tool, "rule_id": tool, "installed": null})
    };
    let laptop = AuditedSession::create(&path, ID).unwrap();
    let real: serde_json::Value = serde_json::from_str(&message(&laptop)).unwrap();
    let send = |organizer: &mut Organizer, id, changes: &[serde_json::Value]| {
        let last = changes.last().unwrap();
        let message = json!({"version": 1, "session_id": id, "log_failed": false,
            "catalog_version": real["catalog_version"],
            "revision": last["revision"], "status": last["status"], "changes": changes});
        organizer.receive(id, &message.to_string(), NOW).unwrap();
    };
    let passed = || change(1, "NotVerified", "PreflightPassed", None);
    send(&mut organizer, "away", &[passed()]);
    let grant = OrganizerDecision::GrantVerification;
    organizer.decide("away", 1, grant, NOW).unwrap();
    let granted = change(2, "Verified", "GrantVerification", None);
    send(&mut organizer, "away", &[granted]);
    let stopped = change(2, "NotVerified", "ParticipantStopped", None);
    send(&mut organizer, "fine", &[passed(), stopped.clone()]);
    send(&mut organizer, "without-seat", &[passed(), stopped]);
    let flagged = change(1, "ActionRequired", "AmbiguousExecution", Some("<b>"));
    send(&mut organizer, ID, &[flagged]);
    organizer
        .decide(ID, 1, OrganizerDecision::OpenReview, NOW)
        .unwrap();
    // While an organizer's program has the event, nothing else reads it.
    assert!(Organizer::read(&database).is_err());
    drop(organizer);
    let before = std::fs::read(&database).unwrap();
    let mut event = Organizer::read(&database).unwrap();
    let page = summary(&event).unwrap();
    assert!(event.enroll("another").is_err());
    drop(event);
    assert_eq!(std::fs::read(&database).unwrap(), before);
    let missing = path.with_file_name("missing.db");
    assert!(Organizer::read(&missing).is_err() && !missing.exists());

    for expected in [
        "<title>Anti-AI Guard: event</title>",
        "content=\"default-src 'none'; style-src 'unsafe-inline'\"",
        "Join files: 5.",
        "With an alert: Seat 12 <small>example &lt;session&gt;</small>.",
        "Never reported: Seat 3 <small>absent</small>.",
        "<td>unknown</td><td>Action required</td><td>Ambiguous execution</td><td>&lt;b&gt;</td>",
        "Open review. The table shows which ones the laptop took.",
    ] {
        assert!(page.contains(expected), "no {expected} in {page}");
    }
    let places = ["Seat 5 <", "Seat 12 <", "Seat 27 <", ">without-seat<"];
    let places = places.map(|name| page.find(&format!("<h2>{}", name.trim_start_matches('>'))));
    assert!(places.is_sorted() && places[0].is_some(), "{page}");
    let sections: Vec<_> = page.split("<section").skip(1).collect();
    let marked = sections
        .iter()
        .map(|text| text.starts_with(" class=\"attention\""));
    assert_eq!(marked.collect::<Vec<_>>(), [false, true, true, false]);
    let ended = "The end of monitoring was never reported.";
    assert!(sections[2].contains(ended) && page.matches(ended).count() == 1);
    for live in [
        "<form",
        "<a ",
        "http-equiv=\"refresh\"",
        "(silent)",
        "30 seconds",
        "<b>",
    ] {
        assert!(!page.contains(live), "{live} in {page}");
    }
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
