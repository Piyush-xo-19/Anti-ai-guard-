//! The organizers' side of the contract, with the real agent code as the laptop.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::organizer::{Organizer, OrganizerError, SessionView, LEASE_MS};
use anti_ai_guard::session::{OrganizerDecision, Outcome, SessionStatus, Signal};
use anti_ai_guard::sync::{message, receive};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;
use support::new_log;

const ID: &str = "example-session";
const DECISIONS: [OrganizerDecision; 3] = [
    OrganizerDecision::GrantVerification,
    OrganizerDecision::OpenReview,
    OrganizerDecision::Reinstate,
];

/// An event with one enrolled participant.
fn event(laptop_log: &Path) -> Organizer {
    let mut organizer = Organizer::create(&laptop_log.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    organizer
}

/// One message and its reply, as a connection would carry them.
fn exchange(organizer: &mut Organizer, laptop: &mut AuditedSession, now: u64) {
    let reply = organizer.receive(ID, &message(laptop), now).unwrap();
    receive(laptop, &reply).unwrap();
}

fn view(organizer: &Organizer, now: u64) -> SessionView {
    organizer.sessions(now).unwrap().remove(0)
}

fn passed() -> Signal {
    Signal::PreflightPassed {
        installed: vec!["codex-cli".into()],
    }
}

fn instance(pid: u32) -> ProcessInstance {
    ProcessInstance {
        boot_id: Some("boot".into()),
        pid,
        start_time: Some(100),
    }
}

fn prohibited(pid: u32) -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "claude-code".into(),
        rule_id: "example.rule".into(),
        instance: instance(pid),
    }
}

fn ambiguous(pid: u32) -> Signal {
    Signal::AmbiguousExecution {
        tool_id: "ollama".into(),
        rule_id: "example.rule".into(),
        instance: instance(pid),
    }
}

/// More than the log takes, which ends like a full disk.
fn unsavable(pid: u32) -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "x".repeat(8192),
        rule_id: "example.rule".into(),
        instance: instance(pid),
    }
}

/// Decides, and lets the laptop take it and report that.
fn decide(
    organizer: &mut Organizer,
    laptop: &mut AuditedSession,
    decision: OrganizerDecision,
) -> SessionView {
    let read = view(organizer, 0).stored;
    organizer.decide(ID, read, decision, 0).unwrap();
    exchange(organizer, laptop, 0);
    exchange(organizer, laptop, 0);
    view(organizer, 0)
}

/// A message written by hand, for reports that the real agent would not send.
fn report(revision: u64, log_failed: bool, changes: &[(u64, &str)]) -> Value {
    let changes: Vec<_> = changes
        .iter()
        .map(|(revision, tool)| {
            json!({
                "revision": revision, "at_ms": 1, "status": "ActionRequired",
                "cause": "AmbiguousExecution", "alert": true, "tool_id": tool,
                "rule_id": "example.rule", "installed": null,
            })
        })
        .collect();
    json!({
        "version": 1, "session_id": ID, "catalog_version": "old-catalog",
        "revision": revision, "log_failed": log_failed, "status": "ActionRequired",
        "changes": changes,
    })
}

fn send(organizer: &mut Organizer, message: &Value, now: u64) -> Value {
    let reply = organizer.receive(ID, &message.to_string(), now).unwrap();
    serde_json::from_str(&reply).unwrap()
}

/// Otherwise the organizers' terminal would ring for it once more.
#[test]
fn an_alert_that_fell_out_of_the_newest_hundred_does_not_come_back() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let tools: Vec<_> = (0..=100).map(|number| format!("tool-{number}")).collect();
    for (revision, tool) in (1..).zip(tools.iter().chain(&tools[..1])) {
        let message = report(revision, false, &[(revision, tool.as_str())]);
        send(&mut organizer, &message, 0);
        let open = organizer.open_alerts(ID).unwrap();
        let open: Vec<_> = open.iter().map(|(_, tool, _)| tool.as_ref()).collect();
        let newest = tools[..revision.min(101) as usize].iter().rev().take(100);
        assert_eq!(open, newest.map(Some).collect::<Vec<_>>());
    }
}

