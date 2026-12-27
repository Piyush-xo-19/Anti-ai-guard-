use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::runtime::{
    report,
    session::{self, Clock, Config},
    source::EventSource,
    Degradation, Health, Loss, LossReporting, ProcessEvent, ProcessEventKind, ReceiptId,
    SourceError,
};
use anti_ai_guard::scan::ScanResult;
use anti_ai_guard::session::Signal;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::Duration;

struct FakeClock {
    time: Rc<Cell<Duration>>,
    tick: Rc<Cell<Duration>>,
    cancel: Arc<AtomicBool>,
    cancel_at: Option<Duration>,
}
impl Clock for FakeClock {
    fn now(&self) -> Duration {
        let now = self.time.get();
        self.time.set(now + self.tick.get());
        now
    }
    fn sleep(&mut self, wait: Duration) {
        self.time.set(self.now() + wait);
        if self.cancel_at.is_some_and(|at| self.now() >= at) {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }
}
struct Source {
    time: Rc<Cell<Duration>>,
    tick: Rc<Cell<Duration>>,
    reporting: LossReporting,
    start_errors: VecDeque<SourceError>,
    poll_errors: VecDeque<SourceError>,
    starts: u32,
    stops: u32,
    scans: u32,
    cleanup_failed: bool,
    stop_takes: Duration,
    poll_delays: VecDeque<Duration>,
    snapshot_delays: VecDeque<Duration>,
    snapshot_errors: VecDeque<SourceError>,
    rescans_fail: bool,
    /// The start that had its delayed poll.
    delayed: u32,
    snapshot_instances: u32,
    rescan_instances: Option<u32>,
    snapshot_reports: VecDeque<ScanResult>,
    cancel_on_snapshot: Option<u32>,
    cancel_on_poll: Option<Arc<AtomicBool>>,
    events: VecDeque<ProcessEvent>,
    final_event_at: Option<Duration>,
    tick_after_event: Duration,
    shutdown_loss: Option<Loss>,
    findings: Vec<Signal>,
    late_findings: Vec<Signal>,
}
impl EventSource for Source {
    fn start(&mut self, _: Duration) -> Result<LossReporting, SourceError> {
        self.starts += 1;
        if let Some(error) = self.start_errors.pop_front() {
            Err(error)
        } else {
            Ok(self.reporting)
        }
    }
    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        self.time.set(self.time.get() + wait);
        // The first poll of a start can hang and then work.
        if self.delayed != self.starts && !self.poll_delays.is_empty() {
            self.delayed = self.starts;
            let delay = self.poll_delays.pop_front().unwrap_or_default();
            self.time.set(self.time.get() + delay);
            return Ok(None);
        }
        if let Some(cancel) = &self.cancel_on_poll {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(error) = self.poll_errors.pop_front() {
            Err(error)
        } else {
            let event = self.events.pop_front();
            if event.is_some() {
                if let Some(at) = self.final_event_at {
                    self.time.set(at);
                }
                self.tick.set(self.tick_after_event);
            }
            Ok(event)
        }
    }
    fn snapshot(&mut self, cancelled: &AtomicBool) -> Result<Vec<ProcessInstance>, SourceError> {
        self.scans += 1;
        if self.cancel_on_snapshot == Some(self.scans) {
            cancelled.store(true, Ordering::Relaxed);
        }
        if let Some(delay) = self.snapshot_delays.pop_front() {
            self.time.set(self.time.get() + delay);
        }
        if let Some(error) = self.snapshot_errors.pop_front() {
            return Err(error);
        }
        // Each start scans once, and then once more.
        if self.rescans_fail && self.scans.is_multiple_of(2) {
            return Err(SourceError::Failed);
        }
        let count = if self.scans > 1 {
            self.rescan_instances.unwrap_or(self.snapshot_instances)
        } else {
            self.snapshot_instances
        };
        Ok((0..count)
            .map(|index| ProcessInstance {
                boot_id: Some("synthetic-private-token".into()),
                pid: 987654 + index,
                start_time: Some(123),
            })
            .collect())
    }
    fn take_signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.findings)
    }
    fn take_scan(&mut self) -> Option<ScanResult> {
        self.snapshot_reports.pop_front()
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        self.stops += 1;
        self.findings.append(&mut self.late_findings);
        self.time.set(self.time.get() + self.stop_takes);
        if self.cleanup_failed {
            Err(SourceError::Failed)
        } else {
            Ok(())
        }
    }
    fn transport_loss(&self) -> Option<Loss> {
        if self.stops > 0 {
            self.shutdown_loss
        } else {
            None
        }
    }
}
fn setup() -> (Source, FakeClock, Arc<AtomicBool>) {
    let time = Rc::new(Cell::new(Duration::ZERO));
    let tick = Rc::new(Cell::new(Duration::ZERO));
    let cancel = Arc::new(AtomicBool::new(false));
    (
        Source {
            time: time.clone(),
            tick: tick.clone(),
            reporting: LossReporting::Observable,
            start_errors: VecDeque::new(),
            poll_errors: VecDeque::new(),
            starts: 0,
            stops: 0,
            scans: 0,
            cleanup_failed: false,
            stop_takes: Duration::ZERO,
            poll_delays: VecDeque::new(),
            snapshot_delays: VecDeque::new(),
            snapshot_errors: VecDeque::new(),
            rescans_fail: false,
            delayed: 0,
            snapshot_instances: 1,
            rescan_instances: None,
            snapshot_reports: VecDeque::new(),
            cancel_on_snapshot: None,
            cancel_on_poll: None,
            events: VecDeque::new(),
            final_event_at: None,
            tick_after_event: Duration::ZERO,
            shutdown_loss: None,
            findings: Vec::new(),
            late_findings: Vec::new(),
        },
        FakeClock {
            time,
            tick,
            cancel: cancel.clone(),
            cancel_at: None,
        },
        cancel,
    )
}
fn config(seconds: u64, retries: u8) -> Config {
    Config::new(true, seconds, 1, retries).unwrap()
}

