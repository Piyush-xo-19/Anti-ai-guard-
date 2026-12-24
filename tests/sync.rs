//! Both ends of the message contract, with a small stand-in for the organizers.
mod support;

use anti_ai_guard::audit::{AuditError, AuditedSession};
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::session::{Outcome, SessionStatus, Signal};
use anti_ai_guard::sync::{message, receive, SyncError};
use serde_json::{json, Value};
use std::path::Path;
use support::new_log;

const ID: &str = "example-session";
const CONTRACT: &str = include_str!("../docs/sync-contract-v1.md");

fn prohibited(pid: u32, rule_id: &str) -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "claude-code".into(),
        rule_id: rule_id.into(),
        instance: ProcessInstance {
            boot_id: Some("private-boot".into()),
            pid,
            start_time: Some(100),
        },
    }
}

/// A reply that carries only a decision.
fn decision(revision: u64, action: &str) -> String {
    json!({
        "version": 1,
        "session_id": ID,
        "decision": {"revision": revision, "action": action},
    })
    .to_string()
}

/// Verified at revision 2, with both changes still unconfirmed.
fn verified(path: &Path) -> AuditedSession {
    let mut session = AuditedSession::create(path, ID).unwrap();
    let installed = vec!["codex-cli".into()];
    session
        .observe(Signal::PreflightPassed { installed })
        .unwrap();
    receive(&mut session, &decision(1, "GrantVerification")).unwrap();
    assert_eq!(session.session().status(), SessionStatus::Verified);
    session
}

fn parse(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// The organizers' half: store in order, confirm what is stored, and check that a
/// repeated change is the same as before.
#[derive(Default)]
struct Organizers {
    stored: Vec<Value>,
}

impl Organizers {
    fn answer(&mut self, message: &str) -> String {
        for change in parse(message)["changes"].as_array().unwrap() {
            let next = self.stored.len() as u64 + 1;
            let revision = change["revision"].as_u64().unwrap();
            assert!(revision <= next, "a gap before {revision}");
            if revision == next {
                self.stored.push(change.clone());
            }
            assert_eq!(&self.stored[revision as usize - 1], change);
        }
        json!({"version": 1, "session_id": ID, "acknowledged": self.stored.len()}).to_string()
    }
}

#[test]
fn the_documented_messages_are_the_real_ones() {
    let examples: Vec<Value> = CONTRACT
        .split("```json")
        .skip(1)
        .map(|block| parse(block.split("```").next().unwrap()))
        .collect();
    let [documented, reply] = &examples[..] else {
        panic!("expected one message and one reply");
    };
    let (_folder, path) = new_log();
    let mut session = verified(&path);
    let sent = parse(&message(&session));
    assert_eq!(sent["changes"][0]["installed"], json!(["codex-cli"]));
    assert_eq!(sent["changes"][0]["alert"], false);
    session.acknowledge(2).unwrap();
    session.observe(prohibited(7, "example.rule")).unwrap();

    // Equal as a whole, so nothing about the process or the boot can slip in.
    let mut sent = parse(&message(&session));
    let at_ms = sent["changes"][0]["at_ms"].take();
    assert!(at_ms.as_u64() > Some(0));
    sent["changes"][0]["at_ms"] = documented["changes"][0]["at_ms"].clone();
    let catalog = parse(include_str!("../catalog/windows-artifacts.json"));
    let builds = catalog["catalog_version"].as_str().unwrap();
    let rules = format!("{builds}.process-basename-indicators-v2");
    assert_eq!(sent["catalog_version"].take(), json!(rules));
    sent["catalog_version"] = documented["catalog_version"].clone();
    assert_eq!(&sent, documented);

    let outcome = receive(&mut session, &reply.to_string()).unwrap();
    assert!(matches!(outcome, Some(Outcome::Applied(_))), "{outcome:?}");
    assert_eq!(session.session().status(), SessionStatus::UnderReview);
    let sent = parse(&message(&session));
    assert_eq!(sent["changes"].as_array().unwrap().len(), 1);
    assert_eq!(sent["changes"][0]["cause"], "OpenReview");
    receive(&mut session, &decision(4, "Reinstate")).unwrap();
    assert_eq!(session.session().status(), SessionStatus::NotVerified);
}

#[test]
fn every_change_arrives_once_and_in_order_over_a_bad_connection() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut organizers = Organizers::default();
    let (mut messages, mut replies) = (Vec::new(), Vec::new());
    for step in 1..=105 {
        session
            .observe(prohibited(step, &step.to_string()))
            .unwrap();
        if step % 7 == 0 {
            drop(session);
            session = AuditedSession::open(&path, ID).unwrap();
        }
        messages.push(message(&session));
        if step % 3 == 0 {
            continue; // The message is lost.
        }
        replies.push(organizers.answer(messages.last().unwrap()));
        if step % 5 == 0 {
            continue; // The reply is lost.
        }
        receive(&mut session, replies.last().unwrap()).unwrap();
        if step % 4 == 0 {
            // Everything sent so far arrives again, late.
            for old in &messages {
                organizers.answer(old);
            }
            for old in &replies {
                receive(&mut session, old).unwrap();
            }
        }
    }
    let reply = organizers.answer(&message(&session));
    receive(&mut session, &reply).unwrap();
    assert!(session.pending().is_empty());

    let revisions = organizers.stored.iter().map(|c| c["revision"].as_u64());
    assert!(revisions.eq((1..=session.session().revision()).map(Some)));
    let rules = organizers
        .stored
        .iter()
        .filter_map(|c| c["rule_id"].as_str().map(String::from));
    assert!(rules.eq((1..=105).map(|step| step.to_string())));
}

