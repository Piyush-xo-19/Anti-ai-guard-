use anti_ai_guard::organizer::Organizer;
use anti_ai_guard::screen;
use anti_ai_guard::{parse_args, Command, OrganizerOptions, OutputFormat, HELP, VERSION};
use std::io::{self, Write};
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
fn main() -> ExitCode {
    let (output, code) = match parse_args(std::env::args_os().skip(1)) {
        Ok(Command::Help) => (HELP.to_owned(), 0),
        Ok(Command::Version) => (format!("anti-ai-guard {VERSION}\n"), 0),
        Ok(Command::Organizer(options)) => return organizer(options),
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

/// Serves the organizers' screen until the program is stopped.
fn organizer(options: OrganizerOptions) -> ExitCode {
    let fail = |message: &str| {
        let _ = writeln!(io::stderr(), "error: {message}");
        ExitCode::from(2)
    };
    let database = if options.new {
        Organizer::create(&options.database)
    } else {
        Organizer::open(&options.database)
    };
    let Ok(database) = database else {
        return fail(
            "could not open the event database. --new starts one, and only one \
             organizer can use it at a time",
        );
    };
    let Ok(listener) = TcpListener::bind(("127.0.0.1", options.port)) else {
        return fail("the port is in use; choose another with --port");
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
    match screen::serve(listener, Arc::new(Mutex::new(database)), key) {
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