fn snapshot_report(sequence: u64) -> ScanResult {
    use anti_ai_guard::{model::*, policy};
    ScanResult {
        diagnostic: policy::evaluate(Snapshot {
            scan_id: format!("scan-1234-{sequence}"),
            observed_at_ms: sequence,
            platform: Platform {
                os: OperatingSystem::Windows11,
                build: None,
                architecture: Architecture::X64,
                inspection_mode: InspectionMode::StandardUser,
            },
            scopes: vec![],
            requested: vec![],
            execution: ScanExecution::Finished,
            coverage: vec![],
            observations: vec![],
        }),
        metrics: Default::default(),
        location_links: vec![],
        processes_complete: true,
    }
}

#[test]
fn lifecycle_runs_baseline_rescans_and_cleanup_at_deadline() {
    let (mut source, mut clock, cancel) = setup();
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!(result.generations, 1);
    assert_eq!(result.records, 1);
    assert!(result.rescans >= 1);
    assert_eq!(source.starts, 1);
    assert_eq!(source.stops, 1);
    assert_eq!(result.health_at_stop, Health::Healthy);
    let public = report::project(&result);
    assert!(public.complete);
    assert_eq!(public.exit_code(), 0);
    assert_eq!(public.stop_reason, "Deadline");
}

#[test]
fn access_denied_does_not_retry_or_capture_baseline() {
    let (mut source, mut clock, cancel) = setup();
    source.start_errors.push_back(SourceError::AccessDenied);
    let result = session::run_with(config(3, 3), &mut source, &mut clock, &cancel);
    assert_eq!((source.starts, source.stops, source.scans), (1, 1, 0));
    assert_eq!(
        result.health_at_stop,
        Health::Unavailable(SourceError::AccessDenied)
    );
    let public = report::project(&result);
    assert_eq!(public.source_error, Some("AccessDenied"));
    assert_eq!(public.exit_code(), 3);
}

