//! Holds the program to docs/privacy.md. What it keeps, sends and shows is checked at the
//! end of a real run, in `tests/end_to_end.rs`.
#![cfg(windows)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// A program names the Windows functions it uses. What is not named cannot be called.
#[test]
fn the_program_cannot_watch_a_person() {
    let program = fs::read(env!("CARGO_BIN_EXE_anti-ai-guard")).unwrap();
    let letters = program
        .iter()
        .map(|byte| char::from(byte.to_ascii_lowercase()));
    // It reads its own options with this one.
    let program = letters.collect::<String>().replace("getcommandline", "");
    assert!(program.contains("kernel32.dll"), "no names to look at");
    for name in [
        // Keys, the mouse, the clipboard, windows and their titles, and the screen.
        "user32.dll",
        "win32u.dll",
        "gdi32.dll",
        // The memory of other programs, and with it their command lines.
        "readprocessmemory",
        "ntreadvirtualmemory",
        "writeprocessmemory",
        "createremotethread",
        // What Windows calls that field in its process lists and events.
        "commandline",
    ] {
        let wide: String = name.chars().flat_map(|letter| [letter, '\0']).collect();
        assert!(
            !program.contains(name) && !program.contains(&wide),
            "{name}"
        );
    }
}

/// The names of the Windows functions that a source file declares or looks up, and in C
/// those that it calls.
fn add_functions(source: &str, c: bool, functions: &mut BTreeSet<String>) {
    // A looked up name can be on a later line than the call.
    for call in source.split("GetProcAddress(").skip(1) {
        let call = call.split(';').next().unwrap_or_default();
        functions.extend(call.split('"').nth(1).map(str::to_owned));
    }
    for call in source.split("look_up(").skip(1) {
        let name = call.trim_start().strip_prefix("c\"");
        functions.extend(
            name.and_then(|name| name.split('"').next())
                .map(str::to_owned),
        );
    }
    for line in source.lines() {
        // Rust's own names start with a small letter, unlike those of Windows. A
        // declaration can start with `pub` or `unsafe`.
        let declared = line.split_once("fn ").and_then(|(_, rest)| {
            let name = rest.split('(').next()?;
            name.starts_with(char::is_uppercase).then_some(name)
        });
        functions.extend(declared.map(str::to_owned));
        let before_brackets = line.split('(').rev().skip(1).filter(|_| c);
        functions.extend(before_brackets.filter_map(|text| {
            let name = text
                .rsplit(|letter: char| !letter.is_alphanumeric())
                .next()?;
            let called = name.starts_with(char::is_uppercase) && name.contains(char::is_lowercase);
            called.then(|| name.to_owned())
        }));
    }
}

#[test]
fn a_function_is_found_however_it_is_written() {
    let source = r#"
        fn Plain(a: u32);
        pub fn Shared(a: u32);
        pub(crate) unsafe fn Careful();
        let looked_up = GetProcAddress(
            module,
            c"LookedUp".as_ptr(),
        );
        fn look_up(function: &CStr, library: &str);
        let shorter = look_up(c"Shorter", "some.dll");
        let broken = crate::platform::look_up(
            c"Broken",
            "some.dll",
        );
    "#;
    let mut functions = BTreeSet::new();
    add_functions(source, false, &mut functions);
    let found: Vec<_> = functions.iter().map(String::as_str).collect();
    assert_eq!(
        found,
        ["Broken", "Careful", "LookedUp", "Plain", "Shared", "Shorter"]
    );
}

/// The list in the document was reviewed. A new function is added there after a look at
/// what it reads.
#[test]
fn every_windows_function_is_in_the_document() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let document = fs::read_to_string(root.join("docs/privacy.md")).unwrap();
    let mut functions = BTreeSet::new();
    let mut folders = vec![root.join("src")];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            // These are only in test builds.
            if path
                .file_stem()
                .is_some_and(|name| name == "lab" || name == "tests")
            {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            let source = source.split("\nmod tests {").next().unwrap();
            // Only tests start other programs. After a double-click, the program starts itself.
            let own = source.split("#[test]").next().unwrap();
            assert!(!own.contains("Command::new("), "{path:?}");
            assert_eq!(own.contains("ShellExecute"), path.ends_with("start.rs"));
            let c = path.extension().is_some_and(|name| name == "c");
            add_functions(source, c, &mut functions);
        }
    }
    assert!(functions.contains("OpenProcess") && functions.contains("TdhGetProperty"));
    functions.retain(|name| !document.contains(&format!("`{name}`")));
    assert!(
        functions.is_empty(),
        "not in docs/privacy.md: {functions:?}"
    );
}
