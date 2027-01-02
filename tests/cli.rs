mod support;

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"))
        .args(args)
        .output()
        .expect("CLI executable must run")
}

#[test]
fn no_arguments_show_help_without_scanning() {
    let output = run(&[]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Usage: anti-ai-guard [OPTION]"));
    assert!(text.contains("Names alone require review."));
    assert!(text.contains("Help/version do not inspect installations, processes, or files"));
}

#[test]
fn help_aliases_have_the_same_successful_output() {
    let long = run(&["--help"]);
    let short = run(&["-h"]);
    assert!(long.status.success());
    assert!(short.status.success());
    assert!(long.stderr.is_empty());
    assert!(short.stderr.is_empty());
    assert_eq!(long.stdout, short.stdout);
    assert_eq!(long.stdout, run(&[]).stdout);
}

#[test]
fn version_matches_the_built_package() {
    for option in ["--version", "-V"] {
        let output = run(&[option]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            format!("anti-ai-guard {}", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn unknown_option_has_exit_code_two_and_stderr_only() {
    let output = run(&["--unknown"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr).unwrap().contains("--help"));
}

#[test]
fn scan_requires_explicit_consent_and_scope() {
    let output = run(&["scan"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn scan_rejects_missing_consent_empty_scope_and_ambiguous_options() {
    for args in [
        vec!["scan", "--consent"],
        vec!["scan", "--processes"],
        vec!["scan", "--consent", "--processes", "--json", "--json"],
        vec!["processes", "--consent", "--bin-root", "fake-private-token"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("fake-private-token"));
    }
}

#[test]
fn json_process_report_is_parseable_and_contains_no_raw_arguments() {
    let output = run(&["processes", "--consent", "--json"]);
    assert!(matches!(output.status.code(), Some(0 | 3)));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["schema_version"], 2);
    assert_eq!(value["eligibility"], "NotIssued");
    assert!(value.get("collectors").is_some());
    assert!(value.get("limitations").is_some());
}

#[test]
fn inventory_requires_consent_and_explicit_scope() {
    for args in [
        vec!["inventory"],
        vec!["inventory", "--consent"],
        vec!["inventory", "--bin-root", "C:\\fixture-secret"],
        vec!["inventory", "--consent", "--bin-root"],
        vec!["inventory", "--consent", "--bin-root", "relative"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture-secret"));
    }
}

#[test]
fn inventory_help_does_not_require_consent_or_inspect() {
    let expected = run(&["--help"]).stdout;
    for subcommand in ["inventory", "processes", "scan"] {
        for flag in ["--help", "-h"] {
            let output = run(&[subcommand, flag]);
            assert!(output.status.success());
            assert!(output.stderr.is_empty());
            assert_eq!(output.stdout, expected);
            let extra = run(&[subcommand, flag, "fake-private-extra"]);
            assert_eq!(extra.status.code(), Some(2));
            assert!(extra.stdout.is_empty());
            assert!(!String::from_utf8_lossy(&extra.stderr).contains("fake-private-extra"));
        }
    }
}

#[test]
fn processes_requires_consent_and_rejects_extra_scope_arguments() {
    for args in [
        vec!["processes"],
        vec!["processes", "--unknown"],
        vec!["processes", "--consent", "fake-private-argument"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&output.stderr).contains("fake-private-argument"));
    }
    assert!(run(&["processes", "--help"]).status.success());
}

#[test]
fn extra_arguments_are_rejected_even_after_help_or_version() {
    for args in [
        vec!["--help", "--unknown"],
        vec!["--version", "scan"],
        vec!["--help", "--version"],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn errors_do_not_echo_potentially_sensitive_arguments() {
    let secret = "fake-test-secret-do-not-log-7c63";
    let output = run(&[secret]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!String::from_utf8(output.stderr).unwrap().contains(secret));
}

#[test]
fn help_explains_required_scope_options() {
    let text = String::from_utf8(run(&["--help"]).stdout).unwrap();
    assert!(text
        .contains("Inventory requires at least one of --bin-root, --npm-prefix or --include-path"));
    assert!(text.contains("Scan requires at least one of those scope options or --processes"));
}

/// Nobody could open the screen, and the event's database would stay in use.
#[test]
fn the_organizer_command_ends_if_nobody_can_read_its_address() {
    let (_folder, path) = support::new_log();
    let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port().to_string();
    drop(free);
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut organizer = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"))
        .args(["organizer", "--new", "--port", &port, "--database"])
        .arg(&path)
        .stdout(writer)
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let ended = (0..200).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        organizer.try_wait().unwrap()
    });
    let _ = organizer.kill();
    assert_eq!(ended.and_then(|status| status.code()), Some(2));
    assert!(!path.exists(), "the next --new would find it in the way");
}

#[test]
fn the_organizer_screen_needs_a_database_and_never_starts_one_unasked() {
    for args in [
        vec!["organizer"],
        vec!["organizer", "--new"],
        vec!["organizer", "--database"],
        vec!["organizer", "--database", "event.db", "--port", "0"],
        vec![
            "organizer",
            "--database",
            "event.db",
            "--database",
            "other.db",
        ],
        vec!["organizer", "--database", "event.db", "--listen"],
    ] {
        assert_eq!(run(&args).status.code(), Some(2), "{args:?}");
    }
    let missing = concat!(env!("CARGO_TARGET_TMPDIR"), "/no-such-event.db");
    let output = run(&["organizer", "--database", missing]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(!std::path::Path::new(missing).exists());
}

#[test]
fn a_summary_needs_an_event_and_never_replaces_a_file() {
    let (_folder, log) = support::new_log();
    let [database, seats, page] = ["event.db", "seats", "event.html"].map(|name| {
        let path = log.with_file_name(name);
        path.to_str().unwrap().to_owned()
    });
    let summary = ["summary", "--database", &database, "--out", &page];
    // Each of these is refused for its options, and not because there is no event.
    let refused = run(&["no-such-command"]).stderr;
    for wrong in [&summary[..1], &summary[..3], &["summary", "--out", &page]] {
        assert_eq!(run(wrong).stderr, refused, "{wrong:?}");
    }
    for more in ["--new", "--database", "--out"] {
        let twice = [&summary[..], &[more, "other"]].concat();
        assert_eq!(run(&twice).stderr, refused, "{more}");
    }
    let missing = run(&summary);
    assert_eq!(missing.status.code(), Some(2));
    assert!(!std::path::Path::new(&database).exists() && !std::path::Path::new(&page).exists());
    let enroll = ["enroll", "--new", "--database", &database, "--seats", "7"];
    let address = ["--address", "127.0.0.1:8471", "--out", &seats];
    assert!(run(&[&enroll[..], &address].concat()).status.success());
    assert!(run(&summary).status.success());
    let written = std::fs::read_to_string(&page).unwrap();
    assert!(written.contains("Never reported: Seat 7 ") && written.ends_with("</html>"));
    // Whoever gets the page must not be able to report as someone, or to find the computer.
    let join = std::fs::read(std::path::Path::new(&seats).join("seat-007.json")).unwrap();
    let join: serde_json::Value = serde_json::from_slice(&join).unwrap();
    for (name, shown) in [
        ("session_id", true),
        ("token", false),
        ("address", false),
        ("certificate", false),
    ] {
        assert_eq!(
            written.contains(join[name].as_str().unwrap()),
            shown,
            "{name}"
        );
    }
    std::fs::write(&page, "other notes").unwrap();
    assert_eq!(run(&summary).status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&page).unwrap(), "other notes");
}

#[test]
fn enrolling_needs_an_address_that_a_laptop_can_reach() {
    let all = ["enroll", "--database", "event.db", "--out", "join.json"];
    for extra in [
        vec![],
        vec!["--address", "0.0.0.0:8471"],
        vec!["--address", "192.168.1.5"],
        vec!["--address", "192.168.1.5:0"],
        vec!["--address", "organizer.local:8471"],
        vec!["--address", "192.168.1.5:8471", "--listen"],
    ] {
        let args: Vec<_> = all.iter().copied().chain(extra).collect();
        refused_as_typed(&args);
    }
    refused_as_typed(&[
        "organizer",
        "--database",
        "event.db",
        "--listen",
        "everyone",
    ]);
}

/// Refused for what was typed, not for the database that is not there.
fn refused_as_typed(args: &[&str]) {
    let output = run(args);
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!error.contains("event database"), "{args:?}: {error}");
}

#[test]
fn opted_in_path_errors_are_specific_and_never_echo_entries() {
    let separator = if cfg!(windows) { ';' } else { ':' };
    let root = if cfg!(windows) {
        r"C:\fixture"
    } else {
        "/fixture"
    };
    for (value, message) in [
        (
            format!("{root}{separator}{separator}fake-secret-relative-entry"),
            "invalid entry 3",
        ),
        ("fake-secret-relative-entry".into(), "invalid entry 1"),
        (
            (0..33)
                .map(|i| format!("{root}{i}"))
                .collect::<Vec<_>>()
                .join(&separator.to_string()),
            "more than 32 distinct",
        ),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_anti-ai-guard"))
            .args(["scan", "--consent", "--include-path"])
            .env("PATH", value)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("PATH scope rejected"));
        assert!(error.contains(message), "{error}");
        assert!(!error.contains("fake-secret"));
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn opted_in_path_ignores_empty_segments_without_treating_them_as_current_directory() {
    use anti_ai_guard::{inventory_request, InventoryOptions};
    use std::ffi::OsStr;
    let separator = if cfg!(windows) { ';' } else { ':' };
    let root = if cfg!(windows) {
        r"C:\fixture"
    } else {
        "/fixture"
    };
    for value in [
        format!("{root}{separator}"),
        format!("{separator}{root}{separator}{separator}{root}{separator}"),
    ] {
        assert!(inventory_request(
            InventoryOptions {
                roots: vec![],
                include_path: true
            },
            Some(OsStr::new(&value))
        )
        .is_ok());
    }
    let empty_only = separator.to_string().repeat(3);
    assert!(inventory_request(
        InventoryOptions {
            roots: vec![],
            include_path: true
        },
        Some(OsStr::new(&empty_only))
    )
    .is_err());
}
