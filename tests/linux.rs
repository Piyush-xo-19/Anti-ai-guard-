#![cfg(target_os = "linux")]
//! The real program on a real Linux. Copies of this test program stand in for the tools.
//! Other accounts and containers need administrator rights, so this runs only on the
//! computers of CI.

use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A scan finds the stand-ins of every test, so there is one test at a time.
static TRIAL: Mutex<()> = Mutex::new(());

/// Waits like a tool until its input ends.
#[test]
#[ignore = "only started as a program by the tests below"]
fn stand_in() {
    std::io::stdout().write_all(b"READY\n").unwrap();
    let _ = std::io::stdin().read(&mut [0]);
}

/// A folder that every account can enter, with the program and a stand-in for each name.
struct Folder {
    path: PathBuf,
    _trial: MutexGuard<'static, ()>,
}

impl Folder {
    /// None on a computer where a test may not become administrator.
    fn new(stand_ins: &[&str]) -> Option<Self> {
        std::env::var_os("CI")?;
        let _trial = TRIAL.lock().unwrap_or_else(PoisonError::into_inner);
        let path = std::env::temp_dir().join(format!("guard-linux-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_anti-ai-guard"), path.join("guard")).unwrap();
        for name in stand_ins {
            fs::copy(std::env::current_exe().unwrap(), path.join(name)).unwrap();
        }
        Some(Self { path, _trial })
    }

    fn shell(&self, line: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", line]).current_dir(&self.path);
        command
    }

    fn start(&self, stand_in: &str) -> StandIn {
        let line = format!("{stand_in} --ignored --exact stand_in --nocapture");
        let mut command = self.shell(&line);
        let command = command.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let mut said = String::new();
        while !said.ends_with("READY\n") {
            said.clear();
            assert_ne!(output.read_line(&mut said).unwrap(), 0, "{line}");
        }
        StandIn { child, output }
    }

    /// What the program reports about running programs, and with which commands around it.
    fn scan(&self, around: &str) -> Value {
        let line = format!("{around} ./guard processes --consent --json");
        let output = self.shell(&line).output().unwrap();
        serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{line}: {output:?}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct StandIn {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Drop for StandIn {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.output.read_to_end(&mut vec![]);
        let _ = self.child.wait();
    }
}

fn tools(report: &Value) -> BTreeSet<&str> {
    let findings = report["findings"].as_array().unwrap().iter();
    findings.map(|f| f["tool_id"].as_str().unwrap()).collect()
}

/// Ollama has an account of its own, and many people run it in Docker.
#[test]
fn programs_of_another_account_and_in_a_container_are_found() {
    let Some(folder) = Folder::new(&["claude", "ollama"]) else {
        return;
    };
    // An image of files that are here already, so nothing is downloaded.
    let image = "tar -chf - ollama $(ldd ollama | grep -o '/lib[^ ]*') \
        | sudo docker import - guard-stand-in";
    assert!(folder.shell(image).status().unwrap().success());
    let _running = [
        folder.start("sudo -u nobody ./claude"),
        folder.start("sudo docker run --rm -i guard-stand-in /ollama"),
    ];
    // Without the rights, it has the names, but it cannot tell which files the programs are.
    for (around, mode, state, gaps) in [
        ("sudo", "ElevatedDiagnostic", "Inspected", json!([])),
        ("", "StandardUser", "Partial", json!(["AccessDenied"])),
    ] {
        let report = folder.scan(around);
        assert_eq!(report["platform"]["os"], "Linux");
        assert_eq!(report["platform"]["inspection_mode"], mode);
        assert_eq!(tools(&report), ["claude-code", "ollama"].into());
        let collector = &report["collectors"][0];
        assert_eq!(collector["state"], state, "{report}");
        assert_eq!(collector["gaps"], gaps, "{report}");
    }
}

#[test]
fn where_programs_are_hidden_it_does_not_say_that_it_saw_all() {
    let Some(folder) = Folder::new(&[]) else {
        return;
    };
    let container = "sudo unshare --pid --fork --mount-proc";
    let wsl = "sudo unshare --mount sh -c 'echo 6.6.87.2-microsoft-standard-WSL2 > wsl && \
        mount --bind wsl /proc/sys/kernel/osrelease && \"$@\"' sh";
    let hidden = "sudo unshare --mount sh -c \
        'mount -t proc -o hidepid=2 proc /proc && sudo -u nobody \"$@\"' sh";
    for (around, gap) in [
        (container, "Unsupported"),
        (wsl, "Unsupported"),
        (hidden, "AccessDenied"),
    ] {
        let report = folder.scan(around);
        let collector = &report["collectors"][0];
        assert_eq!(collector["state"], "Unavailable", "{around}: {report}");
        assert_eq!(collector["gaps"], json!([gap]), "{around}");
    }
}

#[test]
fn it_opens_exactly_the_files_that_the_privacy_page_names() {
    let Some(folder) = Folder::new(&["claude"]) else {
        return;
    };
    let _running = folder.start("./claude");
    let report = folder.scan("sudo strace --follow-forks --trace=%file --output=opened");
    assert_eq!(tools(&report), ["claude-code"].into());
    let opened = fs::read_to_string(folder.path.join("opened")).unwrap();
    let opened: BTreeSet<String> = opened
        .lines()
        .filter_map(|line| line.split('"').nth(1))
        // Itself, a file that is open already, and the libraries that every program needs.
        .filter(|path| path.starts_with('/') && !path.contains(".so"))
        .map(|path| {
            let number = |part| match str::parse::<u32>(part) {
                Ok(_) => "N",
                Err(_) => part,
            };
            path.split('/').map(number).collect::<Vec<_>>().join("/")
        })
        .collect();
    let page = include_str!("../docs/privacy.md");
    let (_, listed) = page.split_once("## What the scan reads on Linux").unwrap();
    let words = listed.split('`').map(String::from);
    let listed: BTreeSet<String> = words.filter(|word| word.starts_with('/')).collect();
    assert_eq!(opened, listed);
}
