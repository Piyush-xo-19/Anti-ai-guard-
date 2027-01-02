//! Live process events from the kernel of Linux (`drivers/connector/cn_proc.c`). A message
//! says that a program started, renamed itself or ended, but not what it is called. That is
//! read from `/proc` at once. The messages are numbered, so a lost one is noticed.
//!
//! An administrator can still stop this program or hold it up. Not every kind of tampering is
//! noticed.
use super::inbox::{Inbox, Raw, Running};
use super::source::EventSource;
use super::{Loss, ProcessEvent, ProcessEventKind, SourceError};
use crate::model::GapReason;
use crate::processes::{self, known_tool};
use crate::scan::ScanResult;
use crate::session::Signal;
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::net::UdpSocket;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// In nanoseconds. Nobody can use an AI tool in less.
const SECOND: u64 = 1_000_000_000;

/// What is needed of a message, which is a `cn_msg` with a `proc_event` in it.
struct Message {
    /// Counts the messages of one processor.
    number: u32,
    /// In an answer: the number after the one in the request.
    answers: u32,
    kind: u32,
    processor: u32,
    /// In nanoseconds, by `CLOCK_MONOTONIC`.
    time: u64,
    /// In an answer: the error, or 0.
    thread: u32,
    program: u32,
    /// Only if it renamed itself. The rest is zero.
    name: [u8; 16],
}

impl Message {
    fn read(bytes: &[u8]) -> Option<Self> {
        let word = |at: usize| Some(u32::from_ne_bytes(*bytes.get(at..)?.first_chunk()?));
        Some(Self {
            number: word(24)?,
            answers: word(28)?,
            kind: word(36)?,
            processor: word(40)?,
            time: u64::from_ne_bytes(*bytes.get(44..)?.first_chunk()?),
            thread: word(52)?,
            program: word(56)?,
            name: *bytes.get(60..)?.first_chunk()?,
        })
    }
}

/// Reads the messages on a thread of its own, because many programs end soon after their
/// start, and their names with them.
struct Reader {
    send: SyncSender<Raw>,
    running: Running,
    loss: Arc<OnceLock<Loss>>,
    too_short: Arc<AtomicU64>,
    /// The number of the last message, for each processor.
    numbers: HashMap<u32, u32>,
    /// Programs that were gone before their names were read, and when they started.
    unread: HashMap<u32, u64>,
}

impl Reader {
    fn run(mut self, socket: &UdpSocket, stop: &AtomicBool) {
        let (mut buffer, mut stopping) = ([0; 1024], false);
        loop {
            if !stopping && stop.load(Ordering::Relaxed) {
                stopping = true;
                // The kernel adds nothing more, so the queue has an end.
                let last = ask(socket, libc::PROC_CN_MCAST_IGNORE);
                if last.and_then(|()| socket.set_nonblocking(true)).is_err() {
                    return self.lose(Loss::TransportFailed);
                }
            }
            match socket.recv(&mut buffer) {
                Ok(size) => match Message::read(&buffer[..size]) {
                    Some(message) => self.handle(&message),
                    None => self.lose(Loss::InvalidMetadata),
                },
                Err(error) if error.raw_os_error() == Some(libc::ENOBUFS) => {
                    self.lose(Loss::QueueOverflow);
                }
                Err(error) => match error.kind() {
                    ErrorKind::WouldBlock if stopping => break,
                    ErrorKind::WouldBlock | ErrorKind::Interrupted => {}
                    _ => return self.lose(Loss::TransportFailed),
                },
            }
        }
        let now = now();
        for pid in self.unread.keys().copied().collect::<Vec<_>>() {
            self.gone(pid, now);
        }
    }

