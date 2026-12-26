//! Where process events come from, and the experimental current-session WMI source.
//! The WMI source cannot tell what it missed; `etw` can.
use super::{Loss, LossReporting, ProcessEvent, SourceError};
#[cfg(any(windows, test))]
use super::{ProcessEventKind, ReceiptId};
use crate::model::ProcessInstance;
use std::time::Duration;

pub trait EventSource {
    /// Confirm subscription acceptance. Successful delivery still needs lab evidence.
    fn start(&mut self, remaining: Duration) -> Result<LossReporting, SourceError>;
    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError>;
    /// Findings that the events themselves carry, taken after each poll: a known
    /// program that started is reported even if it ends before the next scan.
    fn take_signals(&mut self) -> Vec<crate::session::Signal> {
        Vec::new()
    }
    fn snapshot(
        &mut self,
        cancelled: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<ProcessInstance>, SourceError>;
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

/// Windows time, in 100 ns steps since 1601, as wall time.
#[cfg(any(windows, test))]
pub(super) fn wall_time(filetime: u64) -> Option<std::time::SystemTime> {
    let since = filetime.checked_sub(116444736000000000)?;
    std::time::UNIX_EPOCH.checked_add(Duration::from_nanos(since.checked_mul(100)?))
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

/// Why a scan did not finish, if it did not. A program that ended while it was looked at is
/// no reason: it does not run any more, and the scan went on with the next one.
#[cfg(windows)]
pub(super) fn finished(scan: &crate::scan::ScanResult) -> Result<(), SourceError> {
    use crate::model::{GapReason, ScanExecution};
    let snapshot = &scan.diagnostic.snapshot;
    let gaps = snapshot.coverage.iter();
    let gaps: Vec<_> = gaps.flat_map(|coverage| coverage.gaps.clone()).collect();
    match snapshot.execution {
        ScanExecution::Finished => Ok(()),
        ScanExecution::Partial if gaps == [GapReason::ProcessExited] => Ok(()),
        _ if gaps.contains(&GapReason::AccessDenied) => Err(SourceError::AccessDenied),
        _ => Err(SourceError::Failed),
    }
}

#[cfg(any(windows, test))]
fn parse_line(line: &str, receipt: &mut u64) -> Result<ProcessEvent, SourceError> {
    let mut parts = line.split_whitespace();
    let kind = match parts.next() {
        Some("START") => ProcessEventKind::Started,
        Some("STOP") => ProcessEventKind::Stopped,
        Some("ERROR") => {
            return Err(match parts.next() {
                Some("AccessDenied") => SourceError::AccessDenied,
                Some("Failed") => SourceError::Failed,
                _ => SourceError::Disconnected,
            })
        }
        _ => return Err(SourceError::Disconnected),
    };
    let pid = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|v| *v > 0)
        .ok_or(SourceError::Failed)?;
    let stamp = parts
        .next()
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or(SourceError::Failed)?;
    if parts.next().is_some() {
        return Err(SourceError::Failed);
    }
    *receipt = receipt.checked_add(1).ok_or(SourceError::Failed)?;
    Ok(ProcessEvent {
        receipt: ReceiptId(*receipt),
        kind,
        observed_at: wall_time(stamp),
        // WMI event time is not a process creation identity.
        instance: ProcessInstance {
            boot_id: None,
            pid,
            start_time: None,
        },
    })
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::collections::{HashMap, VecDeque};
    use std::io::{BufRead, BufReader, Read};
    use std::os::windows::ffi::OsStringExt;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc::{self, Receiver};
    use std::sync::{atomic::AtomicBool, Arc, OnceLock};
    use std::thread::JoinHandle;
    use std::time::{Instant, SystemTime};

    /// Stops of other sessions never find a start, so only the newest few wait.
    const MAX_EARLY_STOPS: usize = 64;

    pub struct WmiSource {
        child: Option<Child>,
        reader: Option<JoinHandle<()>>,
        input: Option<Receiver<String>>,
        loss: Arc<OnceLock<Loss>>,
        receipt: u64,
        /// Known programs of this session by PID, with the time each was first seen to
        /// run. A stop does not say which session it is from.
        running: HashMap<u32, Option<SystemTime>>,
        /// Stops without such a program. Starts and stops wait in separate queues, so a
        /// stop can be read before its own start.
        early: VecDeque<ProcessEvent>,
        /// A stop to hand over next, after the start that it waited for.
        ready: Option<ProcessEvent>,
        /// A waiting stop was pushed out of `early`. It may have been one of ours.
        evicted: bool,
        latest_scan: Option<crate::scan::ScanResult>,
    }

    impl WmiSource {
        pub fn new(consent: bool) -> Result<Self, SourceError> {
            if !consent {
                return Err(SourceError::AccessDenied);
            }
            Ok(Self {
                child: None,
                reader: None,
                input: None,
                loss: Arc::default(),
                receipt: 0,
                running: HashMap::new(),
                early: VecDeque::new(),
                ready: None,
                evicted: false,
                latest_scan: None,
            })
        }
    }

    impl WmiSource {
        /// Passes on what belongs to this session.
        fn admit(&mut self, event: ProcessEvent) -> Option<ProcessEvent> {
            let (pid, at) = (event.instance.pid, event.observed_at);
            match event.kind {
                ProcessEventKind::Started => {
                    // A stop that was read first is this program's only if it is not older.
                    self.early
                        .retain(|stop| stop.instance.pid != pid || stop.observed_at >= at);
                    let own = self.early.iter().position(|stop| stop.instance.pid == pid);
                    self.ready = own.and_then(|index| self.early.remove(index));
                    if self.ready.is_none() {
                        self.running.insert(pid, at);
                    } else {
                        self.running.remove(&pid);
                    }
                    Some(event)
                }
                ProcessEventKind::Stopped => match self.running.get(&pid) {
                    // shortcut: if this program's own start is still queued, reading it
                    // adds the PID again, so a later holder's stop can be counted. Only
                    // the diagnostic record is affected; keep stop times if it matters.
                    Some(since) if at >= *since => {
                        self.running.remove(&pid);
                        Some(event)
                    }
                    // An earlier holder of the PID, for example in another session.
                    Some(_) => None,
                    None => {
                        if self.early.len() == MAX_EARLY_STOPS {
                            self.early.pop_front();
                            self.evicted = true;
                        }
                        self.early.push_back(event);
                        None
                    }
                },
            }
        }

        fn line(&self, wait: Duration) -> Result<Option<String>, SourceError> {
            // Only the reader's loss ends the stream, not a stop pushed out of `early`.
            if let Some(loss) = self.loss.get() {
                return Err(match loss {
                    Loss::QueueOverflow => SourceError::QueueOverflow,
                    _ => SourceError::Failed,
                });
            }
            match self
                .input
                .as_ref()
                .ok_or(SourceError::Disconnected)?
                .recv_timeout(wait)
            {
                Ok(line) => Ok(Some(line)),
                Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
                // The reader can fail while recv_timeout is waiting.
                Err(_) => Err(match self.loss.get() {
                    Some(Loss::QueueOverflow) => SourceError::QueueOverflow,
                    Some(_) => SourceError::Failed,
                    None => SourceError::Disconnected,
                }),
            }
        }
    }

    fn read_helper(
        mut reader: impl BufRead,
        send: mpsc::SyncSender<String>,
        loss: &OnceLock<Loss>,
    ) {
        loop {
            let mut line = Vec::new();
            // Allow one extra byte to detect overlong frames without unbounded reads.
            let result = std::io::Read::by_ref(&mut reader)
                .take(129)
                .read_until(b'\n', &mut line);
            match result {
                Ok(0) => break,
                Ok(_) if line.len() <= 128 && line.last() == Some(&b'\n') => {}
                Ok(_) => {
                    let _ = loss.set(Loss::InvalidMetadata);
                    break;
                }
                Err(_) => {
                    let _ = loss.set(Loss::TransportFailed);
                    break;
                }
            }
            let Ok(text) = String::from_utf8(line) else {
                let _ = loss.set(Loss::InvalidMetadata);
                break;
            };
            if let Err(error) = send.try_send(text.trim().to_owned()) {
                let _ = loss.set(match error {
                    mpsc::TrySendError::Full(_) => Loss::QueueOverflow,
                    mpsc::TrySendError::Disconnected(_) => Loss::TransportFailed,
                });
                break;
            }
        }
    }

    impl EventSource for WmiSource {
        fn start(&mut self, remaining: Duration) -> Result<LossReporting, SourceError> {
            self.stop()?;
            self.loss = Arc::default();
            self.receipt = 0;
            self.running.clear();
            self.early.clear();
            self.ready = None;
            self.evicted = false;
            let script = include_str!("wmi-source.ps1");
            let names = crate::processes::KNOWN_TOOLS.iter();
            let names: Vec<_> = names.flat_map(|(.., names)| *names).copied().collect();
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
            }
            let mut directory = [0u16; 32768];
            // SAFETY: valid writable UTF-16 buffer and its actual capacity.
            let length =
                unsafe { GetSystemDirectoryW(directory.as_mut_ptr(), directory.len() as u32) }
                    as usize;
            if length == 0 || length >= directory.len() {
                return Err(SourceError::Unsupported);
            }
            let exe = std::path::PathBuf::from(std::ffi::OsString::from_wide(&directory[..length]))
                .join("WindowsPowerShell/v1.0/powershell.exe");
            let mut child = Command::new(exe)
                .args([
                    "-NoLogo",
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    script,
                ])
                .env("GUARD_WMI_NAMES", names.join("|"))
                .env(
                    "GUARD_WMI_SECONDS",
                    remaining
                        .as_secs()
                        .saturating_add(u64::from(remaining.subsec_nanos() > 0))
                        .clamp(1, 3600)
                        .to_string(),
                )
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
                .map_err(|_| SourceError::Unsupported)?;
            let stdout = child.stdout.take().ok_or(SourceError::Failed)?;
            self.child = Some(child);
            let (send, receive) = mpsc::sync_channel(256);
            let loss = self.loss.clone();
            self.reader = Some(std::thread::spawn(move || {
                read_helper(BufReader::new(stdout), send, &loss)
            }));
            self.input = Some(receive);
            // On a busy computer, starting PowerShell alone can take seconds.
            let until = Instant::now() + remaining.min(Duration::from_secs(30));
            while Instant::now() < until {
                if let Some(line) = self.line(Duration::from_millis(50))? {
                    return match line.as_str() {
                        "READY" => Ok(LossReporting::Unknown),
                        "ERROR AccessDenied" => Err(SourceError::AccessDenied),
                        _ => Err(SourceError::Failed),
                    };
                }
            }
            Err(SourceError::Failed)
        }

        fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
            if let Some(stop) = self.ready.take() {
                return Ok(Some(stop));
            }
            let Some(line) = self.line(wait)? else {
                return Ok(None);
            };
            let event = parse_line(&line, &mut self.receipt)?;
            Ok(self.admit(event))
        }

        fn snapshot(
            &mut self,
            cancelled: &AtomicBool,
        ) -> Result<Vec<ProcessInstance>, SourceError> {
            let result = scan(cancelled)?;
            let instances = processes(&result);
            let finished = finished(&result);
            self.latest_scan = Some(result);
            self.running.extend(
                instances
                    .iter()
                    .map(|instance| (instance.pid, instance.start_time.and_then(wall_time))),
            );
            finished.map(|()| instances)
        }

        fn take_scan(&mut self) -> Option<crate::scan::ScanResult> {
            self.latest_scan.take()
        }

        fn stop(&mut self) -> Result<(), SourceError> {
            let mut clean = true;
            if let Some(mut child) = self.child.take() {
                drop(child.stdin.take());
                let until = Instant::now() + Duration::from_secs(2);
                loop {
                    match child.try_wait() {
                        Ok(Some(status)) => {
                            clean &= status.success();
                            break;
                        }
                        Ok(None) if Instant::now() < until => {
                            std::thread::sleep(Duration::from_millis(10))
                        }
                        _ => {
                            clean = false;
                            let _ = child.kill();
                            let _ = child.wait();
                            break;
                        }
                    }
                }
            }
            if let Some(reader) = self.reader.take() {
                clean &= reader.join().is_ok();
            }
            // Keep the bounded receiver alive until the reader finishes so a
            // normal shutdown does not create a false disconnected-send loss.
            self.input.take();
            if clean {
                Ok(())
            } else {
                Err(SourceError::Failed)
            }
        }

        fn transport_loss(&self) -> Option<Loss> {
            let evicted = self.evicted.then_some(Loss::QueueOverflow);
            self.loss.get().copied().or(evicted)
        }
    }

