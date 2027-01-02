//! The participant's side of a whole run, with the real organizers' store. The event
//! source is made up, and the connection is a function call.
mod support;

use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::participant::{run, Link};
use anti_ai_guard::runtime::{session::Config, source::EventSource, ProcessEvent, SourceError};
use anti_ai_guard::session::{OrganizerDecision, SessionStatus, Signal};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::new_log;

const ID: &str = "example-session";
const NOW: u64 = 1_000_000;

#[derive(Default)]
struct Source {
    findings: Arc<Mutex<Vec<Signal>>>,
    denied: bool,
    /// Set once the first scan is through, which takes this long.
    scanned: Arc<AtomicBool>,
    scan_takes: Duration,
    /// Set to make the watch fail for good.
    broken: Arc<AtomicBool>,
}
impl EventSource for Source {
    fn start(&mut self) -> Result<(), SourceError> {
        if self.denied {
            return Err(SourceError::AccessDenied);
        }
        Ok(())
    }
    fn poll(&mut self, _: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        if self.broken.load(Ordering::Relaxed) {
            return Err(SourceError::AccessDenied);
        }
        Ok(None)
    }
    fn take_signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.findings.lock().unwrap())
    }
    fn snapshot(&mut self, _: &AtomicBool) -> Result<(), SourceError> {
        std::thread::sleep(self.scan_takes);
        self.scanned.store(true, Ordering::Relaxed);
        Ok(())
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        Ok(())
    }
}

fn passed() -> Vec<Signal> {
    vec![Signal::PreflightPassed {
        installed: vec!["codex-cli".into()],
    }]
}

fn found() -> Signal {
    Signal::ProhibitedExecution {
        tool_id: "claude-code".into(),
        rule_id: "example.rule".into(),
        instance: ProcessInstance {
            boot_id: Some("boot".into()),
            pid: 7,
            start_time: Some(100),
        },
    }
}

#[test]
fn a_grant_and_then_a_tool_reach_the_participant_and_the_organizers() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut source = Source::default();
    let findings = source.findings.clone();
    let cancelled = AtomicBool::new(false);
    let (mut granted, mut started) = (false, false);
    let alerted = AtomicBool::new(false);
    let mut exchange = |message: &str| {
        let mut reply = organizer.receive(ID, message, NOW).unwrap();
        let status = organizer.sessions(NOW).unwrap()[0].status;
        if !granted {
            granted = organizer
                .decide(ID, 1, OrganizerDecision::GrantVerification, NOW)
                .is_ok();
            reply = organizer.receive(ID, message, NOW).unwrap();
        } else if status == Some(SessionStatus::Verified) && !started {
            findings.lock().unwrap().push(found());
            started = true;
        } else if status == Some(SessionStatus::Suspended) && alerted.load(Ordering::Relaxed) {
            cancelled.store(true, Ordering::Relaxed);
        }
        Some(reply)
    };
    let (mut told, mut alerts) = (Vec::new(), Vec::new());
    // Selecting text in a console window can hold up whoever writes to it. Here that lasts
    // until the organizers know of the tool, and the alert has come in front of the window.
    let mut tell = |line: &str| {
        let limit = Instant::now() + Duration::from_secs(10);
        while !cancelled.load(Ordering::Relaxed) {
            assert!(Instant::now() < limit, "the window held up the rest");
            std::thread::sleep(Duration::from_millis(5));
        }
        told.push(line.to_owned());
    };
    let mut alert = |line: &str| {
        alerts.push(line.to_owned());
        alerted.store(true, Ordering::Relaxed);
    };
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut alert,
        every: Duration::from_millis(20),
    };
    // The duration only ends the test if something above goes wrong.
    let config = Config::for_event(true, 20).unwrap();
    let summary = run(
        &mut session,
        passed(),
        &mut source,
        config,
        link,
        &cancelled,
    );

    assert!(summary.cancelled);
    assert_eq!(session.session().status(), SessionStatus::Suspended);
    assert!(session.pending().is_empty());
    let seen = &organizer.sessions(NOW).unwrap()[0];
    assert_eq!(seen.status, Some(SessionStatus::Suspended));
    let changes = organizer.changes(ID).unwrap();
    let alert = changes.iter().find(|change| change.alert).unwrap();
    assert_eq!(alert.tool_id.as_deref(), Some("claude-code"));
    let expected = [
        "The check passed.",
        "An organizer verified",
        "claude-code is running.",
    ];
    assert_eq!(told.len(), expected.len(), "{told:?}");
    for (line, start) in told.iter().zip(expected) {
        assert!(line.starts_with(start), "{told:?}");
    }
    // Only the tool is an alert.
    assert_eq!(alerts, told[2..]);
}

