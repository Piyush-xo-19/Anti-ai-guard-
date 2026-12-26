# M5.1 organizers' store run

- Date: 2026-12-24 (Asia/Calcutta)
- Revision: `cade3b3ff96040dc9c3dded560fbed60da575ed5`. The run used these same sources just before they were committed.
  The checkout therefore held those uncommitted changes.
- Host: Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu`; SQLite 3.55.0 compiled with Zig 0.15.2
- Setup: real session logs and a real event database on the local disk. Messages are
  passed in memory; there is no network
- Procedure: [M5 cases](../m5.md#m51-organizers-store)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M5.1 organizers' store | PASS | All six tests in `tests/organizer.rs` |
| Tests notice broken rules | PASS | 20 deliberate one-line faults in `src/organizer.rs`. Each one failed at least one of those tests |
| Full Rust suite | PASS | 218 tests and doctests passed, six intentionally ignored |
| Format, strict Clippy and strict rustdoc | PASS | No findings |
| A network, two computers, credentials or a screen | NOT APPLICABLE | M5.2 and M5.3 |

## Rerun after review, 2026-12-25

The pull request review found three faults: a waiting grant could outlive its passed check, a
message with a jump inside was confirmed past it, and two programs could open one event file.
Each got a test that failed on the old code and passes with the fix. Full suite: 225 tests and
doctests passed, six intentionally ignored; format, strict Clippy and strict rustdoc pass. Same
host and toolchain, with the sources just before they were committed.

A second review round found that a report with only the oldest changes of an older log copy
could still receive a waiting decision. A decision now goes out only when a report leaves
nothing unsent, with a test that failed before. Full suite: 226 tests and doctests passed, six
intentionally ignored.

A third round found that a decision could go to a laptop at an older revision, which would
refuse it, and that reviews were still offered for a lost log. Both are withheld now. Bytes per
change got the laptop log's own limit, so one laptop cannot fill the event's file. Each has a
check that failed before. Full suite: 226 tests and doctests passed, six intentionally ignored.

A fourth round found that a decision could be taken before the change behind the status had
arrived, or after another version of it had replaced what the organizer read, and that the
highest possible revision could stop the program. All three are closed, with two tests that
failed before. Full suite: 228 tests and doctests passed, six intentionally ignored.

A fifth round found that the same decision, sent twice, was recorded twice. It is recorded
once now, with a check that failed before. The round also asked about an event that goes on
with an older copy of its file. The plan now says what such a copy misses, and that an event
must not do that. Full suite: 228 tests and doctests passed, six intentionally ignored.

A sixth round found that an older decision, sent again, could replace a newer one that was
still waiting. A decision now names how many changes and decisions the organizer had seen,
with a test that failed before. The plan now also says that nothing may show what an older copy
of the file misses. Full suite: 229 tests and doctests passed, six intentionally ignored.

Reading the code again showed that a laptop that had gone silent still looked current after the
organizer's clock was set back. It no longer does, with a check that failed before. Full suite:
229 tests and doctests passed, six intentionally ignored.

A seventh round found that setting the clock back still hid some silence: the time between the
last look before it and the first one after it. A log that was behind could also look fine for the
first ten seconds after a restart, if the caller's time began at zero. Nothing is measured with
the computer's clock any more, and such a log counts as lost from the first moment, with a check
that failed before. Full suite: 230 tests and doctests passed, six intentionally ignored. This
run used the sources of `e770ec05767a1814aeb87abbda22ce7f714d0343` just before they were
committed.