#[test]
fn a_failed_save_stays_on_record_after_the_laptop_starts_again() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    send(&mut organizer, &report(1, true, &[(1, "a")]), 0);
    // The program starts again: its log is open, and the restart is a new change.
    send(&mut organizer, &report(2, false, &[(2, "a")]), 1);
    drop(organizer);
    let organizer = Organizer::open(&path.with_file_name("event.db")).unwrap();
    let seen = view(&organizer, 1);
    assert_eq!((seen.log_failed, seen.failed_before), (false, true));
    // The laptop takes decisions again.
    assert!(organizer.fits(&seen, OrganizerDecision::OpenReview));

    // The report of the failure arrives only after that of the restart.
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    send(&mut organizer, &report(2, false, &[(1, "a"), (2, "a")]), 0);
    send(&mut organizer, &report(1, true, &[(1, "a")]), 1);
    let seen = view(&organizer, 1);
    assert_eq!((seen.log_failed, seen.failed_before), (false, true));
}

#[test]
fn a_suspension_that_could_not_be_saved_lasts_until_a_reinstatement() {
    use OrganizerDecision::*;
    // After the restart, the check passes or finds a tool.
    for (check, status, next) in [
        (passed(), SessionStatus::NotVerified, GrantVerification),
        (ambiguous(3), SessionStatus::ActionRequired, OpenReview),
    ] {
        let (_folder, path) = new_log();
        let mut organizer = event(&path);
        let mut laptop = AuditedSession::create(&path, ID).unwrap();
        laptop.observe(passed()).unwrap();
        exchange(&mut organizer, &mut laptop, 0);
        let read = view(&organizer, 0).stored;
        organizer.decide(ID, read, GrantVerification, 0).unwrap();
        exchange(&mut organizer, &mut laptop, 1);
        exchange(&mut organizer, &mut laptop, 2);
        assert!(laptop.observe(unsavable(2)).is_err());
        let failed = message(&laptop);
        exchange(&mut organizer, &mut laptop, 3);
        assert_eq!(view(&organizer, 3).status, Some(SessionStatus::Suspended));

        // The same command again. The laptop's own log knows no suspension.
        drop(laptop);
        let mut laptop = AuditedSession::open(&path, ID).unwrap();
        laptop.observe(check).unwrap();
        exchange(&mut organizer, &mut laptop, 4);
        drop(organizer);
        let mut organizer = Organizer::open(&path.with_file_name("event.db")).unwrap();
        exchange(&mut organizer, &mut laptop, 5);
        let seen = view(&organizer, 5);
        assert_eq!(seen.status, Some(SessionStatus::Suspended));
        // It is an honest laptop, so nothing says that it was changed.
        assert!(seen.failed_before && !seen.altered);
        let offered = DECISIONS.map(|decision| organizer.fits(&seen, decision));
        assert_eq!(offered, DECISIONS.map(|decision| decision == Reinstate));
        // An honest one never says that it is verified again.
        let mut forged: Value = serde_json::from_str(&message(&laptop)).unwrap();
        forged["status"] = json!("Verified");
        organizer.receive(ID, &forged.to_string(), 5).unwrap();
        let seen = view(&organizer, 5);
        assert!(seen.altered && seen.status == Some(SessionStatus::Suspended));

        organizer.decide(ID, seen.stored, Reinstate, 5).unwrap();
        exchange(&mut organizer, &mut laptop, 6);
        let seen = view(&organizer, 6);
        // Its log knows no suspension, so the page must not wait until it takes the decision.
        assert_eq!((seen.status, seen.waiting), (Some(status), None));
        let offered = DECISIONS.map(|decision| organizer.fits(&seen, decision));
        assert_eq!(offered, DECISIONS.map(|decision| decision == next));
        // The message about the failed save arrives once more, but it is settled.
        organizer.receive(ID, &failed, 6).unwrap();
        assert_eq!(view(&organizer, 6).status, Some(status));
    }
}

#[test]
fn a_late_report_of_a_failed_save_does_not_accuse_a_laptop_with_a_new_grant() {
    use OrganizerDecision::*;
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop.observe(passed()).unwrap();
    exchange(&mut organizer, &mut laptop, 0);
    decide(&mut organizer, &mut laptop, GrantVerification);
    assert!(laptop.observe(unsavable(2)).is_err());
    let late = message(&laptop);

    // The same command again, a passed check and a new grant. Only then the report arrives.
    drop(laptop);
    let mut laptop = AuditedSession::open(&path, ID).unwrap();
    laptop.observe(passed()).unwrap();
    exchange(&mut organizer, &mut laptop, 0);
    let seen = decide(&mut organizer, &mut laptop, GrantVerification);
    assert_eq!(seen.status, Some(SessionStatus::Verified));
    organizer.receive(ID, &late, 0).unwrap();
    exchange(&mut organizer, &mut laptop, 0);
    let seen = view(&organizer, 0);
    assert_eq!(seen.status, Some(SessionStatus::Suspended));
    assert!(!seen.altered);
    let seen = decide(&mut organizer, &mut laptop, Reinstate);
    let expected = (Some(SessionStatus::Verified), None);
    assert_eq!((seen.status, seen.waiting), expected);

    // While its log fails, an honest laptop never says that it is verified.
    assert!(laptop.observe(unsavable(3)).is_err());
    let mut forged: Value = serde_json::from_str(&message(&laptop)).unwrap();
    send(&mut organizer, &forged, 0);
    forged["status"] = json!("Verified");
    send(&mut organizer, &forged, 0);
    assert!(view(&organizer, 0).altered);
}

