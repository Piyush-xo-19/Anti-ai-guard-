//! The encrypted connection between one participant's laptop and the organizer's
//! computer, and the join file that sets it up.
//!
//! TLS 1.3 only. The laptop trusts only this event's certificate, so no other computer
//! can pose as the organizer. The organizer knows each laptop by the secret token in its
//! join file. Each exchange is one connection: the hello and one message, then the reply.

use crate::organizer::{now_ms, Organizer, OrganizerError};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConfig, ServerConnection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The name in every event's certificate. The laptop connects to an address and checks
/// this name, so the certificate does not depend on the network.
const NAME: &str = "anti-ai-guard.organizer";
const MAX_HELLO_BYTES: usize = 512;
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const MAX_REPLY_BYTES: usize = 4096;
const MAX_OPEN: usize = 64;
/// How many of these one address may hold, so that one computer cannot keep the others out.
/// A laptop needs one. The rest is for laptops that share an address behind a router.
const MAX_PER_ADDRESS: usize = 16;
/// How long one exchange may take in all.
const PATIENCE: Duration = Duration::from_secs(10);
const VERSION: u32 = 1;

/// What one participant needs to reach the organizer. Anyone who has it can report as
/// that participant.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub version: u32,
    /// The organizer's computer on the event's network.
    pub address: SocketAddr,
    pub session_id: String,
    pub token: String,
    /// The event's certificate, as hex.
    pub certificate: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Hello {
    session_id: String,
    token: String,
}

impl Join {
    /// Reads the file that `enroll` wrote.
    pub fn read(path: &Path) -> io::Result<Self> {
        let mut text = String::new();
        std::fs::File::open(path)?
            .take(16 * 1024)
            .read_to_string(&mut text)?;
        let join: Self = serde_json::from_str(&text).map_err(invalid)?;
        // A log can be named after the ID, so it must not lead to another folder.
        let plain = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
        if !join.session_id.chars().all(plain) {
            return Err(invalid(()));
        }
        Ok(join)
    }

    pub fn new(address: SocketAddr, session_id: String, token: String, certificate: &[u8]) -> Self {
        Self {
            version: VERSION,
            address,
            session_id,
            token,
            certificate: certificate
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        }
    }
}

/// Enrolls one laptop for each of `files`, at its seat if it has one, and writes its join
/// file there. Returns the new participants' IDs. If anything fails, nobody is enrolled.
pub fn enroll<W: Write>(
    organizer: &mut Organizer,
    address: SocketAddr,
    files: impl IntoIterator<Item = (Option<u16>, W)>,
) -> Result<Vec<String>, OrganizerError> {
    let (certificate, _) = organizer.identity()?;
    organizer.all_or_nothing(|organizer| {
        let laptops = files.into_iter().map(|(seat, mut file)| {
            let key = crate::screen::new_key().map_err(|_| OrganizerError::Storage)?;
            let id = format!("laptop-{}", &key[..8]);
            let token = organizer.enroll(&id)?;
            if let Some(seat) = seat {
                organizer.seat(&id, seat)?;
            }
            let join = Join::new(address, id.clone(), token, &certificate);
            serde_json::to_writer_pretty(&mut file, &join).map_err(|_| OrganizerError::Storage)?;
            file.flush().map_err(|_| OrganizerError::Storage)?;
            Ok(id)
        });
        laptops.collect()
    })
}

/// A new certificate and private key for one event, both DER.
pub fn new_identity() -> Result<(Vec<u8>, Vec<u8>), rcgen::Error> {
    let made = rcgen::generate_simple_self_signed(vec![NAME.to_owned()])?;
    Ok((made.cert.der().to_vec(), made.signing_key.serialize_der()))
}

fn invalid<E>(_: E) -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// shortcut: rustls marks the ring provider deprecated because it lacks post-quantum key
// exchange. Its other provider needs more build tools. Change when an event's traffic
// must stay secret for years.
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

/// A connection that fails once its time is up, however slowly the other side sends or
/// reads.
struct Timed {
    stream: TcpStream,
    deadline: Instant,
}