    impl Drop for WmiSource {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn malformed_frames_are_not_queue_overflow() {
            for bytes in [b"truncated".to_vec(), vec![255, b'\n'], vec![b'x'; 129]] {
                let source = WmiSource::new(true).unwrap();
                let (send, _rx) = mpsc::sync_channel(2);
                read_helper(bytes.as_slice(), send, &source.loss);
                assert_eq!(source.transport_loss(), Some(Loss::InvalidMetadata));
            }
        }

        #[test]
        fn helper_transport_distinguishes_full_disconnected_failed_and_clean() {
            let loss = OnceLock::new();
            let (send, rx) = mpsc::sync_channel(1);
            read_helper(&b"READY\r\nEND\n"[..], send, &loss);
            assert_eq!(rx.try_recv().unwrap(), "READY");
            assert_eq!(loss.get(), Some(&Loss::QueueOverflow));

            let loss = OnceLock::new();
            let (send, rx) = mpsc::sync_channel(1);
            drop(rx);
            read_helper(&b"READY\n"[..], send, &loss);
            assert_eq!(loss.get(), Some(&Loss::TransportFailed));

            let loss = OnceLock::new();
            let (send, _rx) = mpsc::sync_channel(1);
            read_helper(&b"END\n"[..], send, &loss);
            assert_eq!(loss.get(), None);

            struct Broken;
            impl Read for Broken {
                fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                    Err(std::io::Error::other("synthetic failure"))
                }
            }
            let (send, _rx) = mpsc::sync_channel(1);
            read_helper(BufReader::new(Broken), send, &loss);
            assert_eq!(loss.get(), Some(&Loss::TransportFailed));
        }

