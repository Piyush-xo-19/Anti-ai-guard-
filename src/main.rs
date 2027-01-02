use anti_ai_guard::alert::show_in_front;
use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::connection::{Client, Join};
use anti_ai_guard::model::InspectionMode;
use anti_ai_guard::organizer::{now_ms, Organizer};
use anti_ai_guard::runtime::{session::Config, LiveSource, SourceError};
use anti_ai_guard::session::SessionStatus;
use anti_ai_guard::{cancellation, connection, participant, platform, scan, screen, start, watch};
use anti_ai_guard::{
    parse_args, Command, EnrollOptions, JoinOptions, OrganizerOptions, OutputFormat, HELP, VERSION,
};
use std::fs::{self, File};
use std::io::{self, IsTerminal, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;
fn main() -> ExitCode {
    let (output, code) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Command::Start) => match start() {
            Some(code) => return code,
            None => (HELP.to_owned(), 0),
        },
        Ok(Command::Help) => (HELP.to_owned(), 0),
        Ok(Command::Version) => (format!("anti-ai-guard {VERSION}\n"), 0),
        Ok(Command::Organizer(options)) => return organizer(options),
        Ok(Command::Enroll(options)) => return enroll(options),
        Ok(Command::Join(options)) => return keep_window(join(options)),
        Ok(Command::Summary { database, out }) => return summary(&database, out),
        Ok(Command::Monitor(options)) => {
            let cancellation = anti_ai_guard::cancellation::Session::start();
            let mut source = LiveSource::new(true).expect("monitor consent validated by parser");
            let mut clock = anti_ai_guard::runtime::session::RealtimeClock::default();
            let result = anti_ai_guard::runtime::session::run_with(
                options.config,
                &mut source,
                &mut clock,
                cancellation.flag(),
            );
            let public = anti_ai_guard::runtime::report::project(&result);
            (
                match options.format {
                    OutputFormat::Text => public.text(),
                    OutputFormat::Json => public.json(),
                },
                public.exit_code(),
            )
        }
        Ok(Command::Collect(options)) => {
            let format = options.format;
            let path = if options.include_path {
                std::env::var_os("PATH")
            } else {
                None
            };
            let cancellation = anti_ai_guard::cancellation::Session::start();
            let result =
                match anti_ai_guard::scan::run(options, path.as_deref(), cancellation.flag()) {
                    Ok(result) => result,
                    Err(error) => {
                        let _ = writeln!(io::stderr(), "error: {error}");
                        return ExitCode::from(2);
                    }
                };
            let public = anti_ai_guard::report::project(&result);
            (
                match format {
                    OutputFormat::Text => public.text(),
                    OutputFormat::Json => public.json(),
                },
                public.exit_code(),
            )
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "error: {error}");
            return ExitCode::from(2);
        }
    };
    let exit = write_output(&output, code, io::stdout().lock());
    if exit == 1 {
        let _ = writeln!(io::stderr(), "error: unable to write diagnostic output");
    }
    ExitCode::from(exit)
}

fn fail(message: &str) -> ExitCode {
    let _ = writeln!(io::stderr(), "error: {message}");
    ExitCode::from(2)
}

const NO_DATABASE: &str = "could not open the event database. --new starts one, only one \
                           program can use it at a time, and one made by another version of \
                           this program cannot be opened";

/// What this run made. It goes away again unless the whole run worked: a second try would
/// find it in the way.
#[derive(Default)]
struct Made(Vec<PathBuf>);

impl Drop for Made {
    fn drop(&mut self) {
        // A folder was made before the files in it.
        for path in self.0.iter().rev() {
            let _ = fs::remove_file(path).or_else(|_| fs::remove_dir(path));
        }
    }
}

/// `made` must be older than the database, which has to be closed before it can go.
fn database(path: &Path, new: bool, made: &mut Made) -> Option<Organizer> {
    if !new {
        return Organizer::open(path).ok();
    }
    // Nothing that was there before may go away later, or be a join file of this run.
    File::create_new(path).ok()?;
    made.0.push(path.to_owned());
    Organizer::create(path).ok()
}