#[test]
fn a_message_that_hangs_holds_up_no_alert() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut source = Source::default();
    let findings = source.findings.clone();
    let (alerted, cancelled) = (AtomicBool::new(false), AtomicBool::new(false));
    // The tool starts while a message is on its way. It hangs until the participant knows.
    let mut exchange = |_: &str| {
        findings.lock().unwrap().push(found());
        let limit = Instant::now() + Duration::from_secs(5);
        while !alerted.load(Ordering::Relaxed) {
            assert!(Instant::now() < limit, "the message held up the alert");
            std::thread::sleep(Duration::from_millis(5));
        }
        cancelled.store(true, Ordering::Relaxed);
        None
    };
    let mut tell = |line: &str| {
        if line.starts_with("claude-code is running.") {
            alerted.store(true, Ordering::Relaxed);
        }
    };
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut |_| {},
        every: Duration::from_millis(20),
    };
    let config = Config::for_event(true, 10).unwrap();
    let check = passed();
    run(&mut session, check, &mut source, config, link, &cancelled);
    // It is saved as well, for the organizers.
    let causes = session.pending().iter().map(|entry| &entry.transition);
    assert_eq!(causes.filter(|change| change.alert).count(), 1);
}

#[test]
fn an_unreachable_organizer_is_said_once_and_nothing_is_lost() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let cancelled = AtomicBool::new(false);
    let mut calls = 0;
    let mut exchange = |message: &str| {
        calls += 1;
        match calls {
            1 | 2 => None,
            3 => Some("not a reply".to_owned()),
            _ => {
                cancelled.store(true, Ordering::Relaxed);
                Some(organizer.receive(ID, message, NOW).unwrap())
            }
        }
    };
    let mut told = Vec::new();
    let mut tell = |line: &str| told.push(line.to_owned());
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut |line| panic!("{line}"),
        every: Duration::from_millis(20),
    };
    let config = Config::for_event(true, 20).unwrap();
    run(
        &mut session,
        passed(),
        &mut Source::default(),
        config,
        link,
        &cancelled,
    );

    assert!(session.pending().is_empty());
    assert_eq!(organizer.changes(ID).unwrap()[0].cause, "PreflightPassed");
    let count = |start: &str| told.iter().filter(|line| line.starts_with(start)).count();
    assert_eq!(count("The organizers cannot be reached."), 1, "{told:?}");
    assert_eq!(count("The organizers can be reached again."), 1, "{told:?}");
}

#[test]
fn a_long_record_is_sent_without_a_pause() {
    // Once the run is over as it starts, and once it goes on until the organizers have it all.
    for over in [true, false] {
        let (_folder, path) = new_log();
        let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
        organizer.enroll(ID).unwrap();
        let mut session = AuditedSession::create(&path, ID).unwrap();
        // Found while the organizers could not be reached. With such an ID, 20 fill a message.
        for pid in 1..=120 {
            let instance = ProcessInstance {
                boot_id: Some("boot".into()),
                pid,
                start_time: Some(100),
            };
            let found = Signal::AmbiguousExecution {
                tool_id: "x".repeat(3000),
                rule_id: "example.rule".into(),
                instance,
            };
            session.observe(found).unwrap();
        }
        let cancelled = AtomicBool::new(over);
        let mut exchange = |message: &str| {
            let reply = organizer.receive(ID, message, NOW).unwrap();
            if organizer.changes(ID).unwrap().len() >= 120 {
                cancelled.store(true, Ordering::Relaxed);
            }
            Some(reply)
        };
        let mut told = Vec::new();
        let mut tell = |line: &str| told.push(line.to_owned());
        let link = Link {
            exchange: &mut exchange,
            tell: &mut tell,
            alert: &mut |_| {},
            every: Duration::from_secs(60),
        };
        let config = Config::for_event(true, 5).unwrap();
        let mut source = Source::default();
        let summary = run(&mut session, vec![], &mut source, config, link, &cancelled);

        assert!(summary.cancelled, "it paused until the time was over");
        assert!(session.pending().is_empty());
        assert_eq!(told, Vec::<String>::new());
    }
}

