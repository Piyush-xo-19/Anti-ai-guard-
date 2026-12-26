//! Live process events from Windows event tracing. Unlike the WMI source it learns when
//! events were lost, so a session can stay verified. It needs administrator rights.
//!
//! An administrator can still stop or change the trace. A stopped session is noticed;
//! not every kind of tampering is.

#[cfg(any(windows, test))]
use super::ProcessEventKind;
#[cfg(any(windows, test))]
use std::collections::HashSet;

/// Known programs of this Windows session that are running, by PID and creation time. A
/// stop names neither a program nor a session, so it counts only for one of these.
#[cfg(any(windows, test))]
struct Watched {
    session: u32,
    running: HashSet<(u32, u64)>,
}

#[cfg(any(windows, test))]
impl Watched {
    /// What an event says about a known program, with its tool ID for a start. None for
    /// everything else.
    fn read(
        &mut self,
        start: bool,
        pid: u32,
        created: u64,
        session: u32,
        image: &[u16],
    ) -> Option<(ProcessEventKind, Option<&'static str>)> {
        if !start {
            let known = self.running.remove(&(pid, created));
            return known.then_some((ProcessEventKind::Stopped, None));
        }
        let path = String::from_utf16_lossy(image);
        let name = path.rsplit('\\').next().unwrap_or_default();
        let (tool, _) = crate::processes::known_tool(name.as_ref())?;
        (session == self.session).then(|| {
            self.running.insert((pid, created));
            (ProcessEventKind::Started, Some(tool))
        })
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use crate::model::ProcessInstance;
    use crate::processes::NAME_RULE_ID;
    use crate::runtime::source::{self, EventSource};
    use crate::runtime::{Loss, LossReporting, ProcessEvent, ReceiptId, SourceError};
    use crate::scan::ScanResult;
    use crate::session::Signal;
    use std::ffi::c_void;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{self, Receiver, SyncSender};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};

    /// The session's name in Windows. A second monitor takes it over.
    const SESSION: &str = "Anti-AI Guard process events";

    type Callback = unsafe extern "C" fn(*mut c_void, i32, u32, u64, i64, u32, *const u16, u32);

    // etw.c, compiled by build.rs.
    unsafe extern "C" {
        fn guard_etw_open(
            name: *const u16,
            callback: Callback,
            context: *mut c_void,
            handle: *mut *mut c_void,
        ) -> u32;
        fn guard_etw_run(handle: *mut c_void) -> u32;
        fn guard_etw_lost(handle: *mut c_void, events: *mut u32, buffers: *mut u32) -> u32;
        fn guard_etw_stop(handle: *mut c_void, events: *mut u32, buffers: *mut u32) -> u32;
        fn guard_etw_close(handle: *mut c_void);
        fn guard_etw_free(handle: *mut c_void);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    }

    struct Raw {
        kind: ProcessEventKind,
        tool: Option<&'static str>,
        pid: u32,
        created: u64,
        stamp: i64,
    }

    /// What the callback works with, on the consumer thread.
    struct Context {
        send: SyncSender<Raw>,
        watched: Arc<Mutex<Watched>>,
        loss: Arc<OnceLock<Loss>>,
    }

    unsafe extern "C" fn receive(
        context: *mut c_void,
        kind: i32,
        pid: u32,
        created: u64,
        stamp: i64,
        session: u32,
        image: *const u16,
        units: u32,
    ) {
        // SAFETY: etw.c passes the context given to `guard_etw_open`, which lives as
        // long as the consumer thread, and `units` UTF-16 units that live for this call.
        let (context, image) = unsafe {
            (
                &*(context as *const Context),
                std::slice::from_raw_parts(image, units as usize),
            )
        };
        let Ok(mut watched) = context.watched.lock() else {
            let _ = context.loss.set(Loss::TransportFailed);
            return;
        };
        // A start of this Windows session without a program path could be anything.
        if kind == 0 || (kind == 1 && image.is_empty() && session == watched.session) {
            let _ = context.loss.set(Loss::InvalidMetadata);
            return;
        }
        let Some((kind, tool)) = watched.read(kind == 1, pid, created, session, image) else {
            return;
        };
        let raw = Raw {
            kind,
            tool,
            pid,
            created,
            stamp,
        };
        if context.send.try_send(raw).is_err() {
            let _ = context.loss.set(Loss::QueueOverflow);
        }
    }

    struct Trace {
        handle: *mut c_void,
        consumer: JoinHandle<()>,
    }

    struct Handle(*mut c_void);
    // SAFETY: Windows allows one thread to consume a trace while another controls it.
    unsafe impl Send for Handle {}

