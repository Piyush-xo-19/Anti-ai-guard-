use anti_ai_guard::audit::AuditedSession;
use anti_ai_guard::connection::{Client, Join};
use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::runtime::{etw::EtwSource, session::Config, SourceError};
use anti_ai_guard::session::SessionStatus;
use anti_ai_guard::{connection, participant, scan, screen, watch};
use anti_ai_guard::{
    parse_args, Command, EnrollOptions, JoinOptions, OrganizerOptions, OutputFormat, HELP, VERSION,
};
use std::io::{self, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;
fn main() -> ExitCode {
    let (output, code) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Command::Help) => (HELP.to_owned(), 0),
        Ok(Command::Version) => (format!("anti-ai-guard {VERSION}\n"), 0),
        Ok(Command::Organizer(options)) => return organizer(options),
        Ok(Command::Enroll(options)) => return enroll(options),
        Ok(Command::Join(options)) => return join(options),
        Ok(Command::Monitor(options)) => {
            let cancellation = anti_ai_guard::cancellation::Session::start();
            let mut source = anti_ai_guard::runtime::source::WmiSource::new(true)
                .expect("monitor consent validated by parser");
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

fn database(path: &Path, new: bool) -> Option<Organizer> {
    let database = if new {
        Organizer::create(path)
    } else {
        Organizer::open(path)
    };
    database.ok()
}

/// Runs a participant's side of an event.
fn join(options: JoinOptions) -> ExitCode {
    let say = |line: &str| {
        let _ = writeln!(io::stdout(), "{line}");
    };
    let client = Join::read(&options.file).and_then(|join| {
        let client = Client::new(&join)?;
        Ok((join.session_id, client))
    });
    let Ok((id, client)) = client else {
        return fail("could not read the join file");
    };
    // The same log continues a session that stopped. It is told as a restart.
    let session = if options.log.exists() {
        watch::reopen(&options.log, &id)
    } else {
        AuditedSession::create(&options.log, &id).map(|session| (session, None))
    };
    let Ok((mut session, restarted)) = session else {
        return fail("could not use the session log, or it belongs to another session");
    };
    if let Some(alert) = restarted {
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
        EtwSource::new(true),
    ) else {
        return fail("could not set up monitoring");
    };
    let mut exchange = |message: &str| client.exchange(message);
    let mut tell = |line: &str| say(line);
    let link = participant::Link {
        exchange: &mut exchange,
        tell: &mut tell,
        every: Duration::from_secs(5),
    };
    let check = watch::preflight(&scan);
    let flag = cancellation.flag();
    let summary = participant::run(&mut session, check, &mut source, config, link, flag);
    if summary.last_error == Some(SourceError::AccessDenied) {
        say("Live monitoring needs administrator rights. Start this from an administrator terminal.");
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

/// Adds a participant and writes the file that their laptop needs.
fn enroll(options: EnrollOptions) -> ExitCode {
    let Some(mut database) = database(&options.database, options.new) else {
        return fail(NO_DATABASE);
    };
    match connection::enroll(&mut database, options.address, &options.out) {
        Ok(id) => {
            let _ = writeln!(
                io::stdout(),
                "Enrolled {id}. Give the join file to that participant only: whoever has it \
                 can report as them."
            );
            ExitCode::SUCCESS
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            fail("the join file exists already; choose another name")
        }
        Err(_) => fail("could not write the join file"),
    }
}

/// Serves the organizers' screen until the program is stopped.
fn organizer(options: OrganizerOptions) -> ExitCode {
    let Some(database) = database(&options.database, options.new) else {
        return fail(NO_DATABASE);
    };
    let Ok(listener) = TcpListener::bind(("127.0.0.1", options.port)) else {
        return fail("the port is in use; choose another with --port");
    };
    let Ok(laptops) = options.listen.map(TcpListener::bind).transpose() else {
        return fail("could not listen there; give this computer's address on the network");
    };
    let Ok(key) = screen::new_key() else {
        return fail("Windows gave no random numbers");
    };
    let address = format!("http://127.0.0.1:{}/?key={key}", options.port);
    let shown = writeln!(
        io::stdout(),
        "Organizer screen: {address}\nOnly this computer can open it. Press Ctrl+C to stop."
    );
    // Nobody could open it, and the database would stay in use.
    if shown.is_err() {
        return fail("could not show the address of the screen");
    }
    let database = Arc::new(Mutex::new(database));
    if let (Some(address), Some(laptops)) = (options.listen, laptops) {
        let shared = database.clone();
        std::thread::spawn(move || {
            if connection::serve(laptops, shared).is_err() {
                let _ = writeln!(io::stderr(), "error: no laptop can connect");
            }
        });
        let _ = writeln!(
            io::stdout(),
            "Laptops connect to {address}. If Windows asks, allow it on private networks only."
        );
    }
    match screen::serve(listener, database, key) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => fail("the screen stopped working"),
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
