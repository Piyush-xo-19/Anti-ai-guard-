//! Every test uses its own real database file in Cargo's `target/tmp`.
mod support;

use anti_ai_guard::audit::{AuditError, AuditedSession};
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::session::{Cause, OrganizerDecision::*, Outcome, SessionStatus::*, Signal};
use rusqlite::Connection;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use support::new_log;

const ID: &str = "fixture-session";

fn preflight() -> Signal {
    Signal::PreflightPassed {
        installed: vec!["fixture.installed".into()],
    }
}

fn prohibited(pid: u32) -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "fixture.tool".into(),
        rule_id: "fixture.rule".into(),
        instance: ProcessInstance {
            boot_id: Some("synthetic-boot".into()),
            pid,
            start_time: Some(u64::MAX),
        },
    }
}

fn with_long_rule(pid: u32, length: usize) -> Signal {
    let mut signal = prohibited(pid);
    if let Signal::ProhibitedExecution { rule_id, .. } = &mut signal {
        *rule_id = "x".repeat(length);
    }
    signal
}

fn verify(session: &mut AuditedSession) {
    session.observe(preflight()).unwrap();
    decide(session, GrantVerification).unwrap();
    assert_eq!(session.session().status(), Verified);
}

fn decide(
    session: &mut AuditedSession,
    decision: anti_ai_guard::session::OrganizerDecision,
) -> Result<Outcome, AuditError> {
    session.decide(session.session().revision(), decision)
}

fn suspended(path: &Path) -> AuditedSession {
    let mut session = AuditedSession::create(path, ID).unwrap();
    verify(&mut session);
    session.observe(prohibited(7)).unwrap();
    assert_eq!(session.session().status(), Suspended);
    session
}

fn revisions(session: &AuditedSession) -> Vec<u64> {
    let entries = session.pending().iter();
    entries.map(|entry| entry.transition.revision).collect()
}

/// Changes the file behind the program's back.
fn edit(path: &Path, sql: &str) {
    Connection::open(path).unwrap().execute_batch(sql).unwrap();
}

#[test]
fn every_kind_of_change_comes_back_unchanged_after_a_restart() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    verify(&mut session);
    session.observe(Signal::LeaseExpired).unwrap();
    verify(&mut session);
    session.observe(Signal::ParticipantStopped).unwrap();
    session.observe(Signal::MonitoringEnded).unwrap();
    session.observe(Signal::MonitoringUnavailable).unwrap();
    session.observe(Signal::AuditUnavailable).unwrap();
    let ambiguous = Signal::AmbiguousExecution {
        tool_id: "fixture.tool".into(),
        rule_id: "fixture.rule".into(),
        instance: ProcessInstance {
            boot_id: None,
            pid: 8,
            start_time: None,
        },
    };
    session.observe(ambiguous).unwrap();
    decide(&mut session, OpenReview).unwrap();
    session.observe(prohibited(7)).unwrap();
    decide(&mut session, Reinstate).unwrap();
    let saved = session.pending().to_vec();
    assert!(saved[0].at_ms > 1_700_000_000_000, "not in milliseconds");
    drop(session);

    let session = AuditedSession::open(&path, ID).unwrap();
    let (last, earlier) = session.pending().split_last().unwrap();
    assert_eq!(earlier, saved);
    assert_eq!(last.transition.cause, Cause::Signal(Signal::AgentRestarted));
    drop(session);

    // A renamed status or cause would make existing files unreadable.
    let names: String = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT group_concat(cause || ' ' || status, ', ' ORDER BY revision) FROM event",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        names,
        "PreflightPassed NotVerified, GrantVerification Verified, LeaseExpired NotVerified, \
         PreflightPassed NotVerified, GrantVerification Verified, ParticipantStopped NotVerified, \
         MonitoringEnded NotVerified, \
         MonitoringUnavailable ActionRequired, AuditUnavailable ActionRequired, \
         AmbiguousExecution ActionRequired, OpenReview UnderReview, \
         ProhibitedExecution UnderReview, Reinstate NotVerified, AgentRestarted NotVerified"
    );
}

/// Reopens the log and checks what must hold after any restart.
fn restart(path: &Path, session: AuditedSession) -> AuditedSession {
    let revision = session.session().revision();
    drop(session);
    let mut session = AuditedSession::open(path, ID).unwrap();
    assert_eq!(session.session().revision(), revision + 1);
    // A preflight from before the restart does not count.
    let grant = decide(&mut session, GrantVerification);
    assert_eq!(grant, Ok(Outcome::NotAllowed));
    session
}

#[test]
fn a_restart_never_resumes_verified_and_keeps_every_hold() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    session.observe(preflight()).unwrap();
    session = restart(&path, session);
    assert_eq!(session.session().status(), NotVerified);

    verify(&mut session);
    session = restart(&path, session);
    assert_eq!(session.session().status(), NotVerified);

    session.observe(Signal::MonitoringUnavailable).unwrap();
    session = restart(&path, session);
    assert_eq!(session.session().status(), ActionRequired);

    verify(&mut session);
    session.observe(prohibited(7)).unwrap();
    session = restart(&path, session);
    assert_eq!(session.session().status(), Suspended);

    decide(&mut session, OpenReview).unwrap();
    session = restart(&path, session);
    assert_eq!(session.session().status(), UnderReview);
}