impl Timed {
    fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            deadline: Instant::now() + PATIENCE,
        }
    }

    fn left(&self) -> io::Result<Option<Duration>> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(Some(left))
    }
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(self.left()?)?;
        self.stream.read(buffer)
    }
}

impl Write for Timed {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(self.left()?)?;
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}

/// One part of an exchange: its length, then its bytes.
fn send(stream: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    let length = u32::try_from(bytes.len()).map_err(invalid)?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(bytes)
}

fn take(stream: &mut impl Read, max: usize) -> io::Result<String> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(invalid)
}

/// The laptop's side of the connection.
pub struct Client {
    config: Arc<ClientConfig>,
    address: SocketAddr,
    hello: String,
}

impl Client {
    pub fn new(join: &Join) -> io::Result<Self> {
        let hex = join.certificate.as_bytes();
        if join.version != VERSION || !hex.len().is_multiple_of(2) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let certificate = hex.chunks(2).map(|pair| {
            u8::from_str_radix(std::str::from_utf8(pair).map_err(invalid)?, 16).map_err(invalid)
        });
        let certificate: io::Result<Vec<u8>> = certificate.collect();
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(certificate?))
            .map_err(invalid)?;
        let config = ClientConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(invalid)?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let hello = Hello {
            session_id: join.session_id.clone(),
            token: join.token.clone(),
        };
        Ok(Self {
            config: Arc::new(config),
            address: join.address,
            hello: serde_json::to_string(&hello).map_err(invalid)?,
        })
    }

    /// Sends one message and returns the reply. Nothing comes back when the organizer
    /// cannot be reached, is not this event's organizer, or refuses the laptop.
    pub fn exchange(&self, message: &str) -> Option<String> {
        self.try_exchange(message).ok()
    }

    fn try_exchange(&self, message: &str) -> io::Result<String> {
        let tcp = TcpStream::connect_timeout(&self.address, PATIENCE / 2)?;
        let name = ServerName::try_from(NAME).map_err(invalid)?;
        let tls = ClientConnection::new(self.config.clone(), name).map_err(invalid)?;
        let mut stream = rustls::StreamOwned::new(tls, Timed::new(tcp));
        send(&mut stream, self.hello.as_bytes())?;
        send(&mut stream, message.as_bytes())?;
        stream.flush()?;
        take(&mut stream, MAX_REPLY_BYTES)
    }
}

/// Takes the laptops' messages until the program is stopped.
pub fn serve(listener: TcpListener, organizer: Arc<Mutex<Organizer>>) -> io::Result<()> {
    let identity = organizer.lock().map_err(invalid)?.identity();
    let (certificate, key) = identity.map_err(invalid)?;
    let config = ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(invalid)?
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(certificate)],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
        )
        .map_err(invalid)?;
    let config = Arc::new(config);
    let mut open = HashMap::new();
    loop {
        let Ok((stream, address)) = listener.accept() else {
            // The computer is short of something. Asking again at once would not help.
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };
        let Some(place) = place(&mut open, address.ip()) else {
            continue;
        };
        let (config, organizer) = (config.clone(), organizer.clone());
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = connection(stream, config, &organizer);
            drop(place);
        });
    }
}

/// A place for one more connection from this address, if there is one. The connection holds
/// it until it ends, however it ends.
// shortcut: several computers, or one with several addresses, can still take all places. A
// laptop tries again a few seconds later, and the screen shows the ones that stay silent.
fn place(open: &mut HashMap<IpAddr, Arc<()>>, address: IpAddr) -> Option<Arc<()>> {
    open.retain(|_, held| Arc::strong_count(held) > 1);
    let taken: usize = open.values().map(|held| Arc::strong_count(held) - 1).sum();
    let held = open.entry(address).or_default();
    let free = taken < MAX_OPEN && Arc::strong_count(held) <= MAX_PER_ADDRESS;
    free.then(|| held.clone())
}

