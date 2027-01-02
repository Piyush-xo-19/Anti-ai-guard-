//! What the participant is told about a saved change, and the message that Windows shows
//! for an alert. The organizers get the change itself through the outbox.

use crate::session::{Cause, OrganizerDecision, SessionStatus, Signal, Transition};

/// Says what was seen and what to do next. It never says that anyone cheated.
pub fn participant_text(change: &Transition) -> String {
    let what = match &change.cause {
        Cause::Signal(Signal::PreflightPassed { .. }) => {
            return "The check passed. Wait for an organizer to start your session.".into();
        }
        Cause::Signal(Signal::ProhibitedExecution { tool_id, .. }) => {
            format!("{tool_id} is running. AI tools are not allowed in this competition. Please close it.")
        }
        Cause::Signal(Signal::AmbiguousExecution { tool_id, .. }) => {
            format!("A program that looks like {tool_id} is running. It could not be identified for certain.")
        }
        Cause::Signal(Signal::MonitoringUnavailable) => "Monitoring is not working.".into(),
        Cause::Signal(Signal::AuditUnavailable) => "The session record cannot be saved.".into(),
        Cause::Signal(Signal::LeaseExpired) => {
            "The organizers could not be reached for too long.".into()
        }
        Cause::Signal(Signal::ParticipantStopped) => "You stopped monitoring.".into(),
        Cause::Signal(Signal::MonitoringEnded) => "The planned monitoring time is over.".into(),
        Cause::Signal(Signal::AgentRestarted) => "Monitoring was restarted.".into(),
        Cause::Decision(OrganizerDecision::GrantVerification) => {
            "An organizer verified your session.".into()
        }
        Cause::Decision(OrganizerDecision::OpenReview) => {
            "An organizer is reviewing your session.".into()
        }
        Cause::Decision(OrganizerDecision::Reinstate) => "An organizer closed the review.".into(),
    };
    let next = match change.to {
        SessionStatus::NotVerified | SessionStatus::ActionRequired => {
            "You are not verified. Run the check again, or ask an organizer for help."
        }
        SessionStatus::Verified => "Monitoring is on.",
        SessionStatus::Suspended => "Your session is flagged. An organizer will come to you.",
        SessionStatus::UnderReview => "Wait for the organizer.",
    };
    format!("{what} {next}")
}

/// Shows an alert in front of the other windows, until the person presses OK. It returns at
/// once, and typing on does not close the message. An alert comes once for each tool, so
/// these messages do not pile up. If Windows refuses, the text in the program's own window
/// remains.
pub fn show_in_front(text: &str) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        type Handle = *mut c_void;
        type SendMessage = unsafe extern "system" fn(
            server: Handle,
            session: u32,
            title: *mut u16,
            title_bytes: u32,
            text: *mut u16,
            text_bytes: u32,
            style: u32,
            seconds: u32,
            answer: *mut u32,
            wait: i32,
        ) -> i32;
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryExW(name: *const u16, file: Handle, flags: u32) -> Handle;
            fn GetProcAddress(module: Handle, name: *const u8) -> *mut c_void;
        }
        const ONLY_FROM_WINDOWS: u32 = 0x800;
        const THIS_SESSION: u32 = u32::MAX;
        const OK_BUTTON_AND_WARNING_SIGN: u32 = 0x30;
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let bytes = |text: &[u16]| (text.len() - 1) as u32 * 2;
        let null = std::ptr::null_mut();
        // SAFETY: a name that ends with a zero. The library stays loaded.
        let library =
            unsafe { LoadLibraryExW(wide("wtsapi32.dll").as_ptr(), null, ONLY_FROM_WINDOWS) };
        if library.is_null() {
            return;
        }
        // SAFETY: a loaded library and a name that ends with a zero.
        let address = unsafe { GetProcAddress(library, c"WTSSendMessageW".as_ptr().cast()) };
        if address.is_null() {
            return;
        }
        // SAFETY: the documented form of this function.
        let send: SendMessage = unsafe { std::mem::transmute(address) };
        let (mut title, mut text, mut answer) = (wide("Anti-AI Guard"), wide(text), 0);
        let (title_bytes, text_bytes) = (bytes(&title), bytes(&text));
        // SAFETY: the texts and `answer` live longer than the call. Without waiting, nothing is
        // written later.
        unsafe {
            send(
                null,
                THIS_SESSION,
                title.as_mut_ptr(),
                title_bytes,
                text.as_mut_ptr(),
                text_bytes,
                OK_BUTTON_AND_WARNING_SIGN,
                0,
                &mut answer,
                0,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = text;
}