#[test]
fn disconnect_recovers_in_new_generation_without_clearing_history() {
    let (mut source, mut clock, cancel) = setup();
    source.poll_errors.push_back(SourceError::Disconnected);
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!(result.generations, 2);
    assert_eq!(source.stops, 2);
    assert!(result.historical_gap);
    assert_eq!(result.health_at_stop, Health::Healthy);
    let public = report::project(&result);
    assert!(!public.complete);
    assert_eq!(public.stop_reason, "Deadline");
}

#[test]
fn retry_exhaustion_and_cleanup_failure_remain_incomplete() {
    let (mut source, mut clock, cancel) = setup();
    source.start_errors = VecDeque::from(vec![SourceError::Failed; 4]);
    let result = session::run_with(config(4, 2), &mut source, &mut clock, &cancel);
    assert_eq!((source.starts, source.stops), (3, 3));
    assert_eq!(report::project(&result).exit_code(), 3);

    let (mut source, mut clock, cancel) = setup();
    source.start_errors.push_back(SourceError::Failed);
    source.cleanup_failed = true;
    let result = session::run_with(config(4, 3), &mut source, &mut clock, &cancel);
    assert_eq!(source.starts, 1);
    assert!(!result.cleanup_ok);
    assert_eq!(report::project(&result).exit_code(), 3);
}

#[test]
fn a_source_that_worked_for_a_minute_gets_its_restarts_back() {
    // The seconds that each start watches, after its first scan, before the source fails.
    let failures: [(&[u64], u8, usize); 4] = [
        (&[60; 6], 3, 7),
        (&[59; 6], 3, 4),
        (&[0, 0, 0, 60, 0, 0, 0, 0], 3, 7),
        (&[60], 0, 1),
    ];
    for (worked, retries, starts) in failures {
        let (mut source, mut clock, cancel) = setup();
        source.poll_delays = worked.iter().copied().map(Duration::from_secs).collect();
        source.poll_errors = vec![SourceError::Disconnected; worked.len()].into();
        let result = session::run_with(config(600, retries), &mut source, &mut clock, &cancel);
        assert_eq!(source.starts as usize, starts);
        assert_eq!(result.unavailable, starts <= worked.len());
        assert!(result.historical_gap);
    }

    // A first scan that takes a minute and then fails gives nothing back.
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_delays = vec![Duration::from_secs(60); 6].into();
    source.snapshot_errors = vec![SourceError::Failed; 6].into();
    session::run_with(config(600, 3), &mut source, &mut clock, &cancel);
    assert_eq!(source.starts, 4);

    // Neither does a later scan that hangs for a minute and then fails.
    let (mut source, mut clock, cancel) = setup();
    let hangs = [Duration::ZERO, Duration::from_secs(60)];
    source.snapshot_delays = hangs.repeat(6).into();
    source.rescans_fail = true;
    session::run_with(config(600, 3), &mut source, &mut clock, &cancel);
    assert_eq!(source.starts, 4);
}

#[test]
fn cancellation_before_start_and_during_backoff_stops_work() {
    let (mut source, mut clock, cancel) = setup();
    cancel.store(true, Ordering::Relaxed);
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!((source.starts, source.scans), (0, 0));
    assert_eq!(report::project(&result).stop_reason, "Cancelled");

    let (mut source, mut clock, cancel) = setup();
    clock.cancel_at = Some(Duration::from_millis(160));
    source.poll_errors.push_back(SourceError::Disconnected);
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!(source.starts, 1);
    assert!(result.cancelled);
}

#[test]
fn queue_overflow_and_unknown_loss_visibility_have_distinct_evidence() {
    let (mut source, mut clock, cancel) = setup();
    source.poll_errors.push_back(SourceError::QueueOverflow);
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, Some(Loss::QueueOverflow));

    let (mut source, mut clock, cancel) = setup();
    source.reporting = LossReporting::Unknown;
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    let public = report::project(&result);
    assert_eq!(public.health_at_stop, "ContinuityUnknown");
    assert!(!public.complete);
}

#[test]
fn runtime_projection_omits_raw_identity_and_preserves_its_own_schema() {
    let (mut source, mut clock, cancel) = setup();
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    let public = report::project(&result);
    let json: serde_json::Value = serde_json::from_str(&public.json()).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["report_kind"], "runtime-diagnostic");
    assert_eq!(json["eligibility"], "NotIssued");
    assert_eq!(json["evidence_records"], 1);
    for body in [public.json(), public.text()] {
        assert!(!body.contains("synthetic-private-token"));
        assert!(!body.contains("987654"));
    }
}

