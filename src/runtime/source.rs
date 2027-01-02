//! What the monitor needs from a source of process events.
use super::{Loss, ProcessEvent, SourceError};
use std::time::Duration;

pub trait EventSource {
    /// Ok means that the system accepted the request, not that events arrive.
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
    /// How many programs ended so soon after their start that their names could not be read.
    /// Nobody could have used them.
    fn too_short(&self) -> u64 {
        0
    }
}
