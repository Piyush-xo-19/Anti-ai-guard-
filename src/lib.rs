//! Consented, bounded diagnostic preflight. No competition verification.
pub mod alert;
#[cfg(windows)]
mod artifact;
pub mod audit;
#[cfg(any(windows, target_os = "linux", test))]
mod boot;
pub mod cancellation;
mod catalog;
pub mod connection;
pub mod inventory;
#[cfg(all(windows, test))]
mod lab;
pub mod model;
pub mod organizer;
pub mod participant;
pub mod platform;
pub mod policy;
pub mod processes;
pub mod report;
pub mod runtime;
pub mod scan;
pub mod screen;
pub mod session;
pub mod start;
pub mod sync;
#[cfg(all(target_os = "linux", test))]
mod test_folder;
pub mod watch;
use std::ffi::{OsStr, OsString};
use std::fmt;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const HELP:&str="Anti-AI Guard
Monitoring for programming competitions that ban AI help (early development).

Usage: anti-ai-guard [OPTION]
       anti-ai-guard inventory --consent [--bin-root PATH] [--npm-prefix PATH] [--include-path] [--json]
       anti-ai-guard processes --consent [--json]
       anti-ai-guard scan --consent [--bin-root PATH] [--npm-prefix PATH] [--include-path] [--processes] [--json]
       anti-ai-guard monitor --consent --processes --duration-secs N [--rescan-secs N] [--retries N] [--json]
       anti-ai-guard organizer --database PATH [--new] [--port N] [--listen IP:PORT]
       anti-ai-guard enroll --database PATH [--new] --address IP:PORT --seats N-M --out FOLDER
       anti-ai-guard enroll --database PATH [--new] --address IP:PORT --out FILE
       anti-ai-guard summary --database PATH --out FILE
       anti-ai-guard join --consent --file FILE [--log PATH] [--duration-secs N] [--bin-root PATH] [--npm-prefix PATH] [--include-path]

Options:
  -h, --help       Show this help
  -V, --version    Show the program version

Without an option, the program looks for a join file such as seat-012.json in its own folder.
If there is one, it asks for consent and then joins. Windows then asks for administrator
rights. On Linux, start it so: sudo env \"PATH=$PATH\" ./anti-ai-guard