/// One exchange. A laptop that is refused gets no reply at all.
fn connection(
    tcp: TcpStream,
    config: Arc<ServerConfig>,
    organizer: &Mutex<Organizer>,
) -> io::Result<()> {
    let tls = ServerConnection::new(config).map_err(invalid)?;
    let mut stream = rustls::StreamOwned::new(tls, Timed::new(tcp));
    let hello = take(&mut stream, MAX_HELLO_BYTES)?;
    let hello: Hello = serde_json::from_str(&hello).map_err(invalid)?;
    let known = organizer
        .lock()
        .map_err(invalid)?
        .knows(&hello.session_id, &hello.token);
    if !known.map_err(invalid)? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let message = take(&mut stream, MAX_MESSAGE_BYTES)?;
    let reply = {
        let mut organizer = organizer.lock().map_err(invalid)?;
        organizer.receive(&hello.session_id, &message, now_ms())
    };
    send(&mut stream, reply.map_err(invalid)?.as_bytes())?;
    stream.conn.send_close_notify();
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_file_that_cannot_be_written_enrolls_nobody() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let path = std::env::temp_dir().join(format!("guard-enroll-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut organizer = Organizer::create(&path).unwrap();
        let address = "127.0.0.1:8471".parse().unwrap();
        // A writer with a buffer fails only when that is emptied.
        let full: [Box<dyn Write>; 2] = [Box::new(Full), Box::new(io::BufWriter::new(Full))];
        for full in full {
            // Not even the one before it, whose file was written.
            let good: Box<dyn Write> = Box::new(io::sink());
            let files = [(Some(1), good), (Some(2), full)];
            assert!(enroll(&mut organizer, address, files).is_err());
            assert!(organizer.sessions(0).unwrap().is_empty());
        }
        // The next try works.
        let ids = enroll(&mut organizer, address, [(Some(2), io::sink())]).unwrap();
        let sessions = organizer.sessions(0).unwrap();
        assert_eq!(
            (ids, sessions[0].seat),
            (vec![sessions[0].id.clone()], Some(2))
        );
        drop(organizer);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_join_file_cannot_name_another_folder() {
        let path = std::env::temp_dir().join(format!("guard-join-{}.json", std::process::id()));
        for (id, fits) in [
            ("laptop-91613dd5", true),
            ("../laptop", false),
            ("C:x", false),
        ] {
            let address = "127.0.0.1:8471".parse().unwrap();
            let join = Join::new(address, id.into(), String::new(), &[]);
            std::fs::write(&path, serde_json::to_string(&join).unwrap()).unwrap();
            let read = Join::read(&path);
            let _ = std::fs::remove_file(&path);
            assert_eq!(read.is_ok(), fits, "{id}");
        }
    }

    #[test]
    fn one_address_gets_a_quarter_of_the_places() {
        let mut open = HashMap::new();
        let mut ask = |last: u8| place(&mut open, [10, 0, 0, last].into());
        let one: Vec<_> = (0..20).filter_map(|_| ask(1)).collect();
        assert_eq!(one.len(), 16);
        let others: Vec<_> = (2..100).filter_map(&mut ask).collect();
        assert_eq!(others.len(), 48);
        drop(one);
        let last = ask(1);
        assert!(last.is_some());
        drop(others);
        assert!(ask(2).is_some());
        // Nothing is kept about an address without a connection.
        assert_eq!(open.len(), 2);
    }

    #[test]
    fn a_connection_ends_when_its_time_is_up_although_bytes_still_arrive() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut slow = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let mut timed = Timed {
            stream: listener.accept().unwrap().0,
            deadline: Instant::now() + Duration::from_millis(300),
        };
        std::thread::spawn(move || {
            while slow.write_all(b"x").is_ok() {
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        // At this pace it would take 20 seconds.
        assert!(timed.read_exact(&mut [0; 1000]).is_err());
        assert!(timed.deadline.elapsed() < Duration::from_secs(5));
        // Windows can end the read a moment before the deadline, but not much sooner.
        let left = timed.deadline.saturating_duration_since(Instant::now());
        assert!(left < Duration::from_millis(100), "{left:?} left");
        // Nothing can be sent any more either.
        timed.deadline = Instant::now();
        assert!(timed.write(b"x").is_err());
    }
}
