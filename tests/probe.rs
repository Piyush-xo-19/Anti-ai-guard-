#![cfg(windows)]
//! Temporary: how often does `logman` fail to show a trace that runs?
use anti_ai_guard::runtime::{etw::EtwSource, source::EventSource};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn logman(args: &[&str]) -> Output {
    Command::new("logman").args(args).output().unwrap()
}

#[test]
#[ignore]
fn probe() {
    let noise = std::env::var_os("NOISE").is_some();
    let done = AtomicBool::new(false);
    let mut source = EtwSource::new(true).unwrap();
    source.start(Duration::from_secs(1)).unwrap();
    let end = Instant::now() + Duration::from_secs(15 * 60);
    let (mut rounds, mut lists, mut names, mut dead) = (0, 0, 0, 0);
    let mut bad = Vec::new();
    std::thread::scope(|scope| {
        if noise {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let provider = "Microsoft-Windows-Kernel-Process";
                    logman(&[
                        "start",
                        "guard-noise",
                        "-p",
                        provider,
                        "-o",
                        "noise.etl",
                        "-ets",
                    ]);
                    logman(&["stop", "guard-noise", "-ets"]);
                }
            });
        }
        while Instant::now() < end {
            rounds += 1;
            let list = logman(&["query", "-ets"]);
            let named = logman(&["query", "Anti-AI Guard", "-ets"]);
            let alive = source.poll(Duration::ZERO);
            dead += u32::from(alive.is_err());
            let text = String::from_utf8_lossy(&list.stdout).into_owned();
            if !text.contains("Anti-AI Guard") {
                lists += 1;
                let words: Vec<_> = text.split_whitespace().collect();
                let end = words.join(" ");
                let end: String = end
                    .chars()
                    .rev()
                    .take(150)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                bad.push(format!(
                    "list code {:?}, {} chars, alive {}, ends {end}",
                    list.status.code(),
                    text.len(),
                    alive.is_ok()
                ));
            }
            if !named.status.success() {
                names += 1;
                bad.push(format!(
                    "named code {:?}, alive {}",
                    named.status.code(),
                    alive.is_ok()
                ));
            }
        }
        done.store(true, Ordering::Relaxed);
    });
    bad.truncate(6);
    let head =
        format!("{rounds} rounds, list failed {lists}, by name failed {names}, trace gone {dead}");
    std::fs::write("probe.txt", format!("{head}\n{}", bad.join("\n"))).unwrap();
}