Inventory requires at least one of --bin-root, --npm-prefix or --include-path.
Scan requires at least one of those scope options or --processes.
Inventory checks fixed executable names and npm manifests in approved roots.
Processes checks known native name indicators in every account. Names alone require review.
Scan combines only the scopes explicitly selected; no default disk/PATH/process inspection.
--include-path opts into PATH directories; empty segments are ignored, relative/network roots are rejected.
No discovered assistant is executed, no command lines or memory are read, and no eligibility is issued.
Monitor looks for the same names, and the system tells it when a program starts or stops.
It needs administrator rights and a duration of 1-3600 seconds. Rescans use 1-60 seconds
and retries use 0-3. On Windows only one monitor or join can watch at a time: the later one
takes over.
Organizer shows one event's participants on a page that only this computer can open.
--new starts the event's database; without it the database must exist.
--listen also takes the laptops' encrypted messages on this computer's network address.
Enroll adds a participant for each seat, such as --seats 1-40 or --seats 7, and writes the
join files seat-001.json, seat-002.json and so on for their laptops. The organizers' page
then shows the seat. Without --seats it adds one participant and writes one file.
Summary writes one page about an event that is over, with every alert and decision by seat.
It only reads the database, and it never replaces a file.
Join checks this laptop, watches its programs live and reports to the organizer until
the time is over (8 hours, at most 24) or Ctrl+C. It needs administrator rights. Its log is
beside FILE, named after the session, or at --log. The same log continues a session that
stopped. Its --include-path skips PATH entries that cannot be searched.
Help/version do not inspect installations, processes, or files.
JSON and text derive from the same minimized, bounded diagnostic report.
";
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// No option was given, as after a double-click.
    Start,
    Help,
    Version,
    Collect(ScanOptions),
    Monitor(MonitorOptions),
    Organizer(OrganizerOptions),
    Enroll(EnrollOptions),
    Join(JoinOptions),
    /// A page about the event in `database`, in the new file `out`.
    Summary {
        database: std::path::PathBuf,
        out: std::path::PathBuf,
    },
}
#[derive(Debug, PartialEq, Eq)]
pub struct JoinOptions {
    /// The check before monitoring: processes, and any installation places given.
    pub scan: ScanOptions,
    pub file: std::path::PathBuf,
    /// None puts it beside `file`, named after the session.
    pub log: Option<std::path::PathBuf>,
    pub seconds: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub struct EnrollOptions {
    pub database: std::path::PathBuf,
    pub new: bool,
    /// Where the laptop will find the organizer.
    pub address: std::net::SocketAddr,
    /// One participant for each seat. None adds one without a seat.
    pub seats: Option<std::ops::RangeInclusive<u16>>,
    /// The folder for the join files of the seats, or the one file.
    pub out: std::path::PathBuf,
}
#[derive(Debug, PartialEq, Eq)]
pub struct OrganizerOptions {
    pub database: std::path::PathBuf,
    /// Start a new event instead of continuing one.
    pub new: bool,
    pub port: u16,
    /// Where to take the laptops' messages. None keeps the screen only.
    pub listen: Option<std::net::SocketAddr>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct MonitorOptions {
    pub config: runtime::session::Config,
    pub format: OutputFormat,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Json,
}
#[derive(Debug, PartialEq, Eq)]
pub struct ScanOptions {
    pub roots: Vec<inventory::InventoryRoot>,
    pub include_path: bool,
    pub processes: bool,
    pub format: OutputFormat,
    pub(crate) consent: bool,
}
impl ScanOptions {
    /// Replaces `--include-path` by the folders of PATH that can be searched. For someone who
    /// joins an event the installed tools are only information, so no entry may stop them.
    /// shortcut: of a long PATH only the last folders count, up to the limit of every scan.
    /// Those of Windows itself come first.
    pub fn with_usable_path(mut self, path: Option<&OsStr>) -> Self {
        let included = std::mem::take(&mut self.include_path);
        let folders = path.filter(|_| included).map(std::env::split_paths);
        let folders: Vec<_> = folders.into_iter().flatten().collect();
        let kind = inventory::RootKind::WindowsNpmPrefix;
        let listed = |roots: &[inventory::InventoryRoot], kind, path: &std::path::Path| {
            roots
                .iter()
                .any(|root| root.kind == kind && inventory::same_location(&root.path, path))
        };
        // A repeated flag names one folder, as the scan counts it, and takes no more room.
        if included {
            for root in std::mem::take(&mut self.roots) {
                if !listed(&self.roots, root.kind, &root.path) {
                    self.roots.push(root);
                }
            }
        }
        for path in folders.into_iter().rev() {
            if self.roots.len() < inventory::MAX_ROOTS
                && valid_cli_root(&path)
                && !listed(&self.roots, kind, &path)
            {
                self.roots.push(inventory::InventoryRoot { path, kind });
            }
        }
        self
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct InventoryOptions {
    pub roots: Vec<inventory::InventoryRoot>,
    pub include_path: bool,
}
#[derive(Debug, PartialEq, Eq)]
pub enum ArgumentError {
    Unsupported,
    PathUnavailable,
    InvalidPathEntry(usize),
    TooManyPathRoots,
}
impl fmt::Display for ArgumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => f.write_str("unsupported arguments; run anti-ai-guard --help for usage"),
            Self::PathUnavailable => f.write_str("PATH scope rejected: missing, over size limit, or no directory scope; use explicit roots"),
            Self::InvalidPathEntry(index) => write!(f, "PATH scope rejected: invalid entry {index}; use absolute local directory entries or explicit roots"),
            Self::TooManyPathRoots => f.write_str("PATH scope rejected: more than 32 distinct root/selector pairs across combined explicit roots and PATH; reduce the combined scope"),
        }
    }
}
impl std::error::Error for ArgumentError {}
#[cfg(windows)]
fn has_unexpanded_windows_variable(path: &std::path::Path) -> bool {
    path.components().any(|component| {
        let text = component.as_os_str().to_string_lossy();
        let mut previous = None;
        for (index, _) in text.match_indices('%') {
            if previous.is_some_and(|start| index > start + 1) {
                return true;
            }
            previous = Some(index);
        }
        false
    })
}
fn valid_cli_root(path: &std::path::Path) -> bool {
    #[cfg(windows)]
    if has_unexpanded_windows_variable(path) {
        return false;
    }
    inventory::valid_root(path)
}
/// Expand only explicitly opted-in PATH. No filesystem access occurs here.
pub fn inventory_request(
    options: InventoryOptions,
    path: Option<&OsStr>,
) -> Result<inventory::InventoryRequest, ArgumentError> {
    let mut roots = options.roots;
    if roots.iter().any(|r| !valid_cli_root(&r.path)) {
        return Err(ArgumentError::Unsupported);
    }
    if options.include_path {
        let path = path
            .filter(|p| p.len() <= 32768)
            .ok_or(ArgumentError::PathUnavailable)?;
        for (index, path) in std::env::split_paths(path).enumerate() {
            // Empty PATH segments do not declare a directory or opt into cwd.
            // Keep the original index for errors in later nonempty segments.
            if path.as_os_str().is_empty() {
                continue;
            }
            if !valid_cli_root(&path) {
                return Err(ArgumentError::InvalidPathEntry(index + 1));
            }
            roots.push(inventory::InventoryRoot {
                path,
                kind: inventory::RootKind::WindowsNpmPrefix,
            });
        }
        if roots.is_empty() {
            return Err(ArgumentError::PathUnavailable);
        }
        return inventory::InventoryRequest::new(true, roots, inventory::Limits::default())
            .map_err(|_| ArgumentError::TooManyPathRoots);
    }
    inventory::InventoryRequest::new(true, roots, inventory::Limits::default())
        .map_err(|_| ArgumentError::Unsupported)
}
fn parse_monitor(args: Vec<OsString>) -> Result<Command, ArgumentError> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return Ok(Command::Help);
    }
    let mut consent = false;
    let mut processes = false;
    let mut duration = None;
    let mut rescan = None;
    let mut retries = None;
    let mut json = false;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--consent" && !consent {
            consent = true;
        } else if arg == "--processes" && !processes {
            processes = true;
        } else if arg == "--json" && !json {
            json = true;
        } else if arg == "--duration-secs" && duration.is_none() {
            duration = Some(
                args.next()
                    .and_then(|s| s.to_str().and_then(|s| s.parse::<u64>().ok()))
                    .ok_or(ArgumentError::Unsupported)?,
            );
        } else if arg == "--rescan-secs" && rescan.is_none() {
            rescan = Some(
                args.next()
                    .and_then(|s| s.to_str().and_then(|s| s.parse::<u64>().ok()))
                    .ok_or(ArgumentError::Unsupported)?,
            );
        } else if arg == "--retries" && retries.is_none() {
            retries = Some(
                args.next()
                    .and_then(|s| s.to_str().and_then(|s| s.parse::<u8>().ok()))
                    .ok_or(ArgumentError::Unsupported)?,
            );
        } else {
            return Err(ArgumentError::Unsupported);
        }
    }
    if !processes {
        return Err(ArgumentError::Unsupported);
    }
    let config = runtime::session::Config::new(
        consent,
        duration.ok_or(ArgumentError::Unsupported)?,
        rescan.unwrap_or(5),
        retries.unwrap_or(2),
    )?;
    Ok(Command::Monitor(MonitorOptions {
        config,
        format: if json {
            OutputFormat::Json
        } else {
            OutputFormat::Text
        },
    }))
}

