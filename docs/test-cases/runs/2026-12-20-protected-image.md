# Protected app image and the benign scan block · 20 December 2026

Source: branch `fix/protected-image-identity` from
[e52c568](https://github.com/Piyush-xo-19/Anti-ai-guard-/commit/e52c568).
Host: Windows 11 build 26300, X64 compiled target, StandardUser, Rust 1.99.1 GNU.
Only minimized report fields are recorded; no paths or user names are published.

## Cause of the blocked benign Node/npm full-session case

The [14 November record](2026-11-14-windows-11.md) left NEG-02 BLOCKED because
the current-session process collector reported `AccessDenied` and the exact
cause was not recorded.

The Claude desktop app installs as a Microsoft Store package under the protected
`C:\Program Files\WindowsApps` folder. Its process name is `claude.exe`, the
same basename as the Claude Code selector, so it is a process candidate. For a
pinned tool family the collector opens the image file and every ancestor folder
before the size check. A standard user cannot open the `WindowsApps` folder or the
packaged executable: read-only opens of both returned Win32 error 5 with
read-only sharing and with read and write sharing. One denied image therefore made
the whole collector Partial and the coverage Incomplete.

Issue #32 (ancestor share mode) is not the cause: changing the share mode does
not change the result.

## Change

A denied image location now leaves the process an unconfirmed candidate, the
same outcome as an unpinned artifact, without a collector gap. Sharing conflicts,
reparse points, missing files and other failures remain gaps. The policy and its
limit are recorded in the [artifact identity guide](../../artifact-identity.md).

## Results

| Case | Before | After |
| --- | --- | --- |
| Consented `processes --consent --json` with the Claude desktop app running | Exit 3, `Partial`, `Incomplete`, `AccessDenied`, operational gaps | Exit 0, `Finished`, `InspectedRequestedScope`, no gaps, no operational gaps |
| Candidates found | All Candidate / RequestReview | All Candidate / RequestReview (none upgraded, none hidden) |
| `a_denied_image_location_is_an_unconfirmed_candidate_not_a_gap` | n/a | PASS |

Format, strict Clippy, build, rustdoc, the artifact unit tests (5 passed, 1
ignored lab) and the process unit tests (13 passed) pass locally.

## Not covered

The NEG-02 benign Node/npm launcher case has not been rerun yet; this record
removes its known blocker only. Reporting the Claude desktop app as a prohibited
AI chat app, under the [no-AI rule](../../decisions.md), is separate future work;
today it is a Claude Code name candidate that needs review.