    pub struct EtwSource {
        trace: Option<Trace>,
        events: Option<Receiver<Raw>>,
        watched: Arc<Mutex<Watched>>,
        loss: Arc<OnceLock<Loss>>,
        boot_id: Option<String>,
        receipt: u64,
        signals: Vec<Signal>,
        latest_scan: Option<ScanResult>,
    }

    impl EtwSource {
        pub fn new(consent: bool) -> Result<Self, SourceError> {
            if !consent {
                return Err(SourceError::AccessDenied);
            }
            Ok(Self {
                trace: None,
                events: None,
                watched: Arc::new(Mutex::new(Watched {
                    session: 0,
                    running: HashSet::new(),
                })),
                loss: Arc::default(),
                boot_id: None,
                receipt: 0,
                signals: Vec::new(),
                latest_scan: None,
            })
        }

        /// The process of an event. What a start shows waits for `take_signals`.
        fn read(&mut self, raw: &Raw) -> ProcessInstance {
            let instance = ProcessInstance {
                boot_id: self.boot_id.clone(),
                pid: raw.pid,
                start_time: Some(raw.created),
            };
            if let Some(tool) = raw.tool {
                self.signals.push(Signal::AmbiguousExecution {
                    tool_id: tool.into(),
                    rule_id: NAME_RULE_ID.into(),
                    instance: instance.clone(),
                });
            }
            instance
        }
    }