    fn handle(&mut self, message: &Message) {
        let last = self.numbers.insert(message.processor, message.number);
        if last.is_some_and(|last| message.number != last.wrapping_add(1)) {
            self.lose(Loss::SourceReported);
        }
        // A program's other threads have messages of their own.
        if message.thread != message.program {
            return;
        }
        let pid = message.program;
        match message.kind {
            libc::PROC_EVENT_EXEC => {
                self.gone(pid, message.time);
                // shortcut: a program that is replaced by another one (exec) before this line
                // is taken for that one. If a tool hides that way, use `fanotify`, whose
                // message has the file itself.
                match processes::tool(pid) {
                    Ok(None) => {}
                    Ok(Some(tool)) => self.started(pid, tool, true),
                    Err(GapReason::ProcessExited) => {
                        self.unread.insert(pid, message.time);
                    }
                    Err(_) => self.lose(Loss::InvalidMetadata),
                }
            }
            libc::PROC_EVENT_COMM => {
                let name = String::from_utf8_lossy(&message.name);
                if let Some((tool, _)) = known_tool(name.trim_end_matches('\0').as_ref()) {
                    // Now it is known, even if nobody could read its first names.
                    self.unread.remove(&pid);
                    self.started(pid, tool, false);
                }
            }
            libc::PROC_EVENT_EXIT => {
                self.gone(pid, message.time);
                let Ok(mut running) = self.running.lock() else {
                    return self.lose(Loss::TransportFailed);
                };
                let known = running.iter().find(|known| known.0 == pid).copied();
                if let Some((pid, created)) = known {
                    running.remove(&(pid, created));
                    self.send(ProcessEventKind::Stopped, None, pid, Some(created));
                }
            }
            // A copy that a tool makes of itself (fork) is no start of a program. The tool has
            // been reported, and the next full look finds the copy.
            _ => {}
        }
    }

    /// A known program has started, or it has a known name now, which counts only if it was
    /// not known before.
    fn started(&self, pid: u32, tool: &'static str, new: bool) {
        let created = processes::started(pid).ok();
        let Ok(mut running) = self.running.lock() else {
            return self.lose(Loss::TransportFailed);
        };
        if created.is_none_or(|created| running.insert((pid, created))) || new {
            self.send(ProcessEventKind::Started, Some(tool), pid, created);
        }
    }

    /// A program has ended, or another one has taken its place. If nobody knows what it was
    /// called, it was either too short to matter, or this thread was too slow.
    fn gone(&mut self, pid: u32, time: u64) {
        match self.unread.remove(&pid) {
            None => {}
            Some(start) if time.saturating_sub(start) < SECOND => {
                self.too_short.fetch_add(1, Ordering::Relaxed);
            }
            Some(_) => self.lose(Loss::SourceReported),
        }
    }

    fn send(
        &self,
        kind: ProcessEventKind,
        tool: Option<&'static str>,
        pid: u32,
        created: Option<u64>,
    ) {
        let raw = Raw {
            kind,
            tool,
            pid,
            created,
        };
        if self.send.try_send(raw).is_err() {
            self.lose(Loss::QueueOverflow);
        }
    }

    fn lose(&self, loss: Loss) {
        let _ = self.loss.set(loss);
    }
}

/// The time by the clock of the messages.
fn now() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a valid output pointer. Every Linux has this clock.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut time) };
    time.tv_sec as u64 * SECOND + time.tv_nsec as u64
}

/// A socket for the messages. `UdpSocket` only lends it its functions, which are the same for
/// every kind.
fn open() -> io::Result<UdpSocket> {
    let kind = libc::SOCK_DGRAM | libc::SOCK_CLOEXEC;
    // SAFETY: only numbers go in.
    let socket = unsafe { libc::socket(libc::AF_NETLINK, kind, libc::NETLINK_CONNECTOR) };
    if socket < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a new socket that belongs to nothing else.
    let socket = unsafe { OwnedFd::from_raw_fd(socket) };
    // SAFETY: zero is a valid value of every field.
    let mut address: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    address.nl_family = libc::AF_NETLINK as libc::sa_family_t;
    address.nl_groups = libc::CN_IDX_PROC;
    // In bytes. The queue has room for about 17,000 messages then.
    let queue: libc::c_int = 8 << 20;
    // SAFETY: an open socket, and pointers to values of the size that stands beside them.
    let failed = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_RCVBUFFORCE,
            (&raw const queue).cast(),
            size_of_val(&queue) as libc::socklen_t,
        ) != 0
            || libc::bind(
                socket.as_raw_fd(),
                (&raw const address).cast(),
                size_of_val(&address) as libc::socklen_t,
            ) != 0
    };
    if failed {
        return Err(io::Error::last_os_error());
    }
    let socket = UdpSocket::from(socket);
    socket.set_read_timeout(Some(Duration::from_millis(100)))?;
    Ok(socket)
}