#[test]
fn a_failed_save_does_not_excuse_a_laptop_that_denies_a_saved_suspension() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut suspended = report(1, true, &[(1, "a")]);
    suspended["status"] = json!("Suspended");
    suspended["changes"][0]["status"] = json!("Suspended");
    send(&mut organizer, &suspended, 0);
    // An honest laptop still finds the suspension in its log when it starts again.
    send(&mut organizer, &report(2, false, &[(2, "b")]), 1);
    let seen = view(&organizer, 1);
    assert_eq!(seen.status, Some(SessionStatus::Suspended));
    assert!(seen.altered);
}

enum Step {
    Found(Signal),
    Organizer(OrganizerDecision),
}

#[test]
fn a_session_runs_to_reinstatement_and_only_fitting_decisions_are_offered() {
    use OrganizerDecision::*;
    use SessionStatus::*;
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    assert_eq!(view(&organizer, 0).status, None);
    let steps = [
        (Step::Found(passed()), NotVerified),
        (Step::Organizer(GrantVerification), Verified),
        (Step::Found(ambiguous(1)), ActionRequired),
        (Step::Organizer(OpenReview), UnderReview),
        (Step::Organizer(Reinstate), NotVerified),
        (Step::Found(passed()), NotVerified),
        (Step::Organizer(GrantVerification), Verified),
        (Step::Found(prohibited(2)), Suspended),
        (Step::Organizer(Reinstate), NotVerified),
        (Step::Found(prohibited(3)), ActionRequired),
    ];
    let mut now = 1000;
    for (step, expected) in steps {
        match step {
            Step::Found(signal) => drop(laptop.observe(signal).unwrap()),
            Step::Organizer(decision) => {
                let read = view(&organizer, now).stored;
                organizer.decide(ID, read, decision, now).unwrap();
                assert_eq!(view(&organizer, now).waiting, Some(decision));
                exchange(&mut organizer, &mut laptop, now);
            }
        }
        // The next message tells the organizers what became of it.
        now += 5000;
        exchange(&mut organizer, &mut laptop, now);
        let seen = view(&organizer, now);
        assert_eq!(seen.status, Some(expected));
        assert_eq!(seen.revision, laptop.session().revision());
        assert_eq!(seen.waiting, None);
        assert!(seen.current && !seen.gap && !seen.altered && !seen.log_lost);
        assert!(laptop.pending().is_empty(), "all changes were confirmed");
        for decision in DECISIONS {
            let mut copy = laptop.session().clone();
            let accepted = matches!(copy.decide(seen.revision, decision), Outcome::Applied(_));
            assert_eq!(
                organizer.fits(&seen, decision),
                accepted,
                "{decision:?} while {expected:?}"
            );
        }
    }
    let changes = organizer.changes(ID).unwrap();
    let revisions: Vec<_> = changes.iter().map(|change| change.revision).collect();
    assert_eq!(revisions, (1..=10).collect::<Vec<_>>());
    assert_eq!(changes[0].installed.as_deref(), Some(r#"["codex-cli"]"#));
    assert!(changes[7].alert);
    assert_eq!(changes[7].tool_id.as_deref(), Some("claude-code"));
}

#[test]
fn a_grant_needs_a_fresh_check_from_a_laptop_with_the_same_rules() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    let grant = OrganizerDecision::GrantVerification;
    let refused = Err(OrganizerError::NotAllowed);
    assert_eq!(organizer.decide(ID, 0, grant, 0), refused);
    laptop.observe(passed()).unwrap();
    exchange(&mut organizer, &mut laptop, 1000);

    // A silent laptop is no longer current, and an old view cannot decide.
    let later = 1000 + LEASE_MS;
    assert!(view(&organizer, later - 1).current);
    assert!(!view(&organizer, later).current);
    assert_eq!(organizer.decide(ID, 1, grant, later), refused);
    exchange(&mut organizer, &mut laptop, later);
    assert_eq!(organizer.decide(ID, 0, grant, later), refused);
    assert_eq!(organizer.decide("nobody", 1, grant, later), refused);
    organizer.decide(ID, 1, grant, later).unwrap();

    // Another catalog may not know a newer tool.
    let mut old = report(2, false, &[]);
    old["status"] = json!("NotVerified");
    old["changes"] = json!([{
        "revision": 2, "at_ms": 1, "status": "NotVerified", "cause": "PreflightPassed",
        "alert": false, "tool_id": null, "rule_id": null, "installed": [],
    }]);
    let now = 2 * LEASE_MS;
    send(&mut organizer, &old, now);
    let read = view(&organizer, now).stored;
    assert_eq!(organizer.decide(ID, read, grant, now), refused);
}

#[test]
fn a_refused_message_stores_nothing() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let rejected = Err(OrganizerError::Rejected);
    let good = report(2, false, &[(1, "a"), (2, "b")]);
    assert_eq!(organizer.receive("nobody", &good.to_string(), 0), rejected);
    let changed = |at: &str, value: Value| {
        let mut message = good.clone();
        *message.pointer_mut(at).unwrap() = value;
        message.to_string()
    };
    let mut unknown = good.clone();
    unknown["pid"] = json!(7);
    let too_long = good.to_string() + &" ".repeat(64 * 1024);
    for message in [
        changed("/version", json!(2)),
        changed("/session_id", json!("another")),
        changed("/status", json!("Fine")),
        changed("/changes/0/cause", json!("Fine")),
        changed("/changes/1/revision", json!(1)),
        changed("/changes/1/revision", json!(3)),
        changed("/revision", json!(u64::MAX)),
        // More text in one change than a laptop's log saves.
        changed("/changes/0/tool_id", json!("x".repeat(4096))),
        changed("/changes/0/installed", json!(vec!["x"; 1024])),
        unknown.to_string(),
        too_long,
        "{".into(),
    ] {
        assert_eq!(organizer.receive(ID, &message, 0), rejected, "{message}");
    }
    assert_eq!(view(&organizer, 0).status, None);
    assert!(organizer.changes(ID).unwrap().is_empty());
    assert_eq!(organizer.enroll(ID), Err(OrganizerError::Rejected));
    assert_eq!(
        organizer.enroll(&"x".repeat(129)),
        Err(OrganizerError::Rejected)
    );
}