        #[test]
        fn a_stop_pushed_out_of_the_waiting_list_is_a_loss_and_the_stream_goes_on() {
            let mut source = WmiSource::new(true).unwrap();
            let (send, input) = mpsc::sync_channel(MAX_EARLY_STOPS + 1);
            source.input = Some(input);
            for pid in 1..=MAX_EARLY_STOPS + 1 {
                send.send(format!("STOP {pid} 116444736000000001")).unwrap();
            }
            for _ in 0..MAX_EARLY_STOPS {
                assert!(source.poll(Duration::ZERO).unwrap().is_none());
            }
            assert_eq!(source.transport_loss(), None);
            assert!(source.poll(Duration::ZERO).unwrap().is_none());
            assert_eq!(source.transport_loss(), Some(Loss::QueueOverflow));
            assert!(source.poll(Duration::ZERO).unwrap().is_none());
        }

        #[test]
        fn a_stop_counts_only_for_a_program_seen_in_this_session() {
            use ProcessEventKind::{Started, Stopped};
            let mut source = WmiSource::new(true).unwrap();
            let (send, input) = mpsc::sync_channel(1);
            source.input = Some(input);
            let mut read = |kind: &str, at: u64| {
                let stamp = 116444736000000000 + at;
                send.send(format!("{kind} 42 {stamp}")).unwrap();
                source.poll(Duration::ZERO).unwrap().map(|event| event.kind)
            };
            // A stop of another session, then an older one that is read late.
            assert_eq!(read("STOP", 1), None);
            assert_eq!(read("START", 2), Some(Started));
            assert_eq!(read("STOP", 1), None);
            assert_eq!(read("STOP", 3), Some(Stopped));
            assert_eq!(read("STOP", 4), None);
            // A stop that is read before its own start follows it.
            assert_eq!(read("STOP", 6), None);
            assert_eq!(read("START", 5), Some(Started));
            let next = source.poll(Duration::ZERO).unwrap();
            assert_eq!(next.map(|event| event.kind), Some(Stopped));
        }