fn parse_organizer(args: Vec<OsString>) -> Result<Command, ArgumentError> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return Ok(Command::Help);
    }
    let (mut database, mut new, mut port, mut listen) = (None, false, None, None);
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--database" && database.is_none() {
            database = Some(path(args.next())?);
        } else if arg == "--new" && !new {
            new = true;
        } else if arg == "--listen" && listen.is_none() {
            listen = Some(address(args.next())?);
        } else if arg == "--port" && port.is_none() {
            let number = args.next().and_then(|s| s.to_str()?.parse::<u16>().ok());
            port = Some(
                number
                    .filter(|number| *number > 0)
                    .ok_or(ArgumentError::Unsupported)?,
            );
        } else {
            return Err(ArgumentError::Unsupported);
        }
    }
    Ok(Command::Organizer(OrganizerOptions {
        database: database.ok_or(ArgumentError::Unsupported)?,
        new,
        port: port.unwrap_or(8470),
        listen,
    }))
}

fn path(value: Option<OsString>) -> Result<std::path::PathBuf, ArgumentError> {
    let value = value.filter(|value| !value.is_empty());
    Ok(value.ok_or(ArgumentError::Unsupported)?.into())
}

/// The folder after `--bin-root` or `--npm-prefix`.
fn root(
    option: &OsString,
    value: Option<OsString>,
) -> Result<inventory::InventoryRoot, ArgumentError> {
    Ok(inventory::InventoryRoot {
        path: path(value)?,
        kind: if option == "--bin-root" {
            inventory::RootKind::BinDirectory
        } else {
            inventory::RootKind::WindowsNpmPrefix
        },
    })
}