#[test]
fn missing_changed_and_lost_changes_are_shown() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let reply = send(&mut organizer, &report(1, false, &[(1, "a")]), 0);
    assert_eq!(reply["acknowledged"], 1);
    // The same change again is harmless.
    send(&mut organizer, &report(1, false, &[(1, "a")]), 0);
    let seen = view(&organizer, 0);
    assert!(!seen.gap && !seen.altered);

    // Revision 2 never arrived.
    send(&mut organizer, &report(3, false, &[(3, "c")]), 0);
    assert!(view(&organizer, 0).gap);

    // Another revision 3 is kept beside the first, so no alert is lost.
    let reply = send(&mut organizer, &report(3, false, &[(3, "other")]), 0);
    assert_eq!(reply["acknowledged"], 3);
    assert!(view(&organizer, 0).altered);
    assert_eq!(organizer.changes(ID).unwrap().len(), 3);

    // A log that stays behind lost changes. One late message is not enough.
    let reply = send(&mut organizer, &report(1, false, &[]), 1000);
    assert_eq!(reply["acknowledged"], 1);
    assert!(!view(&organizer, 1000).log_lost);
    send(&mut organizer, &report(1, false, &[]), 11_000);
    let seen = view(&organizer, 11_000);
    assert!(seen.log_lost);
    assert_eq!(seen.revision, 3);
    // Such a laptop would refuse any decision for revision 3.
    assert!(!organizer.fits(&seen, OrganizerDecision::OpenReview));
    send(&mut organizer, &report(3, false, &[]), 12_000);
    assert!(!view(&organizer, 30_000).log_lost);

    // A failed log stays failed when an older report arrives late, and gets no decision.
    let review = OrganizerDecision::OpenReview;
    organizer.decide(ID, 3, review, 12_000).unwrap();
    let reply = send(&mut organizer, &report(3, true, &[]), 13_000);
    assert_eq!(reply["decision"], Value::Null);
    send(&mut organizer, &report(3, false, &[]), 14_000);
    let seen = view(&organizer, 14_000);
    assert!(seen.log_failed);
    assert!(!organizer.fits(&seen, review));

    // A restart must not hide that the log is behind, not even at its first moment.
    send(&mut organizer, &report(1, false, &[]), 15_000);
    assert!(!view(&organizer, 15_000).log_lost);
    drop(organizer);
    let mut organizer = Organizer::open(&path.with_file_name("event.db")).unwrap();
    assert!(view(&organizer, 0).log_lost);
    send(&mut organizer, &report(1, false, &[]), 1);
    assert!(view(&organizer, 1).log_lost);
    // It ends when the log has caught up.
    send(&mut organizer, &report(3, false, &[]), 2);
    assert!(!view(&organizer, 2).log_lost);
}