        #[test]
        fn unsuccessful_helper_exit_fails_cleanup() {
            let mut source = WmiSource::new(true).unwrap();
            // A test harness argument error produces a nonzero exit without
            // running any tests, starting a collector or invoking a shell.
            source.child = Some(
                Command::new(std::env::current_exe().unwrap())
                    .arg("--invalid-helper-test-argument")
                    .stderr(Stdio::null())
                    .spawn()
                    .unwrap(),
            );
            assert_eq!(source.stop(), Err(SourceError::Failed));
            assert_eq!(source.stop(), Ok(()));
        }
    }
}

#[cfg(windows)]
pub use windows::WmiSource;

#[cfg(not(windows))]
pub struct WmiSource {
    _private: (),
}

#[cfg(not(windows))]
impl WmiSource {
    pub fn new(consent: bool) -> Result<Self, SourceError> {
        if !consent {
            return Err(SourceError::AccessDenied);
        }
        Ok(Self { _private: () })
    }
}

#[cfg(not(windows))]
impl EventSource for WmiSource {
    fn start(&mut self, _: Duration) -> Result<LossReporting, SourceError> {
        Err(SourceError::Unsupported)
    }
    fn poll(&mut self, _: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        Err(SourceError::Unsupported)
    }
    fn snapshot(
        &mut self,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<Vec<ProcessInstance>, SourceError> {
        Err(SourceError::Unsupported)
    }
    fn stop(&mut self) -> Result<(), SourceError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_program_that_ends_during_a_scan_does_not_spoil_it() {
        use crate::model::GapReason::*;
        use crate::model::ScanExecution::{Cancelled as Stopped, Failed, Finished, Partial};
        // Cancelled before it starts, so that it looks at nothing.
        let mut scan = scan(&std::sync::atomic::AtomicBool::new(true)).unwrap();
        for (execution, gaps, expected) in [
            (Finished, vec![], Ok(())),
            (Partial, vec![ProcessExited], Ok(())),
            (Partial, vec![], Err(SourceError::Failed)),
            (
                Partial,
                vec![ProcessExited, ProcessIdentityChanged],
                Err(SourceError::Failed),
            ),
            (
                Partial,
                vec![ProcessExited, AccessDenied],
                Err(SourceError::AccessDenied),
            ),
            (Failed, vec![ProcessExited], Err(SourceError::Failed)),
            (Stopped, vec![Cancelled], Err(SourceError::Failed)),
        ] {
            scan.diagnostic.snapshot.execution = execution;
            scan.diagnostic.snapshot.coverage[0].gaps = gaps;
            assert_eq!(finished(&scan), expected, "{:?}", scan.diagnostic.snapshot);
        }
    }

    #[test]
    fn helper_errors_preserve_failure_kind_without_receipts() {
        let mut receipt = 0;
        for (line, expected) in [
            ("ERROR AccessDenied", SourceError::AccessDenied),
            ("ERROR Failed", SourceError::Failed),
            ("ERROR Unknown", SourceError::Disconnected),
            ("END", SourceError::Disconnected),
        ] {
            assert_eq!(parse_line(line, &mut receipt), Err(expected));
            assert_eq!(receipt, 0);
        }
        let event = parse_line("START 42 116444736000000001", &mut receipt).unwrap();
        assert_eq!(event.receipt, ReceiptId(1));
        assert_eq!(event.instance.start_time, None);
        assert_eq!(event.instance.boot_id, None);
    }
}