    impl EventSource for EtwSource {
        fn start(&mut self, _: Duration) -> Result<LossReporting, SourceError> {
            self.stop()?;
            let mut session = 0;
            // SAFETY: a valid output pointer.
            if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) } == 0 {
                return Err(SourceError::Failed);
            }
            self.boot_id = crate::boot::current().ok();
            self.receipt = 0;
            self.signals.clear();
            self.loss = Arc::default();
            self.watched = Arc::new(Mutex::new(Watched {
                session,
                running: HashSet::new(),
            }));
            let (send, events) = mpsc::sync_channel(1024);
            let context = Arc::new(Context {
                send,
                watched: self.watched.clone(),
                loss: self.loss.clone(),
            });
            let name: Vec<u16> = SESSION.encode_utf16().chain([0]).collect();
            let mut handle = std::ptr::null_mut();
            // SAFETY: a NUL-terminated name, and a context that the consumer thread
            // keeps alive for as long as callbacks can run.
            let status = unsafe {
                guard_etw_open(
                    name.as_ptr(),
                    receive,
                    Arc::as_ptr(&context) as *mut c_void,
                    &mut handle,
                )
            };
            match status {
                0 => {}
                5 => return Err(SourceError::AccessDenied),
                _ => return Err(SourceError::Failed),
            }
            let consumed = Handle(handle);
            let consumer = std::thread::Builder::new().spawn(move || {
                let consumed = consumed;
                // SAFETY: the handle is freed only after this thread has ended.
                unsafe { guard_etw_run(consumed.0) };
                drop(context);
            });
            let Ok(consumer) = consumer else {
                let (mut events, mut buffers) = (0, 0);
                // SAFETY: an open handle that no thread uses. The trace would otherwise
                // stay in Windows after this program.
                unsafe {
                    guard_etw_stop(handle, &mut events, &mut buffers);
                    guard_etw_close(handle);
                    guard_etw_free(handle);
                }
                return Err(SourceError::Failed);
            };
            self.trace = Some(Trace { handle, consumer });
            self.events = Some(events);
            Ok(LossReporting::Observable)
        }

        fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
            let trace = self.trace.as_ref().ok_or(SourceError::Disconnected)?;
            // A consumer that ended by itself means someone else stopped the session.
            if trace.consumer.is_finished() {
                return Err(SourceError::Disconnected);
            }
            let (mut events, mut buffers) = (0, 0);
            // SAFETY: an open handle and two output counters.
            if unsafe { guard_etw_lost(trace.handle, &mut events, &mut buffers) } != 0 {
                return Err(SourceError::Disconnected);
            }
            if events > 0 || buffers > 0 {
                let _ = self.loss.set(Loss::SourceReported);
            }
            match self.loss.get() {
                Some(Loss::QueueOverflow) => return Err(SourceError::QueueOverflow),
                Some(_) => return Err(SourceError::Failed),
                None => {}
            }
            let receiver = self.events.as_ref().ok_or(SourceError::Disconnected)?;
            let raw = match receiver.recv_timeout(wait) {
                Ok(raw) => raw,
                Err(mpsc::RecvTimeoutError::Timeout) => return Ok(None),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(SourceError::Disconnected),
            };
            self.receipt += 1;
            let instance = self.read(&raw);
            Ok(Some(ProcessEvent {
                receipt: ReceiptId(self.receipt),
                kind: raw.kind,
                observed_at: u64::try_from(raw.stamp).ok().and_then(source::wall_time),
                instance,
            }))
        }

        fn take_signals(&mut self) -> Vec<Signal> {
            std::mem::take(&mut self.signals)
        }

        fn snapshot(
            &mut self,
            cancelled: &AtomicBool,
        ) -> Result<Vec<ProcessInstance>, SourceError> {
            let scan = source::scan(cancelled)?;
            let instances = source::processes(&scan);
            let finished = source::finished(&scan);
            self.latest_scan = Some(scan);
            if let Ok(mut watched) = self.watched.lock() {
                let running = instances.iter();
                watched.running.extend(
                    running.filter_map(|instance| Some((instance.pid, instance.start_time?))),
                );
            }
            finished.map(|()| instances)
        }

        fn take_scan(&mut self) -> Option<ScanResult> {
            self.latest_scan.take()
        }

        fn stop(&mut self) -> Result<(), SourceError> {
            let Some(trace) = self.trace.take() else {
                return Ok(());
            };
            // What Windows says when the session is already gone.
            const GONE: u32 = 4201;
            let (mut events, mut buffers, mut status) = (0, 0, GONE);
            // A session that ended by itself is not ours to stop any more: its handle
            // could belong to a newer one.
            if !trace.consumer.is_finished() {
                // SAFETY: an open handle and two output counters.
                status = unsafe { guard_etw_stop(trace.handle, &mut events, &mut buffers) };
            }
            if events > 0 || buffers > 0 {
                let _ = self.loss.set(Loss::SourceReported);
            }
            // Someone else ended it, perhaps after the last poll.
            if status == GONE {
                let _ = self.loss.set(Loss::TransportFailed);
            }
            // Windows reports a start with a delay. What it still had comes now, and then the
            // consumer ends by itself. Closing the trace before that would cut it off.
            let ended = matches!(status, 0 | GONE);
            let patience = Instant::now() + Duration::from_secs(2);
            while ended && !trace.consumer.is_finished() {
                if Instant::now() > patience {
                    let _ = self.loss.set(Loss::TransportFailed);
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            // SAFETY: closing ends the consumer also if the session could not be stopped.
            unsafe { guard_etw_close(trace.handle) };
            let joined = trace.consumer.join().is_ok();
            // SAFETY: the consumer thread has ended, so nothing uses the handle.
            unsafe { guard_etw_free(trace.handle) };
            for raw in self.events.take().iter().flat_map(Receiver::try_iter) {
                self.read(&raw);
            }
            if joined && ended {
                Ok(())
            } else {
                Err(SourceError::Failed)
            }
        }

        fn transport_loss(&self) -> Option<Loss> {
            self.loss.get().copied()
        }
    }

    impl Drop for EtwSource {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
}

#[cfg(windows)]
pub use windows::EtwSource;

#[cfg(not(windows))]
pub struct EtwSource {
    _private: (),
}

#[cfg(not(windows))]
impl EtwSource {
    pub fn new(consent: bool) -> Result<Self, super::SourceError> {
        if !consent {
            return Err(super::SourceError::AccessDenied);
        }
        Ok(Self { _private: () })
    }
}

#[cfg(not(windows))]
impl super::source::EventSource for EtwSource {
    fn start(
        &mut self,
        _: std::time::Duration,
    ) -> Result<super::LossReporting, super::SourceError> {
        Err(super::SourceError::Unsupported)
    }
    fn poll(
        &mut self,
        _: std::time::Duration,
    ) -> Result<Option<super::ProcessEvent>, super::SourceError> {
        Err(super::SourceError::Unsupported)
    }
    fn snapshot(
        &mut self,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<crate::model::ProcessInstance>, super::SourceError> {
        Err(super::SourceError::Unsupported)
    }
    fn stop(&mut self) -> Result<(), super::SourceError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_programs_of_this_windows_session_are_followed() {
        let mut watched = Watched {
            session: 1,
            running: HashSet::new(),
        };
        let mut read = |start, pid, created, session, path: &str| {
            let image: Vec<u16> = path.encode_utf16().collect();
            watched.read(start, pid, created, session, &image)
        };
        // Another user's session, and a program that is not an AI tool.
        assert_eq!(read(true, 10, 100, 2, r"\Device\Volume\ollama.exe"), None);
        assert_eq!(read(true, 11, 100, 1, r"\Device\Volume\notepad.exe"), None);
        assert_eq!(
            read(true, 12, 100, 1, r"\Device\Volume\Tools\OLLAMA App.exe"),
            Some((ProcessEventKind::Started, Some("ollama")))
        );
        // A stop counts once, and only with the same creation time.
        assert_eq!(read(false, 10, 100, 0, ""), None);
        assert_eq!(read(false, 12, 101, 0, ""), None);
        assert_eq!(
            read(false, 12, 100, 0, ""),
            Some((ProcessEventKind::Stopped, None))
        );
        assert_eq!(read(false, 12, 100, 0, ""), None);
    }
}