fn say(line: &str) {
    let _ = writeln!(io::stdout(), "{line}");
}

/// If the window would close with the program, its last lines have to be read first.
fn keep_window(code: ExitCode) -> ExitCode {
    if start::own_window() {
        say("Press Enter to close this window.");
        let enter = std::thread::spawn(start::wait_for_enter);
        // Someone can also close it with the mouse, now or already during the event.
        while !enter.is_finished() && !cancellation::window_closes() {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    code
}

/// What a double-click on the program does, and on Linux its name after `sudo`. Before the yes,
/// it looks only at the names of the files beside it. None if there is nothing to start, and
/// someone only typed the program's name.
fn start() -> Option<ExitCode> {
    let done = |message: &str| Some(keep_window(fail(message)));
    let Ok(program) = std::env::current_exe() else {
        return done("could not find the folder of this program");
    };
    let files = program.parent().map(start::join_files);
    let Some(Ok(files)) = files else {
        return done("could not look into the folder of this program");
    };
    let file = match &files[..] {
        [file] => file,
        [] if !start::own_window() && !platform::with_sudo() => return None,
        [] => return done(NO_FILE),
        _ => return done(SEVERAL_FILES),
    };
    // Windows asks for the rights after the yes.
    if !cfg!(windows) && !platform::with_sudo() {
        return done(NO_RIGHTS);
    }
    say(CONSENT);
    if !start::agrees(io::stdin().lock()) {
        say("You did not agree, so nothing was read or sent.");
        return Some(keep_window(ExitCode::SUCCESS));
    }
    if Join::read(file).is_err() {
        return done("could not read the file from the organizers");
    }
    let options = start::options(file);
    if platform::current().inspection_mode == InspectionMode::ElevatedDiagnostic {
        return match parse_args(options) {
            Ok(Command::Join(options)) => Some(keep_window(join(options))),
            _ => done("could not use the options"),
        };
    }
    say("Windows now asks whether to allow this program. Choose Yes. It goes on in a new window.");
    if start::with_full_rights(&program, &options) {
        return Some(ExitCode::SUCCESS);
    }
    done(
        "without administrator rights, Windows does not tell this program which programs start, \
         so it did nothing. Open it again and choose Yes",
    )
}

const NO_FILE: &str = "your file from the organizers, such as seat-012.json, is not here. \
    Put it into the folder of this program and open the program again. If the program is still \
    in a zip file, choose \"Extract all\" first";
const SEVERAL_FILES: &str = "there are several files from the organizers beside this program. \
    Leave only yours there, and open the program again";
/// Without the PATH, `sudo` would look only into the administrator's folders for tools.
const NO_RIGHTS: &str = "without administrator rights, this program cannot see every program \
    that starts, so it did nothing. Start it so: sudo env \"PATH=$PATH\" ./anti-ai-guard";
/// docs/privacy.md in short.
const CONSENT: &str = "\
AI help is not allowed in this competition. If you agree, this program tells the organizers
when an AI tool runs on this laptop.

It reads    which programs run, in every account of this laptop, and whether Codex, Claude
            Code or OpenCode is installed. Everything about other programs is dropped at once.
It keeps    a record beside this program: which AI tool it found and when, and whether
            monitoring worked.
It sends    that record to the organizers, encrypted. For them you are the seat in the name
            of your file. Your own name is not in it.
It never    reads what you type elsewhere, your screen, your documents or your browser. It
            closes and changes nothing.

More: https://github.com/Piyush-xo-19/Anti-ai-guard-/blob/main/docs/privacy.md

Close AI tools first. You can stop at any time with Ctrl+C.
Type yes and press Enter if you agree:";

/// Runs a participant's side of an event.
fn join(options: JoinOptions) -> ExitCode {
    let client = Join::read(&options.file).and_then(|join| {
        let client = Client::new(&join)?;
        Ok((join.session_id, client))
    });
    let Ok((id, client)) = client else {
        return fail("could not read the join file");
    };
    // A new join file for the same seat is another session, and so gets another log.
    let beside = || options.file.with_file_name(format!("{id}.db"));
    let log = options.log.clone().unwrap_or_else(beside);
    // The same log continues a session that stopped. It is told as a restart.
    let session = if log.exists() {
        watch::reopen(&log, &id)
    } else {
        AuditedSession::create(&log, &id).map(|session| (session, None))
    };
    let Ok((mut session, restarted)) = session else {
        return fail(
            "could not use the session log. It is open in another window, or it belongs to \
             another session",
        );
    };
    // Whoever reads the lines from a file or a pipe, such as a test, gets no window.
    let mut in_front = |alert: &str| {
        if io::stdout().is_terminal() {
            show_in_front(alert);
        }
    };
    if let Some(alert) = restarted {
        in_front(&alert);
        say(&alert);
    }
    use SessionStatus::{Suspended, UnderReview};
    if matches!(session.session().status(), Suspended | UnderReview) {
        say("Your session is still flagged. Wait for an organizer.");
    }
    say(&format!(
        "Session {id}. Checking this laptop, then monitoring. Press Ctrl+C to stop."
    ));
    let cancellation = anti_ai_guard::cancellation::Session::start();
    let path = options.scan.include_path.then(|| std::env::var_os("PATH"));
    let scan = options.scan.with_usable_path(path.flatten().as_deref());
    let scan = match scan::run(scan, None, cancellation.flag()) {
        Ok(scan) => scan,
        Err(error) => return fail(&error.to_string()),
    };
    let (Ok(config), Ok(mut source)) = (
        Config::for_event(true, options.seconds),
        LiveSource::new(true),
    ) else {
        return fail("could not set up monitoring");
    };
    let mut exchange = |message: &str| client.exchange(message);
    let link = participant::Link {
        exchange: &mut exchange,
        tell: &mut say,
        alert: &mut in_front,
        every: Duration::from_secs(5),
    };
    let check = watch::preflight(&scan);
    let flag = cancellation.flag();
    let summary = participant::run(&mut session, check, &mut source, config, link, flag);
    if summary.last_error == Some(SourceError::AccessDenied) {
        let how = if cfg!(windows) {
            "from an administrator terminal"
        } else {
            "with sudo"
        };
        say(&format!(
            "Live monitoring needs administrator rights. Start this {how}."
        ));
    }
    say("Monitoring has ended.");
    // As for `monitor`, a watch with a gap is not a complete one. Ctrl+C is no gap.
    // Neither is a record complete of which a change could not be saved.
    if summary.unavailable || summary.historical_gap || session.failed() {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    }
}

/// Creates the join files, still empty: one for each seat, or a single one.
fn join_files(options: &EnrollOptions, made: &mut Made) -> io::Result<Vec<(Option<u16>, File)>> {
    let mut create = |seat, path: PathBuf| {
        let file = File::create_new(&path)?;
        made.0.push(path);
        Ok((seat, file))
    };
    let Some(seats) = options.seats.clone() else {
        return Ok(vec![create(None, options.out.clone())?]);
    };
    let name = |seat| options.out.join(format!("seat-{seat:03}.json"));
    seats.map(|seat| create(Some(seat), name(seat))).collect()
}

/// Adds participants and writes the files that their laptops need.
fn enroll(options: EnrollOptions) -> ExitCode {
    let mut made = Made::default();
    if options.seats.is_some() && fs::create_dir(&options.out).is_ok() {
        made.0.push(options.out.clone());
    }
    // The files come first: a name that is taken is the likeliest mistake.
    let files = match join_files(&options, &mut made) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return fail(
                "a join file with this name exists already; choose another name or folder",
            );
        }
        Err(_) => return fail("could not write the join file"),
    };
    let Some(mut database) = database(&options.database, options.new, &mut made) else {
        return fail(NO_DATABASE);
    };
    let Ok(ids) = connection::enroll(&mut database, options.address, files) else {
        return fail("could not write the event database or a join file");
    };
    made.0.clear();
    let who = match &options.seats {
        Some(seats) if ids.len() > 1 => format!("seats {} to {}", seats.start(), seats.end()),
        Some(seats) => format!("seat {}", seats.start()),
        None => ids.concat(),
    };
    let _ = writeln!(
        io::stdout(),
        "Enrolled {who}. Give each join file to its participant only: whoever has it can \
         report as them."
    );
    ExitCode::SUCCESS
}