#[test]
fn a_laptop_that_claims_to_be_verified_without_a_grant_is_not() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop.observe(passed()).unwrap();
    let mut forged: Value = serde_json::from_str(&message(&laptop)).unwrap();
    forged["status"] = json!("Verified");
    forged["changes"][0]["status"] = json!("Verified");
    send(&mut organizer, &forged, 0);
    let seen = view(&organizer, 0);
    assert_eq!(seen.status, Some(SessionStatus::NotVerified));
    assert!(seen.overruled);
    for decision in DECISIONS {
        assert!(!organizer.fits(&seen, decision), "{decision:?}");
    }
    // Nor does a silence count as that of a verified laptop.
    send(&mut organizer, &forged, LEASE_MS);
    assert_eq!(view(&organizer, LEASE_MS).silent_ms, 0);
    // It stays marked, whatever it says next.
    send(&mut organizer, &report(2, false, &[(2, "a")]), LEASE_MS);
    let seen = view(&organizer, LEASE_MS);
    assert_eq!(seen.status, Some(SessionStatus::ActionRequired));
    assert!(!seen.overruled && seen.altered);
}

#[test]
fn a_new_log_does_not_end_a_suspension_or_a_review() {
    use OrganizerDecision::*;
    use SessionStatus::*;
    for held in [Suspended, UnderReview] {
        let (_folder, path) = new_log();
        let mut organizer = event(&path);
        let mut laptop = AuditedSession::create(&path, ID).unwrap();
        laptop.observe(passed()).unwrap();
        exchange(&mut organizer, &mut laptop, 0);
        decide(&mut organizer, &mut laptop, GrantVerification);
        laptop.observe(prohibited(1)).unwrap();
        exchange(&mut organizer, &mut laptop, 0);
        if held == UnderReview {
            decide(&mut organizer, &mut laptop, OpenReview);
        }
        let seen = view(&organizer, 0);
        assert_eq!(seen.status, Some(held));
        assert!(!seen.overruled && !seen.altered);

        // The participant deletes the log and starts again until the new one is longer.
        drop(laptop);
        std::fs::remove_file(&path).unwrap();
        let mut laptop = AuditedSession::create(&path, ID).unwrap();
        while laptop.session().revision() <= seen.revision {
            laptop.observe(passed()).unwrap();
        }
        exchange(&mut organizer, &mut laptop, 0);
        let seen = view(&organizer, 0);
        assert_eq!(seen.status, Some(held));
        assert!(seen.overruled && seen.altered);
        let mut offered = DECISIONS.to_vec();
        offered.retain(|decision| organizer.fits(&seen, *decision));
        assert_eq!(offered, [Reinstate]);

        // The organizers can end it, although this laptop has nothing to end.
        let seen = decide(&mut organizer, &mut laptop, Reinstate);
        assert_eq!((seen.status, seen.waiting), (Some(NotVerified), None));
        let seen = decide(&mut organizer, &mut laptop, GrantVerification);
        assert_eq!((seen.status, seen.overruled), (Some(Verified), false));
    }
}

#[test]
fn a_decision_does_not_count_for_what_arrives_later_under_an_older_revision() {
    use OrganizerDecision::*;
    use SessionStatus::*;
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop.observe(ambiguous(1)).unwrap();
    exchange(&mut organizer, &mut laptop, 0);
    assert!(view(&organizer, 0).unanswered);
    decide(&mut organizer, &mut laptop, OpenReview);
    let seen = decide(&mut organizer, &mut laptop, Reinstate);
    assert_eq!((seen.status, seen.unanswered), (Some(NotVerified), false));

    // The log is changed. What it now sends was not there when they decided.
    let mut other = report(1, false, &[(1, "other")]);
    send(&mut organizer, &other, 0);
    let seen = view(&organizer, 0);
    assert_eq!((seen.status, seen.unanswered), (Some(NotVerified), true));
    other["changes"][0]["status"] = json!("Suspended");
    send(&mut organizer, &other, 0);
    let seen = view(&organizer, 0);
    assert_eq!((seen.status, seen.overruled), (Some(Suspended), true));
}

