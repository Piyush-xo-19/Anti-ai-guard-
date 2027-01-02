//! What the live sources of all systems share: the way of an event from the thread that reads
//! it to the monitor, and the scans in between.
use super::{Loss, ProcessEvent, ProcessEventKind, SourceError};
use crate::model::{GapReason, ObservationKind, ProcessInstance};
use crate::processes::NAME_RULE_ID;
use crate::scan::ScanResult;
use crate::session::Signal;
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

/// An event of a known program.
pub(super) struct Raw {
    pub kind: ProcessEventKind,
    /// Which tool started.
    pub tool: Option<&'static str>,
    pub pid: u32,
    /// Not known if the program ended before that was read.
    pub created: Option<u64>,
}

/// Known programs that are running, by PID and creation time.
pub(super) type Running = Arc<Mutex<HashSet<(u32, u64)>>>;

#[derive(Default)]
pub(super) struct Inbox {
    events: Option<Receiver<Raw>>,
    pub running: Running,
    /// The first one counts.
    pub loss: Arc<OnceLock<Loss>>,
    boot_id: Option<String>,
    signals: Vec<Signal>,
    latest_scan: Option<ScanResult>,
}

impl Inbox {
    /// Forgets everything for a new start, and returns where the events go in.
    pub fn open(&mut self) -> SyncSender<Raw> {
        let (send, events) = mpsc::sync_channel(1024);
        *self = Self {
            events: Some(events),
            boot_id: crate::boot::current().ok(),
            ..Self::default()
        };
        send
    }

    pub fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        match self.loss.get() {
            Some(Loss::QueueOverflow) => return Err(SourceError::QueueOverflow),
            Some(_) => return Err(SourceError::Failed),
            None => {}
        }
        let events = self.events.as_ref().ok_or(SourceError::Disconnected)?;
        match events.recv_timeout(wait) {
            Ok(raw) => Ok(Some(self.read(&raw))),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(SourceError::Disconnected),
        }
    }

    /// The process of an event. What a start shows waits for `take_signals`.
    fn read(&mut self, raw: &Raw) -> ProcessEvent {
        let instance = ProcessInstance {
            boot_id: self.boot_id.clone(),
            pid: raw.pid,
            start_time: raw.created,
        };
        if let Some(tool) = raw.tool {
            self.signals.push(Signal::AmbiguousExecution {
                tool_id: tool.into(),
                rule_id: NAME_RULE_ID.into(),
                instance: instance.clone(),
            });
        }
        ProcessEvent {
            kind: raw.kind,
            instance,
        }
    }

    /// Reads what is left after the thread has ended.
    pub fn close(&mut self) {
        for raw in self.events.take().iter().flat_map(Receiver::try_iter) {
            self.read(&raw);
        }
    }

    pub fn take_signals(&mut self) -> Vec<Signal> {
        std::mem::take(&mut self.signals)
    }

    pub fn snapshot(&mut self, cancelled: &AtomicBool) -> Result<(), SourceError> {
        let scan = scan(cancelled)?;
        if let Ok(mut running) = self.running.lock() {
            let seen = scan.diagnostic.snapshot.observations.iter();
            running.extend(seen.filter_map(|observation| match &observation.kind {
                ObservationKind::Process { instance, .. } => {
                    Some((instance.pid, instance.start_time?))
                }
                _ => None,
            }));
        }
        let finished = finished(&scan);
        self.latest_scan = Some(scan);
        finished
    }

    pub fn take_scan(&mut self) -> Option<ScanResult> {
        self.latest_scan.take()
    }
}

/// The process scan behind a baseline or a rescan.
fn scan(cancelled: &AtomicBool) -> Result<ScanResult, SourceError> {
    crate::scan::run(
        crate::ScanOptions {
            roots: Vec::new(),
            include_path: false,
            processes: true,
            format: crate::OutputFormat::Json,
            consent: true,
        },
        None,
        cancelled,
    )
    .map_err(|_| SourceError::Failed)
}

/// Why a scan may have missed a program, if it may have. A detail that is missing about a
/// program it found is no reason: the program is reported all the same.
fn finished(scan: &ScanResult) -> Result<(), SourceError> {
    let coverage = &scan.diagnostic.snapshot.coverage;
    if scan.processes_complete {
        Ok(())
    } else if (coverage.iter()).any(|entry| entry.gaps.contains(&GapReason::AccessDenied)) {
        Err(SourceError::AccessDenied)
    } else {
        Err(SourceError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_scan_that_may_have_missed_a_program_fails() {
        // Cancelled before it starts, so that it looks at nothing.
        let mut scan = scan(&AtomicBool::new(true)).unwrap();
        assert_eq!(finished(&scan), Err(SourceError::Failed));
        let gaps = &mut scan.diagnostic.snapshot.coverage[0].gaps;
        gaps.push(GapReason::AccessDenied);
        assert_eq!(finished(&scan), Err(SourceError::AccessDenied));
        scan.processes_complete = true;
        assert_eq!(finished(&scan), Ok(()));
    }
}
