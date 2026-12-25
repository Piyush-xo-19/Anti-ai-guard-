#![cfg(windows)]
//! Temporary: does the corrected `traces` always show a trace that runs?
use anti_ai_guard::runtime::{etw::EtwSource, source::EventSource};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

static TRIES: AtomicUsize = AtomicUsize::new(0);

/// `logman` fails when any trace ends while it lists them, so this asks again.
fn traces() -> String {
    let list = || Command::new("logman").args(["query", "-ets"]).output();
    let count = || TRIES.fetch_add(1, Ordering::Relaxed);
    let mut lists = std::iter::repeat_with(|| (count(), list().unwrap()).1).take(20);
    let list = lists.find(|list| list.status.success());
    String::from_utf8_lossy(&list.expect("logman fails").stdout).into_owned()
}

#[test]
#[ignore]
fn probe() {
    let done = AtomicBool::new(false);
    let mut source = EtwSource::new(true).unwrap();
    source.start(Duration::from_secs(1)).unwrap();
    let (mut rounds, mut missing, mut most, mut left) = (0, 0, 0, 0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let logman = |args: &[&str]| drop(Command::new("logman").args(args).output());
            while !done.load(Ordering::Relaxed) {
                let provider = "Microsoft-Windows-Kernel-Process";
                logman(&["start", "guard-noise", "-p", provider, "-o", "noise.etl", "-ets"]);
                logman(&["stop", "guard-noise", "-ets"]);
            }
        });
        let end = Instant::now() + Duration::from_secs(60);
        while Instant::now() < end {
            let before = TRIES.load(Ordering::Relaxed);
            rounds += 1;
            missing += usize::from(!traces().contains("Anti-AI Guard"));
            most = most.max(TRIES.load(Ordering::Relaxed) - before);
            source.poll(Duration::ZERO).unwrap();
        }
        source.stop().unwrap();
        for _ in 0..50 {
            left += usize::from(traces().contains("Anti-AI Guard"));
        }
        done.store(true, Ordering::Relaxed);
    });
    let tries = TRIES.load(Ordering::Relaxed);
    let text = format!("{rounds} lists, trace missing {missing}, {tries} tries, most {most}, after the end {left} of 50");
    std::fs::write("probe.txt", text).unwrap();
}
