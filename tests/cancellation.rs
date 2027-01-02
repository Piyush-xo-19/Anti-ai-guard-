#![cfg(unix)]
//! This test has its own process. Never signal the test runner or shell.
use anti_ai_guard::cancellation::Session;
use std::sync::atomic::Ordering;

fn action(signal: libc::c_int) -> libc::sighandler_t {
    // SAFETY: a null new action queries the current handler without changing it.
    unsafe {
        let mut old = std::mem::MaybeUninit::uninit();
        assert_eq!(
            libc::sigaction(signal, std::ptr::null(), old.as_mut_ptr()),
            0
        );
        old.assume_init().sa_sigaction
    }
}

#[test]
fn unix_signals_cancel_cooperatively_and_restore_previous_actions() {
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        let before = action(signal);
        let first = Session::start();
        assert!(!first.flag().load(Ordering::Relaxed));
        // SAFETY: raise targets this test thread and its installed handler.
        assert_eq!(unsafe { libc::raise(signal) }, 0);
        assert!(first.flag().load(Ordering::Relaxed));
        let second = Session::start();
        drop(first);
        assert!(second.flag().load(Ordering::Relaxed));
        drop(second);
        assert_eq!(action(signal), before);
    }
}