#[test]
#[ignore = "only launched as a subprocess, and killed, by the next test"]
fn killed_child() {
    let Some(path) = std::env::var_os("GUARD_AUDIT_CHILD") else {
        return;
    };
    let mut session = AuditedSession::create(path.as_ref(), ID).unwrap();
    verify(&mut session);
    for pid in 1..=u32::MAX {
        session.observe(prohibited(pid)).unwrap();
        println!("saved {}", session.session().revision());
    }
}

#[test]
fn killing_the_agent_loses_nothing_it_reported_as_saved() {
    let (_folder, path) = new_log();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "killed_child", "--nocapture"])
        .env("GUARD_AUDIT_CHILD", &path)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut saved = BufReader::new(child.stdout.take().unwrap())
        .lines()
        .filter_map(|line| line.unwrap().strip_prefix("saved ")?.parse::<u64>().ok());
    let reported = saved.nth(20).unwrap();
    // The child is still writing at this point.
    child.kill().unwrap();
    child.wait().unwrap();

    let mut session = AuditedSession::open(&path, ID).unwrap();
    let revision = session.session().revision();
    assert_eq!(session.session().status(), Suspended);
    assert!(revision > reported);
    assert_eq!(revisions(&session), (1..=revision).collect::<Vec<_>>());
    assert_eq!(session.observe(prohibited(1)), Ok(Outcome::Duplicate));
}

fn assert_refused(path: &Path, damage: &str) {
    let before = fs::read(path).unwrap();
    let error = AuditedSession::open(path, ID).err();
    assert_eq!(error, Some(AuditError::Corrupt), "{damage}");
    assert_eq!(fs::read(path).unwrap(), before, "{damage}");
}

#[test]
fn a_damaged_or_foreign_log_is_refused_and_left_as_it_was() {
    for sql in [
        "DELETE FROM event WHERE revision = 2",
        "UPDATE event SET revision = 4 WHERE revision = 3",
        "UPDATE event SET status = 'Verified' WHERE revision = 3",
        "UPDATE event SET cause = 'Other' WHERE revision = 3",
        "UPDATE event SET tool_id = NULL",
        "UPDATE event SET installed = 'not a list'",
        "UPDATE session SET acknowledged = 99",
        "UPDATE session SET id = 'other'",
        "INSERT INTO session VALUES ('other', 0)",
        "CREATE TABLE too_large AS SELECT zeroblob(2 << 20)",
        "PRAGMA user_version = 2",
        "DROP TABLE event",
        "DROP TABLE session",
    ] {
        let (_folder, path) = new_log();
        drop(suspended(&path));
        edit(&path, sql);
        assert_refused(&path, sql);
    }

    let (_folder, path) = new_log();
    drop(suspended(&path));
    let whole = fs::read(&path).unwrap();
    // SQLite does not notice bytes after its last page.
    let mut padded = whole.clone();
    padded.resize((1 << 20) + 1, 0);
    for (damage, bytes) in [
        ("truncated", &whole[..whole.len() / 2]),
        ("padded", &padded[..]),
        ("garbage", b"not a database"),
        ("empty", b""),
    ] {
        fs::write(&path, bytes).unwrap();
        assert_refused(&path, damage);
    }

    // The right session, but its ID is longer than `create` allows.
    let (_folder, path) = new_log();
    drop(suspended(&path));
    let long = "x".repeat(129);
    edit(&path, &format!("UPDATE session SET id = '{long}'"));
    let before = fs::read(&path).unwrap();
    let error = AuditedSession::open(&path, &long).err();
    assert_eq!(error, Some(AuditError::Corrupt));
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn a_missing_log_is_not_replaced_by_a_clean_one() {
    let (_folder, path) = new_log();
    let error = AuditedSession::open(&path, ID).err();
    assert_eq!(error, Some(AuditError::Unavailable));
    assert!(!path.exists());
}

#[test]
fn a_log_has_one_owner_and_is_never_overwritten() {
    let (_folder, path) = new_log();
    let session = suspended(&path);
    let refused = Some(AuditError::Unavailable);
    assert_eq!(AuditedSession::open(&path, ID).err(), refused);
    drop(session);
    assert_eq!(AuditedSession::create(&path, ID).err(), refused);
    let session = AuditedSession::open(&path, ID).unwrap();
    assert_eq!(revisions(&session), [1, 2, 3, 4]);

    let (_folder, path) = new_log();
    edit(&path, "CREATE TABLE theirs (x)");
    assert_eq!(AuditedSession::create(&path, ID).err(), refused);
}

#[test]
fn a_change_too_large_to_send_is_not_saved() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    // Many empty names are small here but large in a message.
    let list = Signal::PreflightPassed {
        installed: vec![String::new(); 2000],
    };
    assert_eq!(session.observe(list), Err(AuditError::Full));
    assert!(session.failed() && session.pending().is_empty());
    drop(session);
    let mut session = AuditedSession::open(&path, ID).unwrap();
    let rule = Signal::ProhibitedExecution {
        tool_id: "t".into(),
        rule_id: "r".repeat(4096),
        instance: ProcessInstance {
            boot_id: None,
            pid: 1,
            start_time: None,
        },
    };
    assert_eq!(session.observe(rule), Err(AuditError::Full));
}