/// Writes the page about an event that is over.
fn summary(database: &Path, out: PathBuf) -> ExitCode {
    let page = Organizer::read(database).and_then(|event| screen::summary(&event));
    let Ok(page) = page else {
        return fail(
            "could not read the event database. Stop the organizer's program first. One made by \
             another version of this program cannot be read",
        );
    };
    let mut made = Made::default();
    let written = File::create_new(&out).and_then(|mut file| {
        made.0.push(out);
        file.write_all(page.as_bytes())
    });
    if written.is_err() {
        return fail("could not write the page. It never replaces a file; choose another name");
    }
    made.0.clear();
    say("The page is written. Open it in a browser. Only organizers should read it.");
    ExitCode::SUCCESS
}

/// Serves the organizers' screen until the program is stopped.
fn organizer(options: OrganizerOptions) -> ExitCode {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", options.port)) else {
        return fail("the port is in use; choose another with --port");
    };
    let Ok(laptops) = options.listen.map(TcpListener::bind).transpose() else {
        return fail("could not listen there; give this computer's address on the network");
    };
    let Ok(key) = screen::new_key() else {
        return fail("this computer gave no random numbers");
    };
    let mut made = Made::default();
    let Some(database) = database(&options.database, options.new, &mut made) else {
        return fail(NO_DATABASE);
    };
    let address = format!("http://127.0.0.1:{}/?key={key}", options.port);
    let shown = writeln!(
        io::stdout(),
        "Organizer screen: {address}\nOnly this computer can open it. New alerts also appear \
         here, with a sound. Press Ctrl+C to stop."
    );
    // Nobody could open it, and the database would stay in use.
    if shown.is_err() {
        return fail("could not show the address of the screen");
    }
    made.0.clear();
    let database = Arc::new(Mutex::new(database));
    if let (Some(address), Some(laptops)) = (options.listen, laptops) {
        let shared = database.clone();
        std::thread::spawn(move || {
            if connection::serve(laptops, shared).is_err() {
                let _ = writeln!(io::stderr(), "error: no laptop can connect");
            }
        });
        let asks = if cfg!(windows) {
            " If Windows asks, allow it on private networks only."
        } else {
            ""
        };
        say(&format!("Laptops connect to {address}.{asks}"));
    }
    let shared = database.clone();
    std::thread::spawn(move || ring(&shared));
    match screen::serve(listener, database, key) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => fail("the screen stopped working"),
    }
}

/// Says in the organizers' terminal, with a sound, which laptop needs someone and why.
fn ring(database: &Mutex<Organizer>) {
    let mut told = Vec::new();
    loop {
        let news = match database.lock() {
            Ok(organizer) => screen::news(&organizer, now_ms(), &mut told),
            // Another thread failed while it had the event's file. The page shows an error now.
            Err(_) => return,
        };
        // What could not be read now is told in the next round.
        let lines = news.unwrap_or_default();
        if !lines.is_empty() {
            // One bell for all of them.
            let _ = writeln!(io::stdout(), "{}\x07", lines.join("\n"));
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn write_output(output: &str, report_code: u8, mut writer: impl Write) -> u8 {
    match writer.write_all(output.as_bytes()) {
        Ok(()) => report_code,
        Err(_) => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct BrokenPipe;
    impl Write for BrokenPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn closed_consumer_is_output_failure_for_complete_and_incomplete_reports() {
        for report_code in [0, 3] {
            assert_eq!(write_output("diagnostic", report_code, BrokenPipe), 1);
            assert_eq!(
                write_output("diagnostic", report_code, Vec::new()),
                report_code
            );
        }
    }
}