#[test]
fn a_change_that_the_laptop_says_is_stored_must_be_here() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let reply = send(&mut organizer, &report(4, false, &[]), 0);
    assert_eq!(reply["acknowledged"], Value::Null);
    assert!(view(&organizer, 0).gap);
}

#[test]
fn neither_ordinary_changes_nor_alerts_push_the_other_out_of_the_newest_ones() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let changes: Vec<_> = (1..=8).map(|revision| (revision, "a")).collect();
    let mut message = report(8, false, &changes);
    for ordinary in 3..8 {
        message["changes"][ordinary]["alert"] = json!(false);
    }
    send(&mut organizer, &message, 0);
    let newest = organizer.newest_changes(ID, 2).unwrap();
    let newest: Vec<_> = newest.iter().map(|change| change.revision).collect();
    assert_eq!(newest, [8, 7, 3, 2]);
}

#[test]
fn the_highest_revision_is_stored_like_any_other() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let highest = i64::MAX as u64;
    for tool in ["a", "b"] {
        send(
            &mut organizer,
            &report(highest, false, &[(highest, tool)]),
            0,
        );
    }
    assert!(view(&organizer, 0).altered);
    assert_eq!(organizer.changes(ID).unwrap().len(), 2);
}

#[test]
fn an_event_is_still_there_after_a_restart() {
    let (_folder, path) = new_log();
    let database = path.with_file_name("event.db");
    assert!(Organizer::open(&database).is_err());
    let mut organizer = event(&path);
    send(&mut organizer, &report(1, false, &[(1, "a")]), 0);
    // Nobody is current before the next message.
    let mut before = view(&organizer, 0);
    before.current = false;
    drop(organizer);
    assert!(Organizer::create(&database).is_err());
    let organizer = Organizer::open(&database).unwrap();
    // A second server must not answer for the same event.
    assert!(Organizer::open(&database).is_err());
    assert_eq!(view(&organizer, 0), before);
    assert_eq!(organizer.changes(ID).unwrap().len(), 1);
}

#[test]
fn only_what_a_message_carried_is_confirmed() {
    let (_folder, log) = new_log();
    let mut organizer = event(&log);
    send(&mut organizer, &report(2, false, &[(1, "a"), (2, "b")]), 0);
    // The laptop's log was rolled back: it now has two other changes and sends the first.
    let reply = send(&mut organizer, &report(2, false, &[(1, "c")]), 1);
    assert_eq!(reply["acknowledged"], 1);
    assert!(view(&organizer, 1).altered);

    // The laptop drops what is confirmed, so a jump inside a message stops that.
    let reply = send(&mut organizer, &report(5, false, &[(3, "d"), (5, "e")]), 2);
    assert_eq!(reply["acknowledged"], 3);
    assert!(view(&organizer, 2).gap);
}

#[test]
fn a_waiting_decision_is_dropped_when_a_later_report_takes_its_ground_away() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop.observe(passed()).unwrap();
    let sent: Value = serde_json::from_str(&message(&laptop)).unwrap();
    send(&mut organizer, &sent, 1000);
    let grant = OrganizerDecision::GrantVerification;
    organizer.decide(ID, 1, grant, 1000).unwrap();
    // The same report again, also after a silence: the grant is repeated.
    let later = 2000 + LEASE_MS;
    for now in [2000, later] {
        let reply = send(&mut organizer, &sent, now);
        assert_eq!(reply["decision"]["action"], "GrantVerification");
    }
    // At the same revision, the laptop now has other rules.
    let mut other = sent.clone();
    other["catalog_version"] = json!("old-catalog");
    assert_eq!(send(&mut organizer, &other, later)["decision"], Value::Null);
    assert_eq!(view(&organizer, later).waiting, None);

    // A changed history drops a decision even if the status still allows it.
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let review = OrganizerDecision::OpenReview;
    send(&mut organizer, &report(1, false, &[(1, "a")]), 0);
    organizer.decide(ID, 1, review, 0).unwrap();
    let reply = send(&mut organizer, &report(1, false, &[(1, "a")]), 1);
    assert_eq!(reply["decision"]["action"], "OpenReview");
    let reply = send(&mut organizer, &report(1, false, &[(1, "b")]), 2);
    assert_eq!(reply["decision"], Value::Null);
}