#[test]
fn a_long_outbox_leaves_in_small_messages() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let long_rule = "x".repeat(64);
    for pid in 0..250 {
        session.observe(prohibited(pid, &long_rule)).unwrap();
    }
    let mut organizers = Organizers::default();
    let mut batches = Vec::new();
    while !session.pending().is_empty() {
        let sent = message(&session);
        assert!(sent.len() < 64 * 1024, "{} bytes", sent.len());
        batches.push(parse(&sent)["changes"].as_array().unwrap().len());
        let reply = organizers.answer(&sent);
        receive(&mut session, &reply).unwrap();
    }
    assert_eq!(batches, [100, 100, 50]);
}

#[test]
fn a_message_stays_within_what_the_organizers_accept() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let rule = "r".repeat(1000);
    for pid in 1..=100 {
        session.observe(prohibited(pid, &rule)).unwrap();
    }
    let mut next = 1;
    while !session.pending().is_empty() {
        let text = message(&session);
        assert!(text.len() <= 64 * 1024, "{}", text.len());
        let changes = parse(&text)["changes"].as_array().unwrap().clone();
        assert!(!changes.is_empty());
        for change in &changes {
            assert_eq!(change["revision"], next);
            next += 1;
        }
        let reply = json!({"version": 1, "session_id": ID, "acknowledged": next - 1});
        receive(&mut session, &reply.to_string()).unwrap();
    }
    assert_eq!(next, 101);
}

#[test]
fn a_reply_outside_the_contract_changes_nothing() {
    let (_folder, path) = new_log();
    let mut session = verified(&path);
    session.observe(prohibited(7, "example.rule")).unwrap();
    let good = json!({
        "version": 1,
        "session_id": ID,
        "acknowledged": 3,
        "decision": {"revision": 3, "action": "OpenReview"},
    });
    let with = |key: &str, value: Value| {
        let mut reply = good.clone();
        reply[key] = value;
        reply.to_string()
    };
    for reply in [
        with("version", json!(2)),
        with("session_id", json!("other")),
        with("unknown", json!(true)),
        with("acknowledged", json!(-3)),
        with("decision", json!({"revision": 3, "action": "Clear"})),
        with("decision", json!({"action": "OpenReview"})),
        with(
            "decision",
            json!({"revision": 3, "action": "OpenReview", "unknown": true}),
        ),
        good.to_string() + &" ".repeat(4096),
        String::new(),
    ] {
        let result = receive(&mut session, &reply);
        assert_eq!(result, Err(SyncError::Rejected), "{reply}");
        assert_eq!(session.pending().len(), 3);
        assert_eq!(session.session().status(), SessionStatus::Suspended);
    }

    // Unchanged, the same reply is accepted once. A repeat of it is harmless.
    let good = good.to_string();
    let accepted = receive(&mut session, &good).unwrap();
    assert!(matches!(accepted, Some(Outcome::Applied(_))));
    let repeated = receive(&mut session, &good);
    assert_eq!(repeated, Ok(Some(Outcome::StaleRevision)));
}

#[test]
fn a_failed_log_is_reported_with_the_last_saved_revision() {
    let (_folder, path) = new_log();
    let mut session = verified(&path);
    let too_big = prohibited(7, &"x".repeat(2 << 20));
    assert_eq!(session.observe(too_big), Err(AuditError::Full));

    let sent = parse(&message(&session));
    assert_eq!(sent["log_failed"], true);
    assert_eq!(sent["status"], "Suspended");
    assert_eq!(sent["revision"], 2);
    assert_eq!(sent["changes"].as_array().unwrap().len(), 2);

    // Reopening saves the restart as revision 3. A decision about the failed state
    // must not match it.
    let decision = decision(2, "OpenReview");
    let refused = Err(SyncError::Audit(AuditError::Unavailable));
    assert_eq!(receive(&mut session, &decision), refused);
    drop(session);
    let mut session = AuditedSession::open(&path, ID).unwrap();
    assert_eq!(parse(&message(&session))["log_failed"], false);
    let stale = receive(&mut session, &decision);
    assert_eq!(stale, Ok(Some(Outcome::StaleRevision)));
}