#[test]
fn monitor_arguments_require_consent_explicit_source_scope_and_bounded_duration() {
    assert!(anti_ai_guard::runtime::source::WmiSource::new(false).is_err());
    assert!(anti_ai_guard::runtime::etw::EtwSource::new(false).is_err());
    use anti_ai_guard::{parse_args, Command};
    let args = [
        "monitor",
        "--consent",
        "--processes",
        "--source",
        "wmi-experimental",
        "--duration-secs",
        "2",
    ];
    assert!(matches!(
        parse_args(args.map(Into::into)),
        Ok(Command::Monitor(_))
    ));
    for omit in [1, 2] {
        let changed = args
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != omit)
            .map(|(_, arg)| (*arg).into());
        assert!(parse_args(changed).is_err());
    }
    for bad in ["0", "3601", "private-secret"] {
        let mut changed = args.map(str::to_owned).to_vec();
        changed[6] = bad.into();
        let error = parse_args(changed.into_iter().map(Into::into)).unwrap_err();
        assert!(!error.to_string().contains("private-secret"));
    }
    assert!(matches!(
        parse_args(["monitor", "--help"].map(Into::into)),
        Ok(Command::Help)
    ));
}

#[test]
fn baseline_crossing_deadline_preserves_readiness_health_without_publishing_it() {
    for (reporting, expected) in [
        (
            LossReporting::Unknown,
            Health::Degraded(Degradation::ContinuityUnknown),
        ),
        (LossReporting::Observable, Health::Starting),
    ] {
        let (mut source, mut clock, cancel) = setup();
        source.reporting = reporting;
        source.snapshot_delays.push_back(Duration::from_secs(2));
        source.snapshot_reports.push_back(snapshot_report(1));
        let result = session::run_with(config(1, 0), &mut source, &mut clock, &cancel);
        assert_eq!(result.health_at_stop, expected);
        assert_eq!((result.records, result.received), (0, 0));
        assert!(result.latest_snapshot.is_none());
        assert!(source.snapshot_reports.is_empty());
        assert_eq!(source.stops, 1);
        assert!(!report::project(&result).complete);
    }
}

#[test]
fn what_an_event_shows_is_handed_on_without_a_scan() {
    let (mut source, mut clock, cancel) = setup();
    let finding = |pid| Signal::AmbiguousExecution {
        tool_id: "fixture.tool".into(),
        rule_id: "fixture.rule".into(),
        instance: ProcessInstance {
            boot_id: None,
            pid,
            start_time: None,
        },
    };
    source.findings = vec![finding(42)];
    // The event of a tool that starts just before the end comes as the source stops.
    source.late_findings = vec![finding(43)];
    let mut seen = Vec::new();
    session::run_observed(
        config(1, 0),
        &mut source,
        &mut clock,
        &cancel,
        &mut |signal| seen.push(signal),
    );
    assert_eq!(seen, [finding(42), finding(43), Signal::MonitoringEnded]);
}

#[test]
fn final_reconciliation_loss_survives_the_following_deadline_advance() {
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_instances = 512;
    source.final_event_at = Some(Duration::from_millis(900));
    source.tick_after_event = Duration::from_millis(100);
    source.events.push_back(ProcessEvent {
        receipt: ReceiptId(1),
        kind: ProcessEventKind::Started,
        observed_at: None,
        instance: ProcessInstance {
            boot_id: None,
            pid: 42,
            start_time: None,
        },
    });
    let result = session::run_with(config(1, 0), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, Some(Loss::ReconciliationLimit));
    assert_eq!(
        result.health_at_stop,
        Health::Degraded(Degradation::Interrupted(Loss::ReconciliationLimit))
    );
    assert_eq!((result.received, result.records), (1, 512));
    assert!(result.historical_gap);
    assert_eq!(report::project(&result).health_at_stop, "Degraded");
}

