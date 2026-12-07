use anti_ai_guard::model::ProcessInstance;
use anti_ai_guard::runtime::{
    report,
    session::{self, Clock, Config},
    source::EventSource,
    Health, Loss, LossReporting, ProcessEvent, SourceError,
};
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
    reporting: LossReporting,
    start_errors: VecDeque<SourceError>,
    poll_errors: VecDeque<SourceError>,
    starts: u32,
    stops: u32,
    scans: u32,
    cleanup_failed: bool,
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
        if let Some(error) = self.poll_errors.pop_front() {
            Err(error)
        } else {
            Ok(None)
        }
    }
    fn snapshot(&mut self, _: &AtomicBool) -> Result<Vec<ProcessInstance>, SourceError> {
        self.scans += 1;
        Ok(vec![ProcessInstance {
            boot_id: Some("synthetic-private-token".into()),
            pid: 987654,
            start_time: Some(123),
        }])
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        self.stops += 1;
        if self.cleanup_failed {
            Err(SourceError::Failed)
        } else {
            Ok(())
        }
    }
}
fn setup() -> (Source, FakeClock, Arc<AtomicBool>) {
    let time = Rc::new(Cell::new(Duration::ZERO));
    let cancel = Arc::new(AtomicBool::new(false));
    (
        Source {
            time: time.clone(),
            reporting: LossReporting::Observable,
            start_errors: VecDeque::new(),
            poll_errors: VecDeque::new(),
            starts: 0,
            stops: 0,
            scans: 0,
            cleanup_failed: false,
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
