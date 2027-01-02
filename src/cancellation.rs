//! Best-effort CLI cancellation. Signal handlers perform no I/O.
use std::sync::atomic::{AtomicBool, Ordering};
static CANCELLED: AtomicBool = AtomicBool::new(false);
static WINDOW_CLOSES: AtomicBool = AtomicBool::new(false);

/// Whether the program ends because its window is closed or Windows shuts down.
pub fn window_closes() -> bool {
    WINDOW_CLOSES.load(Ordering::Relaxed)
}

pub struct Session {
    #[cfg(windows)]
    installed: bool,
    #[cfg(unix)]
    _signals: unix::Signals,
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::sync::Mutex;

    /// Ctrl+C, a request to end, and a terminal that was closed.
    const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];
    static ACTIVE: Mutex<Handlers> = Mutex::new(Handlers {
        users: 0,
        saved: [None; SIGNALS.len()],
    });

    extern "C" fn cancel(_: libc::c_int) {
        CANCELLED.store(true, Ordering::Relaxed);
    }

    struct Handlers {
        users: usize,
        saved: [Option<libc::sigaction>; SIGNALS.len()],
    }
    pub(super) struct Signals;

    impl Signals {
        pub(super) fn acquire() -> Self {
            let mut active = ACTIVE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            active.users += 1;
            if active.users > 1 {
                return Self;
            }
            CANCELLED.store(false, Ordering::Relaxed);
            active.saved = SIGNALS.map(|signal| {
                // SAFETY: initialize the signal set and specify a one-argument
                // C callback with static lifetime. Read old only on success.
                unsafe {
                    let mut action = std::mem::zeroed::<libc::sigaction>();
                    action.sa_sigaction = cancel as *const () as libc::sighandler_t;
                    action.sa_flags = libc::SA_RESTART;
                    let mut old = std::mem::MaybeUninit::uninit();
                    if libc::sigemptyset(&mut action.sa_mask) == 0
                        && libc::sigaction(signal, &action, old.as_mut_ptr()) == 0
                    {
                        Some(old.assume_init())
                    } else {
                        None
                    }
                }
            });
            Self
        }
    }

    impl Drop for Signals {
        fn drop(&mut self) {
            // Serialize final restoration against a new CLI session.
            let mut active = ACTIVE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            active.users -= 1;
            if active.users != 0 {
                return;
            }
            for (signal, saved) in SIGNALS.into_iter().zip(&active.saved) {
                if let Some(old) = saved {
                    // SAFETY: restore the exact action saved for this signal.
                    unsafe {
                        libc::sigaction(signal, old, std::ptr::null_mut());
                    }
                }
            }
        }
    }
}
#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}
#[cfg(windows)]
unsafe extern "system" fn handler(signal: u32) -> i32 {
    // Above 1 the window closes or Windows shuts down.
    WINDOW_CLOSES.fetch_or(signal > 1, Ordering::Relaxed);
    CANCELLED.store(true, Ordering::Relaxed);
    // Returning would end the program at once. Until then it has a few seconds to clean up
    // and end by itself.
    if signal > 1 {
        loop {
            std::thread::park();
        }
    }
    1
}
impl Session {
    pub fn start() -> Self {
        #[cfg(not(unix))]
        CANCELLED.store(false, Ordering::Relaxed);
        #[cfg(windows)]
        {
            // SAFETY: static ABI-compatible callback remains valid until unregistered.
            Self {
                installed: unsafe { SetConsoleCtrlHandler(Some(handler), 1) } != 0,
            }
        }
        #[cfg(unix)]
        {
            Self {
                _signals: unix::Signals::acquire(),
            }
        }
        #[cfg(not(any(windows, unix)))]
        {
            Self {}
        }
    }
    pub fn flag(&self) -> &AtomicBool {
        &CANCELLED
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        // After a stop the callback stays, because the program is ending. While the window
        // closes, removing it would wait for the callback itself.
        #[cfg(windows)]
        if self.installed && !CANCELLED.load(Ordering::Relaxed) {
            // SAFETY: removes only the callback installed by this guard.
            unsafe {
                SetConsoleCtrlHandler(Some(handler), 0);
            }
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn closing_the_window_asks_the_program_to_end_and_waits_for_that() {
        let session = Session::start();
        assert!(!window_closes());
        // SAFETY: the callback only sets two flags and waits.
        let handler = std::thread::spawn(|| unsafe { handler(2) });
        while !session.flag().load(Ordering::Relaxed) {
            std::thread::yield_now();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!handler.is_finished() && window_closes());
    }
}