#[test]
fn a_grant_counts_only_if_the_laptop_took_it_while_it_was_waiting() {
    for changed_history in [false, true] {
        let (_folder, path) = new_log();
        let mut organizer = event(&path);
        let mut laptop = AuditedSession::create(&path, ID).unwrap();
        laptop.observe(passed()).unwrap();
        let mut forged: Value = serde_json::from_str(&message(&laptop)).unwrap();
        send(&mut organizer, &forged, 0);
        let grant = OrganizerDecision::GrantVerification;
        organizer.decide(ID, 1, grant, 0).unwrap();
        if changed_history {
            // It comes together with the claim.
            forged["changes"][0]["at_ms"] = json!(1);
        } else {
            // With other rules the grant is dropped before the claim.
            forged["catalog_version"] = json!("old-catalog");
            send(&mut organizer, &forged, 0);
            assert_eq!(view(&organizer, 0).waiting, None);
        }
        forged["revision"] = json!(2);
        forged["status"] = json!("Verified");
        forged["changes"].as_array_mut().unwrap().push(json!({
            "revision": 2, "at_ms": 1, "status": "Verified", "cause": "GrantVerification",
            "alert": false, "tool_id": null, "rule_id": null, "installed": null,
        }));
        send(&mut organizer, &forged, 0);
        let seen = view(&organizer, 0);
        assert_eq!(seen.status, Some(SessionStatus::NotVerified));
        assert!(seen.overruled && seen.altered);
    }
}

#[test]
fn a_report_is_stored_only_together_with_the_end_of_a_decision() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let review = OrganizerDecision::OpenReview;
    send(&mut organizer, &report(1, false, &[(1, "a")]), 0);
    organizer.decide(ID, 1, review, 0).unwrap();
    drop(organizer);
    // This stands for a crash at the moment when the decision has to be dropped.
    let database = path.with_file_name("event.db");
    let crash = "CREATE TRIGGER crash BEFORE UPDATE OF decision ON session
        BEGIN SELECT RAISE(ABORT, 'crash'); END";
    let changed = Connection::open(&database).unwrap().execute_batch(crash);
    changed.unwrap();
    let mut organizer = Organizer::open(&database).unwrap();
    let failed = organizer.receive(ID, &report(1, true, &[]).to_string(), 1);
    assert_eq!(failed, Err(OrganizerError::Storage));
    let seen = view(&organizer, 1);
    assert_eq!((seen.log_failed, seen.waiting), (false, Some(review)));
    // Nor does the laptop count as heard from.
    assert!(!seen.current);
}

#[test]
fn a_decision_waits_until_the_laptop_has_nothing_left_to_send() {
    // An older copy of a log can reach the same revision with other content. One message
    // holds only the oldest changes, which can all be ones that both copies share.
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    send(&mut organizer, &report(2, false, &[(1, "a"), (2, "b")]), 0);
    let review = OrganizerDecision::OpenReview;
    organizer.decide(ID, 2, review, 0).unwrap();
    let part = report(2, false, &[(1, "a")]);
    assert_eq!(send(&mut organizer, &part, 1)["decision"], Value::Null);
    // A laptop at an older revision would refuse it, so it does not go out either.
    let older = report(1, false, &[]);
    assert_eq!(send(&mut organizer, &older, 1)["decision"], Value::Null);
    // The same history: the rest arrives, and the decision with it.
    let reply = send(&mut organizer, &report(2, false, &[(2, "b")]), 2);
    assert_eq!(reply["decision"]["action"], "OpenReview");
    // Another history: other content arrives, and the decision is gone.
    send(&mut organizer, &part, 3);
    let reply = send(&mut organizer, &report(2, false, &[(2, "c")]), 4);
    assert_eq!(reply["decision"], Value::Null);
    assert_eq!(view(&organizer, 4).waiting, None);
}

#[test]
fn an_organizer_decides_only_on_all_that_is_stored() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let review = OrganizerDecision::OpenReview;
    // The change behind the status is still on its way, after an older one.
    send(&mut organizer, &report(2, false, &[(1, "a")]), 0);
    assert!(!organizer.fits(&view(&organizer, 0), review));
    send(&mut organizer, &report(2, false, &[(2, "b")]), 1);
    let read = organizer.changes(ID).unwrap().len() as u64;
    // Another version of it arrives while the organizer reads the first one.
    send(&mut organizer, &report(2, false, &[(2, "c")]), 2);
    let refused = Err(OrganizerError::NotAllowed);
    assert_eq!(organizer.decide(ID, read, review, 2), refused);
    organizer.decide(ID, read + 1, review, 2).unwrap();

    // A second click on the same button is not a second decision.
    organizer.decide(ID, read + 1, review, 3).unwrap();
    assert_eq!(view(&organizer, 3).waiting, Some(review));
    assert_eq!(organizer.decisions(ID).unwrap().len(), 1);
}