#[test]
fn event_received_at_deadline_cannot_create_reconciliation_evidence() {
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_instances = 512;
    source.final_event_at = Some(Duration::from_secs(1));
    source.events.push_back(ProcessEvent {
        receipt: ReceiptId(1),
        kind: ProcessEventKind::Started,
        observed_at: None,
        instance: ProcessInstance {
            boot_id: None,
            pid: 42,
            start_time: None,
        },
    });
    let result = session::run_with(config(1, 0), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, None);
    assert_eq!(result.health_at_stop, Health::Healthy);
    assert_eq!(result.records, 512);
    assert_eq!(result.received, 0);
}

#[test]
fn cancelled_poll_discards_returned_event() {
    let (mut source, mut clock, cancel) = setup();
    source.cancel_on_poll = Some(cancel.clone());
    source.events.push_back(ProcessEvent {
        receipt: ReceiptId(1),
        kind: ProcessEventKind::Started,
        observed_at: None,
        instance: ProcessInstance {
            boot_id: None,
            pid: 42,
            start_time: None,
        },
    });
    let result = session::run_with(config(2, 1), &mut source, &mut clock, &cancel);
    assert_eq!((result.received, result.records), (0, 1));
    assert_eq!(report::project(&result).stop_reason, "Cancelled");
    assert_eq!(source.stops, 1);
}

#[test]
fn cancelled_baseline_discards_records_and_report() {
    let (mut source, mut clock, cancel) = setup();
    source.cancel_on_snapshot = Some(1);
    source.snapshot_reports.push_back(snapshot_report(1));
    let result = session::run_with(config(2, 1), &mut source, &mut clock, &cancel);
    assert_eq!(
        (result.records, result.health_at_stop),
        (0, Health::Starting)
    );
    assert!(result.latest_snapshot.is_none());
    assert!(source.snapshot_reports.is_empty());
    assert_eq!(report::project(&result).stop_reason, "Cancelled");
    assert_eq!(source.stops, 1);
}

#[test]
fn rejected_rescan_cannot_replace_previous_snapshot() {
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_reports = VecDeque::from([snapshot_report(1), snapshot_report(2)]);
    source.rescan_instances = Some(513);
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, Some(Loss::ReconciliationLimit));
    assert_eq!(result.rescans, 1);
    assert_eq!(result.records, 1);
    let json: serde_json::Value = serde_json::from_str(&report::project(&result).json()).unwrap();
    assert_eq!(json["latest_snapshot"]["observed_at_ms"], 1);
}

#[test]
fn late_or_cancelled_rescan_preserves_last_accepted_report() {
    for cancel_during_rescan in [false, true] {
        let (mut source, mut clock, cancel) = setup();
        source.snapshot_reports = VecDeque::from([snapshot_report(1), snapshot_report(2)]);
        if cancel_during_rescan {
            source.cancel_on_snapshot = Some(2);
        } else {
            source.snapshot_delays = VecDeque::from([Duration::ZERO, Duration::from_secs(2)]);
        }
        let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
        assert_eq!(source.scans, 2);
        assert!(source.snapshot_reports.is_empty());
        assert_eq!(result.cancelled, cancel_during_rescan);
        let json: serde_json::Value =
            serde_json::from_str(&report::project(&result).json()).unwrap();
        assert_eq!(json["latest_snapshot"]["observed_at_ms"], 1);
        assert_eq!(result.health_at_stop, Health::Healthy);
    }
}

#[test]
fn only_an_accepted_first_scan_says_that_the_watch_looks() {
    // Instances found, and how long the first scan takes.
    for (instances, takes, looks) in [(1, 0, 1), (513, 0, 0), (1, 600, 0)] {
        let (mut source, mut clock, cancel) = setup();
        source.snapshot_instances = instances;
        source.snapshot_delays = VecDeque::from([Duration::from_secs(takes)]);
        let mut said = 0;
        session::run_watched(
            config(3, 0),
            &mut source,
            &mut clock,
            &cancel,
            &mut |_| {},
            &mut || said += 1,
        );
        assert_eq!(said, looks, "{instances} instances, {takes} seconds");
    }
}

