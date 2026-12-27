# M5.5 participant loop run

- Date: 2026-12-24 (Asia/Calcutta)
- Revision: `e012051369636fbf5bc7e507c2023cf51d14c370`. The run used these same sources just
  before they were committed. The checkout therefore held those uncommitted changes.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite 3.55.0 compiled with Zig 0.15.2
- Setup: real session logs and event databases on the local disk; no network
- Procedure: [M5 cases](../m5.md#m55-participant-loop)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M5.5 flow, lost connection and refused watch | PASS | `tests/participant.rs` |
| Full Rust suite | PASS | 231 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| With the live event source | NOT RUN | It needs administrator rights |
| A command, and two computers | NOT APPLICABLE | M5.2 |

On 2026-12-25 the lines for the participant got a thread of their own. Before that, a window
that takes no output held up the reports to the organizers. Selecting text in a console window
can do that. The flow test now has such a window, made up like the event source, and it failed
on the older code. The suite passed (241, six ignored).

On 2026-12-26 the monitor started to save and show a finding itself, so that a message that
hangs holds up no alert. In a new test a message hangs until the participant has been told. It
failed on the older code.

The same day a scan started to say whether it may have missed a program. Before that, any
missing detail about a running tool, for example one on a USB stick, ended the watch for good. A new
test with made-up programs fails if that comes back, and if a skipped program is ignored. No
USB stick was tried. The suite passed (252, six ignored).

[Issue 95](https://github.com/Piyush-xo-19/Anti-ai-guard-/issues/95) was closed later that day:
the fourth failure of the event source ended the watch, however far apart the failures were.
A source that worked for a minute now gets its restarts back. In the report's own test, one
scan fails in each hour. It ended after 4 of 8 hours before, and now it runs to its end. A new
test fails without the change, and so did five wrong versions of it. The suite passed (256,
six ignored). This was not tried with a real event source.

After that, a long record was sent to its end. Only three messages followed the end of a run.
With more unsent changes than fit in them, the participant was told that the record had not
arrived, although the organizers could be reached. Now only messages that achieve nothing are
counted. A new test fails on the older code. The suite passed (262, six ignored).

A review then found two more. A first scan that took a minute and failed gave the restarts
back, so such a source was started again without end. And if the decision in the reply to
the last message could not be saved, the organizers never heard of it. Both tests for these
fail on the older code. The suite passed (263, six ignored).

The same review also found that an organizer could verify a laptop whose watch had not yet
scanned. Nothing is sent before that scan now. A new test fails on the older code. The suite
passed (264, six ignored).
