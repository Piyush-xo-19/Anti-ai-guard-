//! Scope validation uses synthetic paths only; no filesystem or process access.
use anti_ai_guard::{inventory_request, parse_args, ArgumentError, Command, InventoryOptions};
use std::ffi::OsString;

fn root(index: usize) -> String {
    if cfg!(windows) {
        format!(r"C:\synthetic-scope-{index}")
    } else {
        format!("/synthetic-scope-{index}")
    }
}

fn options(roots: impl IntoIterator<Item = (String, &'static str)>) -> anti_ai_guard::ScanOptions {
    let mut args = vec![OsString::from("scan"), OsString::from("--consent")];
    for (path, selector) in roots {
        args.extend([selector.into(), path.into()]);
    }
    let Command::Collect(options) = parse_args(args).unwrap() else {
        panic!("expected collection options")
    };
    options
}

fn request(
    options: anti_ai_guard::ScanOptions,
) -> Result<anti_ai_guard::inventory::InventoryRequest, ArgumentError> {
    inventory_request(
        InventoryOptions {
            roots: options.roots,
            include_path: options.include_path,
        },
        None,
    )
}

/// The guides are for people who cannot find out why a command does not work.
#[test]
fn every_command_in_the_guides_is_accepted() {
    let guides = concat!(
        include_str!("../docs/guide-organizer.md"),
        include_str!("../docs/guide-participant.md"),
        include_str!("../README.md")
    );
    // The one command inside a sentence of the README.
    let inline = r#"inventory --consent --npm-prefix "C:\approved\npm-prefix""#;
    assert!(guides.contains(&format!("`anti-ai-guard.exe {inline}`")));
    let inline = format!(r".\anti-ai-guard.exe {}", inline.replace('"', ""));
    let mut commands = 0;
    for line in guides.lines().chain([inline.as_str()]) {
        // The README also starts a copy of the program under the name of an AI tool.
        let line = line.trim();
        let program = [r".\anti-ai-guard.exe ", r".\ollama.exe "];
        let Some(command) = program.iter().find_map(|name| line.strip_prefix(name)) else {
            continue;
        };
        let parsed = parse_args(command.split_whitespace().map(OsString::from));
        assert!(!matches!(parsed, Err(_) | Ok(Command::Help)), "{command}");
        commands += 1;
    }
    assert_eq!(commands, 9);
}

/// The guide's command and the double-click do the same.
#[test]
fn a_double_click_joins_with_the_file_beside_the_program() {
    let typed = "join --consent --include-path --file seat-012.json";
    let mut guide = include_str!("../docs/guide-participant.md").lines();
    assert!(guide.any(|line| line.trim() == format!(r".\anti-ai-guard.exe {typed}")));
    let opened = anti_ai_guard::start::options("seat-012.json".as_ref());
    assert!(opened.iter().eq(typed.split(' ')));
    assert!(matches!(parse_args(opened), Ok(Command::Join(_))));
    assert_eq!(parse_args([]), Ok(Command::Start));
}

#[test]
fn a_seat_is_a_number_and_never_a_name() {
    let enroll = |seats: &str| {
        let event = ["enroll", "--database", "event.db", "--address"];
        let room = ["192.168.1.5:8471", "--out", "seats", "--seats", seats];
        parse_args(event.into_iter().chain(room).map(OsString::from))
    };
    for (typed, expected) in [("7", 7..=7), ("1-40", 1..=40), ("101-999", 101..=999)] {
        let Ok(Command::Enroll(options)) = enroll(typed) else {
            panic!("{typed} is refused")
        };
        assert_eq!(options.seats, Some(expected));
    }
    for typed in [
        "", "0", "0-5", "40-1", "1-1000", "-5", "5-", "1-2-3", "1,2", "A12", "Asha",
    ] {
        assert!(enroll(typed).is_err(), "{typed}");
    }
}

#[test]
fn cli_duplicates_are_deduplicated_before_unique_scope_limit() {
    let duplicates = (0..33).map(|_| (root(0), "--bin-root"));
    assert!(request(options(duplicates)).is_ok());
    assert!(request(options((0..32).map(|i| (root(i), "--bin-root")))).is_ok());
    assert!(matches!(
        request(options((0..33).map(|i| (root(i), "--bin-root")))),
        Err(ArgumentError::Unsupported)
    ));
    // Different selectors on the same path consume independent scope slots.
    let mixed = (0..17).flat_map(|i| [(root(i), "--bin-root"), (root(i), "--npm-prefix")]);
    assert!(matches!(
        request(options(mixed)),
        Err(ArgumentError::Unsupported)
    ));
}

/// Installed tools are only information for the organizers, so no PATH keeps anyone out.
#[test]
fn joining_searches_the_folders_of_path_that_it_can() {
    use anti_ai_guard::inventory::{InventoryRoot, RootKind};
    // What a folder of PATH is, and the flag for it.
    let (flag, kind) = if cfg!(windows) {
        ("--npm-prefix", RootKind::NpmPrefix)
    } else {
        ("--bin-root", RootKind::BinDirectory)
    };
    let odd = [root(40), root(0), "not-absolute".into(), String::new()];
    let folders = (1..=40).map(root).chain(odd);
    let path = std::env::join_paths(folders).unwrap();
    // A flag given again and again takes the room of one folder.
    let given = || options((0..32).map(|_| (root(0), flag)));
    let mut joining = given();
    joining.include_path = true;
    let usable = joining.with_usable_path(Some(&path));
    // The last ones, each once, up to the limit of 32.
    let expected = [0].into_iter().chain((10..=40).rev());
    let expected = expected.map(|index| InventoryRoot {
        path: root(index).into(),
        kind,
    });
    assert_eq!(usable.roots, expected.collect::<Vec<_>>());
    assert!(request(usable).is_ok());
    // PATH counts only if the option was given.
    assert_eq!(given().with_usable_path(Some(&path)), given());
}

#[test]
fn removing_raw_root_limit_preserves_bounded_argument_input() {
    let mut args: Vec<OsString> = vec!["scan".into(), "--consent".into(), "--json".into()];
    for _ in 0..64 {
        args.extend(["--bin-root".into(), root(0).into()]);
    }
    assert_eq!(args.len(), 131);
    let Command::Collect(parsed) = parse_args(args.clone()).unwrap() else {
        panic!("expected collection")
    };
    assert!(request(parsed).is_ok());
    args.push("--processes".into());
    assert!(matches!(parse_args(args), Err(ArgumentError::Unsupported)));
}

#[test]
fn combined_path_limit_error_explains_combined_scope_without_echoing_paths() {
    let roots = options((0..32).map(|i| (root(i), "--bin-root"))).roots;
    let path = OsString::from(root(32));
    let error = inventory_request(
        InventoryOptions {
            roots,
            include_path: true,
        },
        Some(&path),
    )
    .unwrap_err();
    assert_eq!(error, ArgumentError::TooManyPathRoots);
    let message = error.to_string();
    assert!(message.contains("combined explicit roots and PATH"));
    assert!(!message.contains("use explicit roots"));
    assert!(!message.contains("synthetic-scope"));
}
