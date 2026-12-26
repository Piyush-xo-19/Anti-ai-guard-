//! What the monitor needs from a source of process events, and the scan behind it.
use super::{Loss, ProcessEvent, SourceError};
#[cfg(windows)]
use crate::model::ProcessInstance;
use std::time::Duration;

pub trait EventSource {
    /// Ok means that Windows accepted the request, not that events arrive.
    fn start(&mut self) -> Result<(), SourceError>;
    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError>;
    /// Findings that the events themselves carry, taken after each poll: a known
    /// program that started is reported even if it ends before the next scan.
    fn take_signals(&mut self) -> Vec<crate::session::Signal> {
        Vec::new()
    }
    /// Look at what runs now. What it found waits for `take_scan`.
    fn snapshot(&mut self, cancelled: &std::sync::atomic::AtomicBool) -> Result<(), SourceError>;
    /// The scan behind the last snapshot, also when that snapshot failed. A source that
    /// is used for a session must return one, or no tool is reported.
    fn take_scan(&mut self) -> Option<crate::scan::ScanResult> {
        None
    }
    fn stop(&mut self) -> Result<(), SourceError>;
    /// Sticky local loss, retained through stop until the next attachment.
    /// This reads status only; it must never drain process events.
    fn transport_loss(&self) -> Option<Loss> {
        None
    }
}

/// The process scan behind a baseline or a rescan.
#[cfg(windows)]
pub(super) fn scan(
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<crate::scan::ScanResult, SourceError> {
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

/// The processes of the known tools that a scan saw.
#[cfg(windows)]
pub(super) fn processes(scan: &crate::scan::ScanResult) -> Vec<ProcessInstance> {
    let observations = scan.diagnostic.snapshot.observations.iter();
    let processes = observations.filter_map(|observation| match &observation.kind {
        crate::model::ObservationKind::Process { instance, .. } => Some(instance.clone()),
        _ => None,
    });
    processes.collect()
}

/// Why a scan may have missed a program, if it may have. A detail that is missing about a
/// program it found is no reason: the program is reported all the same.
#[cfg(windows)]
pub(super) fn finished(scan: &crate::scan::ScanResult) -> Result<(), SourceError> {
    use crate::model::GapReason;
    let coverage = &scan.diagnostic.snapshot.coverage;
    if scan.processes_complete {
        Ok(())
    } else if (coverage.iter()).any(|entry| entry.gaps.contains(&GapReason::AccessDenied)) {
        Err(SourceError::AccessDenied)
    } else {
        Err(SourceError::Failed)
    }
}

#[cfg(all(windows, test))]
mod tests {
    use super::*;

    #[test]
    fn only_a_scan_that_may_have_missed_a_program_fails() {
        // Cancelled before it starts, so that it looks at nothing.
        let mut scan = scan(&std::sync::atomic::AtomicBool::new(true)).unwrap();
        assert_eq!(finished(&scan), Err(SourceError::Failed));
        let gaps = &mut scan.diagnostic.snapshot.coverage[0].gaps;
        gaps.push(crate::model::GapReason::AccessDenied);
        assert_eq!(finished(&scan), Err(SourceError::AccessDenied));
        scan.processes_complete = true;
        assert_eq!(finished(&scan), Ok(()));
    }
}