#[test]
fn only_long_silences_of_a_verified_laptop_are_added_up() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut laptop = AuditedSession::create(&path, ID).unwrap();
    laptop.observe(passed()).unwrap();
    exchange(&mut organizer, &mut laptop, 0);
    // Nobody relied on the laptop yet.
    let mut now = 9 * LEASE_MS;
    exchange(&mut organizer, &mut laptop, now);
    let grant = OrganizerDecision::GrantVerification;
    organizer.decide(ID, 1, grant, now).unwrap();
    exchange(&mut organizer, &mut laptop, now);
    exchange(&mut organizer, &mut laptop, now);
    for (silence, counted) in [
        (LEASE_MS - 1, 0),
        (LEASE_MS, LEASE_MS),
        (2 * LEASE_MS, 3 * LEASE_MS),
    ] {
        now += silence;
        exchange(&mut organizer, &mut laptop, now);
        assert_eq!(view(&organizer, now).silent_ms, counted);
    }
    // The time starts again with the organizers' program. A laptop that is back at once was
    // not away, and what was counted before stays.
    for (back, counted) in [(LEASE_MS - 1, 3 * LEASE_MS), (LEASE_MS, 4 * LEASE_MS)] {
        drop(organizer);
        organizer = Organizer::open(&path.with_file_name("event.db")).unwrap();
        exchange(&mut organizer, &mut laptop, back);
        assert_eq!(view(&organizer, back).silent_ms, counted);
    }
}

/// The power goes off in the middle of a write. What was stored before it still counts.
#[test]
fn an_event_can_be_read_after_a_crash() {
    let (_folder, path) = new_log();
    let file = |name| path.with_file_name(name);
    let database = file("event.db");
    Organizer::create(&database).unwrap().enroll(ID).unwrap();
    let whole = std::fs::read(&database).unwrap();
    // More than SQLite keeps in memory, so that a part is in the file before it counts.
    let writing = Connection::open(&database).unwrap();
    let half = "BEGIN; DELETE FROM session; CREATE TABLE filler AS
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 5000)
        SELECT randomblob(1000) FROM n";
    writing.execute_batch(half).unwrap();
    std::fs::copy(&database, file("crashed.db")).unwrap();
    std::fs::copy(file("event.db-journal"), file("crashed.db-journal")).unwrap();
    assert_ne!(std::fs::read(file("crashed.db")).unwrap(), whole);
    let event = Organizer::read(&file("crashed.db")).unwrap();
    assert_eq!(event.sessions(0).unwrap()[0].id, ID);
}

#[test]
fn the_file_of_another_version_is_refused() {
    let (_folder, path) = new_log();
    Organizer::create(&path).unwrap();
    assert!(Organizer::open(&path).is_ok() && Organizer::read(&path).is_ok());
    let other = Connection::open(&path).unwrap();
    other.pragma_update(None, "user_version", 4).unwrap();
    drop(other);
    assert!(Organizer::open(&path).is_err() && Organizer::read(&path).is_err());
}

#[test]
fn an_older_decision_sent_again_does_not_replace_a_newer_one() {
    let (_folder, path) = new_log();
    let mut organizer = event(&path);
    let mut suspended = report(1, false, &[(1, "a")]);
    suspended["status"] = json!("Suspended");
    send(&mut organizer, &suspended, 0);
    let looked_at = view(&organizer, 0).stored;
    let reinstate = OrganizerDecision::Reinstate;
    organizer.decide(ID, looked_at, reinstate, 1).unwrap();
    let newer = view(&organizer, 2).stored;
    let review = OrganizerDecision::OpenReview;
    organizer.decide(ID, newer, review, 2).unwrap();
    // A browser can repeat a request, and another window can still show the older page.
    let again = organizer.decide(ID, looked_at, reinstate, 3);
    assert_eq!(again, Err(OrganizerError::NotAllowed));
    let reply = send(&mut organizer, &suspended, 4);
    assert_eq!(reply["decision"]["action"], "OpenReview");
    // The replaced one can still be read. The times are those of this computer's clock.
    let made = organizer.decisions(ID).unwrap();
    assert!(made.iter().all(|made| made.at_ms > 1_700_000_000_000));
    let made: Vec<_> = made.iter().map(|made| &*made.action).collect();
    assert_eq!(made, ["Reinstate", "OpenReview"]);
}