/// An IP address and port. Names are not looked up.
fn address(value: Option<OsString>) -> Result<std::net::SocketAddr, ArgumentError> {
    let address = value.and_then(|value| value.to_str()?.parse::<std::net::SocketAddr>().ok());
    address
        .filter(|address| address.port() > 0)
        .ok_or(ArgumentError::Unsupported)
}

/// One seat (`7`) or several (`1-40`). Only numbers, so that no name gets into the event.
fn seats(value: Option<OsString>) -> Result<std::ops::RangeInclusive<u16>, ArgumentError> {
    let value = value.and_then(|value| value.into_string().ok());
    let value = value.ok_or(ArgumentError::Unsupported)?;
    let (first, last) = value.split_once('-').unwrap_or((&value, &value));
    match (first.parse(), last.parse()) {
        (Ok(first), Ok(last)) if 1 <= first && first <= last && last <= 999 => Ok(first..=last),
        _ => Err(ArgumentError::Unsupported),
    }
}

fn parse_enroll(args: Vec<OsString>) -> Result<Command, ArgumentError> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return Ok(Command::Help);
    }
    let (mut database, mut new, mut to) = (None, false, None);
    let (mut places, mut out) = (None, None);
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--database" && database.is_none() {
            database = Some(path(args.next())?);
        } else if arg == "--new" && !new {
            new = true;
        } else if arg == "--address" && to.is_none() {
            to = Some(address(args.next())?);
        } else if arg == "--seats" && places.is_none() {
            places = Some(seats(args.next())?);
        } else if arg == "--out" && out.is_none() {
            out = Some(path(args.next())?);
        } else {
            return Err(ArgumentError::Unsupported);
        }
    }
    Ok(Command::Enroll(EnrollOptions {
        database: database.ok_or(ArgumentError::Unsupported)?,
        new,
        // A laptop cannot connect to "any address".
        address: to
            .filter(|address| !address.ip().is_unspecified())
            .ok_or(ArgumentError::Unsupported)?,
        seats: places,
        out: out.ok_or(ArgumentError::Unsupported)?,
    }))
}

fn parse_summary(args: Vec<OsString>) -> Result<Command, ArgumentError> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return Ok(Command::Help);
    }
    let (mut database, mut out) = (None, None);
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--database" && database.is_none() {
            database = Some(path(args.next())?);
        } else if arg == "--out" && out.is_none() {
            out = Some(path(args.next())?);
        } else {
            return Err(ArgumentError::Unsupported);
        }
    }
    Ok(Command::Summary {
        database: database.ok_or(ArgumentError::Unsupported)?,
        out: out.ok_or(ArgumentError::Unsupported)?,
    })
}