/// Tells the kernel whether this program listens.
fn ask(socket: &UdpSocket, wish: u32) -> io::Result<()> {
    // Length, type, number and sender. Then what it is about, its number, the number that the
    // answer counts on from, and the length of the wish.
    let header = [40, libc::NLMSG_DONE as u32, 0, 0];
    let about = [libc::CN_IDX_PROC, libc::CN_VAL_PROC, 0, std::process::id()];
    let words = header.into_iter().chain(about).chain([4, wish]);
    let request: Vec<u8> = words.flat_map(u32::to_ne_bytes).collect();
    socket.send(&request).map(|_| ())
}

/// Asks for the messages, and waits until the kernel agrees.
fn listen() -> Result<UdpSocket, SourceError> {
    let failed = |error: io::Error| match error.kind() {
        ErrorKind::PermissionDenied => SourceError::AccessDenied,
        _ => SourceError::Failed,
    };
    let socket = open().map_err(failed)?;
    ask(&socket, libc::PROC_CN_MCAST_LISTEN).map_err(failed)?;
    let (mut buffer, until) = ([0; 1024], Instant::now() + Duration::from_secs(2));
    while Instant::now() < until {
        let size = match socket.recv(&mut buffer) {
            Ok(size) => size,
            Err(error) if error.kind() == ErrorKind::WouldBlock => continue,
            Err(error) => return Err(failed(error)),
        };
        // Others can listen too, and everyone hears every answer.
        let answer = Message::read(&buffer[..size]).filter(|message| {
            message.kind == libc::PROC_EVENT_NONE && message.answers == std::process::id() + 1
        });
        match answer {
            None => {}
            Some(answer) if answer.thread == 0 => return Ok(socket),
            Some(_) => return Err(SourceError::Failed),
        }
    }
    // To a program in a container, the kernel says nothing.
    Err(SourceError::Unsupported)
}

pub struct ProcEvents {
    /// The thread, and what tells it to stop.
    reader: Option<(JoinHandle<()>, Arc<AtomicBool>)>,
    inbox: Inbox,
    too_short: Arc<AtomicU64>,
}

impl ProcEvents {
    pub fn new(consent: bool) -> Result<Self, SourceError> {
        if !consent {
            return Err(SourceError::AccessDenied);
        }
        Ok(Self {
            reader: None,
            inbox: Inbox::default(),
            too_short: Arc::default(),
        })
    }
}

