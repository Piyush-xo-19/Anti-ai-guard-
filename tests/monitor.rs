use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::runtime::{
    report,
    session::{self, Clock, Config},
    source::EventSource,
    Health, Loss, ProcessEvent, ProcessEventKind, SourceError,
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
    cancel: Arc<AtomicBool>,
    cancel_at: Option<Duration>,
}
impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.time.get()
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
    snapshot_reports: VecDeque<ScanResult>,
    cancel_on_snapshot: Option<u32>,
    cancel_on_poll: Option<Arc<AtomicBool>>,
    events: VecDeque<ProcessEvent>,
    final_event_at: Option<Duration>,
    shutdown_loss: Option<Loss>,
    findings: Vec<Signal>,
    late_findings: Vec<Signal>,
}
impl EventSource for Source {
    fn start(&mut self) -> Result<(), SourceError> {
        self.starts += 1;
        self.start_errors.pop_front().map_or(Ok(()), Err)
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
            if let (Some(_), Some(at)) = (&event, self.final_event_at) {
                self.time.set(at);
            }
            Ok(event)
        }
    }
    fn snapshot(&mut self, cancelled: &AtomicBool) -> Result<(), SourceError> {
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
        Ok(())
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
    let cancel = Arc::new(AtomicBool::new(false));
    (
        Source {
            time: time.clone(),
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
            snapshot_reports: VecDeque::new(),
            cancel_on_snapshot: None,
            cancel_on_poll: None,
            events: VecDeque::new(),
            final_event_at: None,
            shutdown_loss: None,
            findings: Vec::new(),
            late_findings: Vec::new(),
        },
        FakeClock {
            time,
            cancel: cancel.clone(),
            cancel_at: None,
        },
        cancel,
    )
}
fn config(seconds: u64, retries: u8) -> Config {
    Config::new(true, seconds, 1, retries).unwrap()
}
fn started(pid: u32) -> ProcessEvent {
    ProcessEvent {
        kind: ProcessEventKind::Started,
        instance: ProcessInstance {
            boot_id: Some("synthetic-private-token".into()),
            pid,
            start_time: Some(123),
        },
    }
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
fn a_queue_overflow_is_a_loss_also_after_a_recovery() {
    let (mut source, mut clock, cancel) = setup();
    source.poll_errors.push_back(SourceError::QueueOverflow);
    let result = session::run_with(config(3, 2), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, Some(Loss::QueueOverflow));
    assert_eq!(result.health_at_stop, Health::Healthy);
    assert!(!report::project(&result).complete);
}

#[test]
fn runtime_projection_omits_raw_identity_and_preserves_its_own_schema() {
    let (mut source, mut clock, cancel) = setup();
    source.events.push_back(started(987654));
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    let public = report::project(&result);
    let json: serde_json::Value = serde_json::from_str(&public.json()).unwrap();
    assert_eq!(json["schema_version"], 3);
    assert_eq!(json["report_kind"], "runtime-diagnostic");
    assert_eq!(json["eligibility"], "NotIssued");
    assert_eq!(json["received_events"], "1");
    assert_eq!(json["too_short_to_read"], "0");
    for body in [public.json(), public.text()] {
        assert!(!body.contains("synthetic-private-token"));
        assert!(!body.contains("987654"));
    }
}

#[test]
fn monitor_arguments_require_consent_scope_and_bounded_duration() {
    assert!(anti_ai_guard::runtime::LiveSource::new(false).is_err());
    use anti_ai_guard::{parse_args, Command};
    let args = [
        "monitor",
        "--consent",
        "--processes",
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
        changed[4] = bad.into();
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
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_delays.push_back(Duration::from_secs(2));
    source.snapshot_reports.push_back(snapshot_report(1));
    let result = session::run_with(config(1, 0), &mut source, &mut clock, &cancel);
    assert_eq!(result.health_at_stop, Health::Starting);
    assert_eq!(result.received, 0);
    assert!(result.latest_snapshot.is_none());
    assert!(source.snapshot_reports.is_empty());
    assert_eq!(source.stops, 1);
    assert!(!report::project(&result).complete);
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
fn an_event_received_at_the_deadline_is_not_counted() {
    let (mut source, mut clock, cancel) = setup();
    source.final_event_at = Some(Duration::from_secs(1));
    source.events.push_back(started(42));
    let result = session::run_with(config(1, 0), &mut source, &mut clock, &cancel);
    assert_eq!(result.first_loss, None);
    assert_eq!(result.health_at_stop, Health::Healthy);
    assert_eq!(result.received, 0);
}

#[test]
fn any_number_of_programs_is_no_loss() {
    let (mut source, mut clock, cancel) = setup();
    // The monitor once kept 512 programs and the numbers of 4,096 events. One more of either
    // counted as lost monitoring until the end of the run.
    source.events = (1..=5000).map(started).collect();
    let mut lost = 0;
    let result = session::run_observed(
        config(600, 0),
        &mut source,
        &mut clock,
        &cancel,
        &mut |signal| lost += usize::from(signal == Signal::MonitoringUnavailable),
    );
    assert_eq!((result.received, lost), (5000, 0));
    assert!(report::project(&result).complete);
}

#[test]
fn cancelled_poll_discards_returned_event() {
    let (mut source, mut clock, cancel) = setup();
    source.cancel_on_poll = Some(cancel.clone());
    source.events.push_back(started(42));
    let result = session::run_with(config(2, 1), &mut source, &mut clock, &cancel);
    assert_eq!(result.received, 0);
    assert_eq!(report::project(&result).stop_reason, "Cancelled");
    assert_eq!(source.stops, 1);
}

#[test]
fn cancelled_baseline_discards_its_report() {
    let (mut source, mut clock, cancel) = setup();
    source.cancel_on_snapshot = Some(1);
    source.snapshot_reports.push_back(snapshot_report(1));
    let result = session::run_with(config(2, 1), &mut source, &mut clock, &cancel);
    assert_eq!(result.health_at_stop, Health::Starting);
    assert!(result.latest_snapshot.is_none());
    assert!(source.snapshot_reports.is_empty());
    assert_eq!(report::project(&result).stop_reason, "Cancelled");
    assert_eq!(source.stops, 1);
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
    // Whether the first scan fails, and how long it takes.
    for (fails, takes, looks) in [(false, 0, 1), (true, 0, 0), (false, 600, 0)] {
        let (mut source, mut clock, cancel) = setup();
        if fails {
            source.snapshot_errors.push_back(SourceError::Failed);
        }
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
        assert_eq!(said, looks, "fails: {fails}, {takes} seconds");
    }
}

#[test]
fn failed_baseline_ends_generation_without_polling_or_rescanning() {
    for retries in [0, 1] {
        let (mut source, mut clock, cancel) = setup();
        source.snapshot_errors = VecDeque::from([SourceError::Failed; 2]);
        source.poll_errors.push_back(SourceError::AccessDenied);
        let result = session::run_with(config(3, retries), &mut source, &mut clock, &cancel);
        let attempts = u32::from(retries) + 1;
        assert_eq!(source.poll_errors.len(), 1);
        assert_eq!((source.scans, source.stops), (attempts, attempts));
        assert_eq!(result.rescans, 0);
        assert_eq!(result.first_loss, Some(Loss::BaselineFailed));
        let public = report::project(&result);
        assert_eq!(public.failure_phase, Some("Baseline"));
        assert_eq!(public.source_error, Some("Failed"));
        assert_eq!(public.exit_code(), 3);
    }
}

#[test]
fn shutdown_collects_sticky_overflow_after_a_rescan_crosses_deadline() {
    let (mut source, mut clock, cancel) = setup();
    source.snapshot_delays = VecDeque::from([Duration::ZERO, Duration::from_secs(2)]);
    source.shutdown_loss = Some(Loss::QueueOverflow);
    let result = session::run_with(config(2, 0), &mut source, &mut clock, &cancel);
    assert_eq!((result.rescans, result.received), (1, 0));
    assert_eq!(source.stops, 1);
    assert!(result.cleanup_ok);
    assert_eq!(result.first_loss, Some(Loss::QueueOverflow));
    assert!(result.historical_gap);
    assert_eq!(result.health_at_stop, Health::Degraded(Loss::QueueOverflow));
    let public = report::project(&result);
    assert_eq!(public.loss, Some("QueueOverflow"));
    assert_eq!(public.stop_reason, "Deadline");
    assert_eq!(public.exit_code(), 3);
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