#[test]
fn rejected_baseline_ends_generation_without_polling_or_rescanning() {
    for retries in [0, 1] {
        let (mut source, mut clock, cancel) = setup();
        source.snapshot_instances = 513;
        source.poll_errors.push_back(SourceError::AccessDenied);
        let result = session::run_with(config(3, retries), &mut source, &mut clock, &cancel);
        let attempts = u32::from(retries) + 1;
        assert_eq!(source.poll_errors.len(), 1);
        assert_eq!((source.scans, source.stops), (attempts, attempts));
        assert_eq!((result.records, result.rescans), (0, 0));
        assert_eq!(result.first_loss, Some(Loss::ReconciliationLimit));
        let public = report::project(&result);
        assert_eq!(public.failure_phase, Some("Baseline"));
        assert_eq!(public.source_error, Some("Failed"));
        assert_eq!(public.exit_code(), 3);
    }
}

#[test]
fn shutdown_collects_sticky_overflow_after_a_rescan_crosses_deadline() {
    for reporting in [LossReporting::Observable, LossReporting::Unknown] {
        let (mut source, mut clock, cancel) = setup();
        source.reporting = reporting;
        source.snapshot_delays = VecDeque::from([Duration::ZERO, Duration::from_secs(2)]);
        source.shutdown_loss = Some(Loss::QueueOverflow);
        let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
        assert_eq!((result.rescans, result.received, result.records), (1, 0, 1));
        assert_eq!(source.stops, 1);
        assert!(result.cleanup_ok);
        assert_eq!(result.first_loss, Some(Loss::QueueOverflow));
        assert!(result.historical_gap);
        assert_eq!(
            result.health_at_stop,
            Health::Degraded(Degradation::Interrupted(Loss::QueueOverflow))
        );
        let public = report::project(&result);
        assert_eq!(public.loss, Some("QueueOverflow"));
        assert_eq!(public.stop_reason, "Deadline");
        assert_eq!(public.exit_code(), 3);
    }
}

#[test]
fn observation_failure_remains_failed_in_the_public_report() {
    let (mut source, mut clock, cancel) = setup();
    source.poll_errors.push_back(SourceError::Failed);
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    let public = report::project(&result);
    assert_eq!(public.source_error, Some("Failed"));
    assert_eq!(public.failure_phase, Some("Observation"));
    assert_eq!(public.exit_code(), 3);
}

#[test]
fn a_recorded_loss_reaches_the_session_before_the_next_rescan() {
    let (mut source, mut clock, cancel) = setup();
    // A boot token that is too long: the reconciler records the event as a loss.
    source.events.push_back(ProcessEvent {
        receipt: ReceiptId(1),
        kind: ProcessEventKind::Started,
        observed_at: None,
        instance: ProcessInstance {
            boot_id: Some("x".repeat(129)),
            pid: 42,
            start_time: Some(1),
        },
    });
    let time = source.time.clone();
    let mut lost_at = None;
    session::run_observed(
        config(3, 0),
        &mut source,
        &mut clock,
        &cancel,
        &mut |signal| {
            if signal == Signal::MonitoringUnavailable {
                lost_at.get_or_insert(time.get());
            }
        },
    );
    // The first rescan is due after one second.
    assert!(lost_at.unwrap() < Duration::from_secs(1), "{lost_at:?}");
}

#[test]
fn a_failure_as_the_run_ends_is_still_a_loss() {
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_delays.push_back(Duration::from_millis(950));
    source.poll_errors.push_back(SourceError::Failed);
    source.stop_takes = Duration::from_secs(2);
    let time = source.time.clone();
    let mut lost_at = None;
    let result = session::run_observed(
        config(1, 0),
        &mut source,
        &mut clock,
        &cancel,
        &mut |signal| {
            if signal == Signal::MonitoringUnavailable {
                lost_at.get_or_insert(time.get());
            }
        },
    );
    assert!(result.unavailable);
    // The session does not wait for the source to stop.
    assert!(lost_at.unwrap() < Duration::from_secs(2), "{lost_at:?}");
}