fn parse_join(args: Vec<OsString>) -> Result<Command, ArgumentError> {
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        return Ok(Command::Help);
    }
    let (mut file, mut log, mut seconds) = (None, None, None);
    let (mut consent, mut include_path, mut roots) = (false, false, Vec::new());
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--consent" && !consent {
            consent = true;
        } else if arg == "--include-path" && !include_path {
            include_path = true;
        } else if arg == "--bin-root" || arg == "--npm-prefix" {
            roots.push(root(&arg, args.next())?);
        } else if arg == "--file" && file.is_none() {
            file = Some(path(args.next())?);
        } else if arg == "--log" && log.is_none() {
            log = Some(path(args.next())?);
        } else if arg == "--duration-secs" && seconds.is_none() {
            let number = args.next().and_then(|s| s.to_str()?.parse::<u64>().ok());
            seconds = Some(
                number
                    .filter(|number| (1..=86_400).contains(number))
                    .ok_or(ArgumentError::Unsupported)?,
            );
        } else {
            return Err(ArgumentError::Unsupported);
        }
    }
    if !consent {
        return Err(ArgumentError::Unsupported);
    }
    Ok(Command::Join(JoinOptions {
        scan: ScanOptions {
            roots,
            include_path,
            processes: true,
            format: OutputFormat::Text,
            consent,
        },
        file: file.ok_or(ArgumentError::Unsupported)?,
        log,
        seconds: seconds.unwrap_or(8 * 3600),
    }))
}

/// Bounded argument parsing; raw input never enters error messages.
pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, ArgumentError> {
    let bounded: Vec<_> = args.into_iter().take(132).collect();
    if bounded.len() > 131 {
        return Err(ArgumentError::Unsupported);
    }
    let mut args = bounded.into_iter();
    let Some(first) = args.next() else {
        return Ok(Command::Start);
    };
    if first == "monitor" {
        return parse_monitor(args.collect());
    }
    if first == "organizer" {
        return parse_organizer(args.collect());
    }
    if first == "enroll" {
        return parse_enroll(args.collect());
    }
    if first == "summary" {
        return parse_summary(args.collect());
    }
    if first == "join" {
        return parse_join(args.collect());
    }
    if first == "inventory" || first == "processes" || first == "scan" {
        let rest: Vec<_> = args.collect();
        if rest.len() == 1 && (rest[0] == "--help" || rest[0] == "-h") {
            return Ok(Command::Help);
        }
        let mut args = rest.into_iter();
        let mut consent = false;
        let mut include_path = false;
        let mut processes = first == "processes";
        let mut format = OutputFormat::Text;
        let mut roots = vec![];
        while let Some(option) = args.next() {
            if option == "--consent" && !consent {
                consent = true;
            } else if option == "--json" && format == OutputFormat::Text {
                format = OutputFormat::Json;
            } else if option == "--processes" && first == "scan" && !processes {
                processes = true;
            } else if option == "--include-path" && first != "processes" && !include_path {
                include_path = true;
            } else if first != "processes" && (option == "--bin-root" || option == "--npm-prefix") {
                roots.push(root(&option, args.next())?);
            } else {
                return Err(ArgumentError::Unsupported);
            }
        }
        if !consent || (roots.is_empty() && !include_path && !processes) {
            return Err(ArgumentError::Unsupported);
        }
        return Ok(Command::Collect(ScanOptions {
            roots,
            include_path,
            processes,
            format,
            consent,
        }));
    }
    if args.next().is_some() {
        return Err(ArgumentError::Unsupported);
    }
    if first == "--help" || first == "-h" {
        Ok(Command::Help)
    } else if first == "--version" || first == "-V" {
        Ok(Command::Version)
    } else {
        Err(ArgumentError::Unsupported)
    }
}