#[test]
fn a_network_that_comes_back_at_the_end_still_gets_the_record() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut first = None;
    let mut exchange = |message: &str| {
        let away = first.get_or_insert_with(Instant::now).elapsed();
        (away >= Duration::from_millis(150)).then(|| organizer.receive(ID, message, NOW).unwrap())
    };
    let mut told = Vec::new();
    let mut tell = |line: &str| told.push(line.to_owned());
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut |_| {},
        every: Duration::from_millis(200),
    };
    let config = Config::for_event(true, 5).unwrap();
    let mut source = Source::default();
    let over = AtomicBool::new(true);
    run(&mut session, passed(), &mut source, config, link, &over);

    assert!(session.pending().is_empty(), "{told:?}");
    assert!(!told.iter().any(|line| line.starts_with("Part of your")));
}

#[test]
fn a_save_that_fails_with_the_last_reply_still_reaches_the_organizers() {
    let (_folder, path) = new_log();
    let mut organizer = Organizer::create(&path.with_file_name("event.db")).unwrap();
    organizer.enroll(ID).unwrap();
    drop(AuditedSession::create(&path, ID).unwrap());
    let refuse = "CREATE TRIGGER refuse BEFORE INSERT ON event
        WHEN NEW.cause = 'OpenReview' BEGIN SELECT RAISE(ABORT, 'refused'); END";
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(refuse).unwrap();
    drop(db);
    let mut session = AuditedSession::open(&path, ID).unwrap();
    let mut source = Source::default();
    let broken = source.broken.clone();
    let mut calls = 0;
    // The first message goes out at once, the second reports that the watch failed, and the
    // third follows the end of the watch. Its reply confirms all and carries a decision.
    // Only the failure is news for the watch, so no second message can come before its end.
    let mut exchange = |message: &str| {
        calls += 1;
        let mut reply = organizer.receive(ID, message, NOW).unwrap();
        if calls == 1 {
            broken.store(true, Ordering::Relaxed);
        }
        if calls == 3 {
            let revision = organizer.sessions(NOW).unwrap()[0].revision;
            let open = OrganizerDecision::OpenReview;
            organizer.decide(ID, revision, open, NOW).unwrap();
            reply = organizer.receive(ID, message, NOW).unwrap();
        }
        Some(reply)
    };
    let mut alerts = Vec::new();
    let link = Link {
        exchange: &mut exchange,
        tell: &mut |_| {},
        alert: &mut |line| alerts.push(line.to_owned()),
        every: Duration::from_secs(60),
    };
    let config = Config::for_event(true, 20).unwrap();
    run(
        &mut session,
        vec![found()],
        &mut source,
        config,
        link,
        &AtomicBool::new(false),
    );

    assert!(session.failed() && session.pending().is_empty());
    assert!(organizer.sessions(NOW).unwrap()[0].log_failed);
    let last = alerts.last().unwrap();
    assert!(last.starts_with("The session record cannot be saved."));
}

#[test]
fn nothing_is_sent_before_the_watch_has_scanned() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut source = Source {
        scan_takes: Duration::from_millis(300),
        ..Source::default()
    };
    let scanned = source.scanned.clone();
    let cancelled = AtomicBool::new(false);
    let mut early = false;
    let mut exchange = |_: &str| {
        early |= !scanned.load(Ordering::Relaxed);
        cancelled.store(true, Ordering::Relaxed);
        None
    };
    let mut tell = |_: &str| {};
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut |_| {},
        every: Duration::from_millis(20),
    };
    let config = Config::for_event(true, 20).unwrap();
    run(
        &mut session,
        passed(),
        &mut source,
        config,
        link,
        &cancelled,
    );
    assert!(!early, "a message went out before the watch had scanned");
}

#[test]
fn a_watch_that_cannot_start_is_reported() {
    let (_folder, path) = new_log();
    let mut session = AuditedSession::create(&path, ID).unwrap();
    let mut source = Source {
        denied: true,
        ..Source::default()
    };
    let mut exchange = |_: &str| None;
    let mut told = Vec::new();
    let mut tell = |line: &str| told.push(line.to_owned());
    let link = Link {
        exchange: &mut exchange,
        tell: &mut tell,
        alert: &mut |_| {},
        every: Duration::from_millis(20),
    };
    let config = Config::for_event(true, 20).unwrap();
    let summary = run(
        &mut session,
        passed(),
        &mut source,
        config,
        link,
        &AtomicBool::new(false),
    );

    assert_eq!(summary.last_error, Some(SourceError::AccessDenied));
    assert_eq!(session.session().status(), SessionStatus::ActionRequired);
    assert!(told
        .iter()
        .any(|line| line.starts_with("Monitoring is not working.")));
    assert!(
        told.last().unwrap().starts_with("Part of your record"),
        "{told:?}"
    );
    assert!(Config::for_event(false, 60).is_err());
    assert!(Config::for_event(true, 0).is_err() && Config::for_event(true, 86_401).is_err());
}