#[test]
fn a_full_log_ends_verification_and_keeps_what_was_saved() {
    // The limit counts bytes, so larger pages do not allow a larger log.
    for page_size in [4096, 65536] {
        let (_folder, path) = new_log();
        drop(AuditedSession::create(&path, ID).unwrap());
        edit(&path, &format!("PRAGMA page_size = {page_size}; VACUUM"));
        let mut session = AuditedSession::open(&path, ID).unwrap();
        verify(&mut session);
        let too_big = session.observe(with_long_rule(7, 2 << 20));
        assert_eq!(too_big, Err(AuditError::Full));
        assert!(session.failed());
        assert_eq!(session.session().status(), Suspended);
        // Nothing was saved, so there is no new revision.
        assert_eq!(session.session().revision(), 3);
        let later = session.observe(preflight());
        assert_eq!(later, Err(AuditError::Unavailable));
        assert_eq!(revisions(&session), [1, 2, 3]);
        session.acknowledge(2).unwrap();
        drop(session);

        assert!(fs::metadata(&path).unwrap().len() <= 1 << 20);
        let mut session = AuditedSession::open(&path, ID).unwrap();
        assert!(!session.failed());
        assert_eq!(session.session().status(), NotVerified);
        assert_eq!(revisions(&session), [3, 4]);
        // An organizer who saw the failure has to look again.
        assert_eq!(session.decide(3, OpenReview), Ok(Outcome::StaleRevision));
    }
}

#[test]
fn a_log_without_room_for_the_restart_can_still_be_sent() {
    let (_folder, path) = new_log();
    // A longer ID could leave no room to save what the organizers confirm.
    let too_long = AuditedSession::create(&path, &"x".repeat(129)).err();
    assert_eq!(too_long, Some(AuditError::Full));
    assert!(!path.exists());
    let id = "x".repeat(128);
    let mut session = AuditedSession::create(&path, &id).unwrap();
    verify(&mut session);
    session.observe(prohibited(7)).unwrap();
    // Each of these fills a page.
    let mut pid = 8;
    while session.observe(with_long_rule(pid, 3900)).is_ok() {
        pid += 1;
    }
    // Restarts are saved too, so a few of them use up the last page.
    let mut last = 0;
    while session.session().revision() != last {
        last = session.session().revision();
        drop(session);
        session = AuditedSession::open(&path, &id).unwrap();
    }
    assert!(session.failed());
    assert_eq!(session.session().status(), Suspended);
    assert_eq!(revisions(&session), (1..=last).collect::<Vec<_>>());
    let later = session.observe(Signal::ParticipantStopped);
    assert_eq!(later, Err(AuditError::Unavailable));
    session.acknowledge(last).unwrap();
    drop(session);
    let session = AuditedSession::open(&path, &id).unwrap();
    assert_eq!(session.pending(), []);
}

#[test]
fn a_decision_or_restart_that_cannot_be_saved_does_not_take_effect() {
    let refuse = "CREATE TRIGGER refuse BEFORE INSERT ON event
        WHEN NEW.cause IN ('GrantVerification', 'Reinstate')
        BEGIN SELECT RAISE(ABORT, 'refused'); END";

    let (_folder, path) = new_log();
    drop(AuditedSession::create(&path, ID).unwrap());
    edit(&path, refuse);
    let mut session = AuditedSession::open(&path, ID).unwrap();
    session.observe(preflight()).unwrap();
    let grant = decide(&mut session, GrantVerification);
    assert_eq!(grant, Err(AuditError::Unavailable));
    assert_eq!(session.session().status(), ActionRequired);

    let (_folder, path) = new_log();
    drop(suspended(&path));
    edit(&path, refuse);
    let mut session = AuditedSession::open(&path, ID).unwrap();
    let reinstate = decide(&mut session, Reinstate);
    assert_eq!(reinstate, Err(AuditError::Unavailable));
    assert_eq!(session.session().status(), Suspended);

    let (_folder, path) = new_log();
    drop(suspended(&path));
    edit(&path, &refuse.replace("Reinstate", "AgentRestarted"));
    let restarted = AuditedSession::open(&path, ID).err();
    assert_eq!(restarted, Some(AuditError::Unavailable));
}

#[test]
fn only_confirmed_changes_leave_the_outbox() {
    let (_folder, path) = new_log();
    let mut session = suspended(&path);
    session.acknowledge(2).unwrap();
    assert_eq!(revisions(&session), [3]);
    // A repeated reply, and one for a change that was never sent.
    session.acknowledge(1).unwrap();
    session.acknowledge(99).unwrap();
    assert_eq!(revisions(&session), [3]);
    drop(session);
    let session = AuditedSession::open(&path, ID).unwrap();
    assert_eq!(revisions(&session), [3, 4]);
}