impl EventSource for ProcEvents {
    fn start(&mut self) -> Result<(), SourceError> {
        self.stop()?;
        // The count of the last start has been taken, also if this one fails.
        self.too_short = Arc::default();
        processes::sees_all().map_err(|reason| match reason {
            GapReason::Unsupported => SourceError::Unsupported,
            _ => SourceError::AccessDenied,
        })?;
        let socket = listen()?;
        let reader = Reader {
            send: self.inbox.open(),
            running: self.inbox.running.clone(),
            loss: self.inbox.loss.clone(),
            too_short: self.too_short.clone(),
            numbers: HashMap::new(),
            unread: HashMap::new(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let thread = thread::Builder::new().spawn(move || reader.run(&socket, &stopped));
        self.reader = Some((thread.map_err(|_| SourceError::Failed)?, stop));
        Ok(())
    }

    fn poll(&mut self, wait: Duration) -> Result<Option<ProcessEvent>, SourceError> {
        self.inbox.poll(wait)
    }

    fn take_signals(&mut self) -> Vec<Signal> {
        self.inbox.take_signals()
    }

    fn snapshot(&mut self, cancelled: &AtomicBool) -> Result<(), SourceError> {
        self.inbox.snapshot(cancelled)
    }

    fn take_scan(&mut self) -> Option<ScanResult> {
        self.inbox.take_scan()
    }

    fn stop(&mut self) -> Result<(), SourceError> {
        let Some((reader, stop)) = self.reader.take() else {
            return Ok(());
        };
        stop.store(true, Ordering::Relaxed);
        let ended = reader.join();
        self.inbox.close();
        ended.map_err(|_| SourceError::Failed)
    }

    fn transport_loss(&self) -> Option<Loss> {
        self.inbox.loss.get().copied()
    }

    fn too_short(&self) -> u64 {
        self.too_short.load(Ordering::Relaxed)
    }
}

impl Drop for ProcEvents {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{self, Receiver};

    /// No program can have this number.
    const NOBODY: u32 = u32::MAX;

    fn reader() -> (Reader, Receiver<Raw>) {
        let (send, events) = mpsc::sync_channel(2);
        let reader = Reader {
            send,
            running: Arc::default(),
            loss: Arc::default(),
            too_short: Arc::default(),
            numbers: HashMap::new(),
            unread: HashMap::new(),
        };
        (reader, events)
    }

    /// A message as the kernel writes it.
    fn message(
        (processor, number): (u32, u32),
        kind: u32,
        (thread, program): (u32, u32),
        time: u64,
        name: &str,
    ) -> Vec<u8> {
        let mut bytes = vec![0; 76];
        for (at, word) in [
            (24, number),
            (36, kind),
            (40, processor),
            (52, thread),
            (56, program),
        ] {
            bytes[at..at + 4].copy_from_slice(&word.to_ne_bytes());
        }
        bytes[44..52].copy_from_slice(&time.to_ne_bytes());
        bytes[60..60 + name.len()].copy_from_slice(name.as_bytes());
        bytes
    }

    /// Hands over the next message of processor 0, which has no gaps.
    fn tell(reader: &mut Reader, kind: u32, thread: u32, program: u32, time: u64, name: &str) {
        let number = reader.numbers.get(&0).map_or(7, |last| last + 1);
        let bytes = message((0, number), kind, (thread, program), time, name);
        reader.handle(&Message::read(&bytes).unwrap());
    }

    #[test]
    fn a_missing_number_is_a_lost_message() {
        for (messages, loss) in [
            // Every processor counts for itself, and after the highest number comes 0.
            (&[(0, 5), (1, 90), (0, 6), (1, 91), (0, 7)][..], None),
            (&[(3, u32::MAX), (3, 0), (3, 1)], None),
            (&[(0, 5), (1, 6), (0, 7)], Some(&Loss::SourceReported)),
            (&[(0, 5), (0, 5)], Some(&Loss::SourceReported)),
        ] {
            let (mut reader, _events) = reader();
            for &from in messages {
                let bytes = message(from, libc::PROC_EVENT_NONE, (0, 0), 0, "");
                assert!(Message::read(&bytes[..75]).is_none());
                reader.handle(&Message::read(&bytes).unwrap());
            }
            assert_eq!(reader.loss.get(), loss, "{messages:?}");
        }
    }

    #[test]
    fn a_program_that_nobody_could_read_was_too_short_or_is_a_loss() {
        use libc::{PROC_EVENT_COMM, PROC_EVENT_EXEC as START, PROC_EVENT_EXIT as END};
        for (name, last, lived, too_short, loss) in [
            ("", END, SECOND - 1, 1, None),
            ("", END, SECOND, 0, Some(&Loss::SourceReported)),
            // Another program takes its place, and is not read either.
            ("", START, SECOND - 1, 1, None),
            ("", START, SECOND, 0, Some(&Loss::SourceReported)),
            // It gave itself a new name. Only a known one says what it was.
            ("editor", END, SECOND, 0, Some(&Loss::SourceReported)),
            ("ollama", END, SECOND - 1, 0, None),
            ("ollama", END, SECOND, 0, None),
        ] {
            let (mut reader, _events) = reader();
            tell(&mut reader, START, NOBODY, NOBODY, 50, "");
            tell(&mut reader, PROC_EVENT_COMM, NOBODY, NOBODY, 55, name);
            // The end of one of its threads is not its own end.
            tell(&mut reader, END, 1, NOBODY, 60, "");
            assert_eq!(reader.too_short.load(Ordering::Relaxed), 0);
            tell(&mut reader, last, NOBODY, NOBODY, 50 + lived, "");
            assert_eq!(reader.too_short.load(Ordering::Relaxed), too_short);
            assert_eq!(reader.loss.get(), loss, "{name}");
            assert_eq!(reader.unread.len(), usize::from(last == START));
        }
    }

    /// The monitor adds the count up after every start, also after one that failed.
    #[test]
    fn a_start_that_fails_counts_no_program_twice() {
        let mut source = ProcEvents::new(true).unwrap();
        source.too_short.store(7, Ordering::Relaxed);
        assert_eq!(source.stop(), Ok(()));
        assert_eq!(source.too_short(), 7);
        // Without administrator rights it fails.
        let _ = source.start();
        assert_eq!(source.too_short(), 0);
    }

    /// Another socket takes the place of the kernel here.
    #[test]
    fn what_came_before_the_stop_is_still_read() {
        let [ours, kernel] = [(); 2].map(|()| UdpSocket::bind("127.0.0.1:0").unwrap());
        ours.connect(kernel.local_addr().unwrap()).unwrap();
        kernel.connect(ours.local_addr().unwrap()).unwrap();
        kernel.set_nonblocking(true).unwrap();
        for (lived, too_short, loss) in [(0, 1, None), (SECOND, 0, Some(&Loss::SourceReported))] {
            let (reader, events) = reader();
            let (counted, lost) = (reader.too_short.clone(), reader.loss.clone());
            let [nobody, other] = [NOBODY, NOBODY - 1].map(|number| (number, number));
            let started = now() - lived;
            for bytes in [
                message((0, 1), libc::PROC_EVENT_EXEC, nobody, started, ""),
                message((0, 2), libc::PROC_EVENT_COMM, other, started, "ollama"),
            ] {
                kernel.send(&bytes).unwrap();
            }
            reader.run(&ours, &AtomicBool::new(true));
            let mut request = [0; 64];
            assert_eq!(kernel.recv(&mut request).unwrap(), 40);
            let wish = libc::PROC_CN_MCAST_IGNORE.to_ne_bytes();
            assert_eq!(request[36..40], wish);
            assert_eq!(events.try_iter().count(), 1);
            // Nobody heard of an end, so the program that could not be read lived until now.
            assert_eq!(counted.load(Ordering::Relaxed), too_short);
            assert_eq!(lost.get(), loss);
        }
    }

    #[test]
    fn a_new_name_counts_once_and_an_end_only_for_a_known_program() {
        use libc::{PROC_EVENT_COMM as RENAMED, PROC_EVENT_EXIT as END};
        let (mut reader, events) = reader();
        let (me, other) = (std::process::id(), NOBODY);
        for (kind, thread, program, name, expected) in [
            (RENAMED, me, me, "editor", None),
            (RENAMED, other, me, "ollama", None),
            (RENAMED, me, me, "ollama", Some((Some("ollama"), true))),
            (RENAMED, me, me, "claude", None),
            (END, other, me, "", None),
            (END, me, me, "", Some((None, true))),
            (END, me, me, "", None),
            // It is gone already, so nobody knows when it started.
            (
                RENAMED,
                other,
                other,
                "claude",
                Some((Some("claude-code"), false)),
            ),
            (END, other, other, "", None),
        ] {
            tell(&mut reader, kind, thread, program, 0, name);
            let event = events.try_recv().ok();
            let event = event.map(|raw| (raw.tool, raw.created.is_some()));
            assert_eq!(event, expected, "{kind:x} {thread} {program} {name}");
        }
        assert_eq!(reader.loss.get(), None);
        // Nobody takes the events out.
        for _ in 0..3 {
            tell(&mut reader, RENAMED, other, other, 0, "claude");
        }
        assert_eq!(reader.loss.get(), Some(&Loss::QueueOverflow));
    }
}
