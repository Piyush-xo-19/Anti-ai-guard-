# M2.3: bounded installation inventory

Updated: 2027-01-02, with [Linux](#on-linux) | Installation candidates, not process detection

[Development](development.md) | [M2 plan](m2-plan.md) | [Coverage contract](coverage-matrix.md)

The `inventory` command checks fixed installation selectors in explicitly approved roots. It never launches discovered tools, runs package scripts, reads executable/script contents, searches recursively, installs software or makes model requests. A finding does not prove execution, inactivity elsewhere, integrity or competition eligibility.

## Run and consent

Build after the [toolchain setup](development.md):

```powershell
cargo fetch --locked
cargo build --locked --offline
.\target\debug\anti-ai-guard.exe inventory --help
.\target\debug\anti-ai-guard.exe inventory --consent --bin-root "C:\approved\bin"
.\target\debug\anti-ai-guard.exe inventory --consent --npm-prefix "C:\approved\npm-prefix"
```

Replace the example directories with roots you choose to inspect. Repeat the root flags as needed. Run from a normal terminal: there is no elevation request or access bypass. The current process token determines access; the program does not claim to have measured its elevation mode. Windows 11 is the required prototype target and Windows 10 is best-effort; exact desktop lab and real-tool validation remain pending.

`--include-path` additionally opts into current PATH directories with the npm-prefix selectors. PATH is read only for that option, after explicit CLI consent. Empty PATH segments are ignored; they never opt into the current directory. Empty explicit roots, nonempty relative paths, drive-root, device, UNC, parent-traversing and over-budget scopes fail validation before collection. Mapped network/removable drives are rejected by the Windows adapter. No registry, home-folder, project-tree or whole-disk search occurs. Declare a known native executable directory yourself; for example, Claude documents a Windows launcher under the user's `.local\bin` directory. [Claude setup](https://code.claude.com/docs/en/setup)

| Exit code | Meaning |
| --- | --- |
| 0 | All requested fixed selectors inspected; not a clean-device assertion |
| 2 | Invalid arguments, missing consent or invalid scope; no collection |
| 3 | Partial/unavailable/cancelled coverage; inspect the printed reasons |

Absolute roots and raw arguments are not echoed. Output uses numbered roots and fixed relative selector names. No report file is written.

## Selectors and evidence

| Root kind | Fixed selectors | Candidate identity |
| --- | --- | --- |
| Both | `codex.exe`, `codex.cmd`, `codex.ps1` | Codex CLI |
| Both | `codex-x86_64-pc-windows-msvc.exe`, `codex-aarch64-pc-windows-msvc.exe` | Codex standalone download names; inventory candidates only, no ARM64 collector support implied |
| Both | `claude.exe`, `claude.cmd`, `claude.ps1` | Claude Code |
| Both | `opencode.exe`, `opencode.cmd`, `opencode.ps1` | OpenCode, unknown generation |
| npm prefix | `node_modules/@openai/codex/package.json` | Exact package name `@openai/codex` |
| npm prefix | `node_modules/@anthropic-ai/claude-code/package.json` | Exact package name `@anthropic-ai/claude-code` |
| npm prefix | `node_modules/opencode-ai/package.json` | OpenCode 1 |
| npm prefix | `node_modules/@opencode/cli/package.json` | OpenCode 2 |

Windows npm global packages reside under `{prefix}/node_modules`, with command links directly in the prefix. Package names come from the projects' installation documentation. A shared `opencode` command cannot identify its generation. [npm layout](https://docs.npmjs.com/cli/v11/configuring-npm/folders/), [Codex](https://github.com/openai/codex), [Claude](https://code.claude.com/docs/en/setup), [OpenCode 1](https://opencode.ai/docs/), [OpenCode 2](https://opencode.ai/v2/docs/)

Selected manifests are parsed with `serde_json`. Only recognized `name` and bounded `version` values leave the parser. Versions allow at most 64 ASCII alphanumeric/dot/plus/hyphen/underscore characters; this controls output size/control characters, not authenticity. Other JSON fields and parser error text are discarded. Invalid JSON, mismatched names or invalid versions produce an explicit metadata gap. A matching writable manifest remains a candidate, even if it describes a native binary.

All inventory findings are M2.2 `Installation` observations with `Candidate` identity and no approved rule match. Policy A treats them as `InventoryOnly`. Inventory performs no executable hash/publisher check or package entry-point execution. The separate process matcher applies the [reviewed native artifact pins](artifact-identity.md).

## On Linux

Since 2027-01-02, as a part of the [M8 plan](m8-plan.md#m84-installed-tools-and-exact-versions).
The options, the limits and the reports are the same, and the rest of this page is about
Windows. What differs:

| Root kind | Fixed selectors | Candidate identity |
| --- | --- | --- |
| Both | `codex`, `codex-x86_64-unknown-linux-musl`, `codex-aarch64-unknown-linux-musl` | Codex CLI |
| Both | `claude` | Claude Code |
| Both | `opencode` | OpenCode, unknown generation |
| npm prefix | `package.json` of the same four packages, in `lib/node_modules` | The same as above |

- **npm.** It puts [packages](https://docs.npmjs.com/cli/configuring-npm/folders) into
  `{prefix}/lib/node_modules` and their commands into `{prefix}/bin`. So `--npm-prefix`
  finds the packages, and `--bin-root` or `--include-path` the commands.
- **Links.** A command is often a link, and one with a known name counts as installed. What
  is behind it is not opened. No other link is followed, not even one on the way to a
  folder. The kernel itself refuses them
  ([`openat2`](https://man7.org/linux/man-pages/man2/openat2.2.html)), and the report says
  `ScopeBoundary`.
- **PATH.** On Ubuntu, `/bin` and `/sbin` are links, so `--include-path` reports a gap for
  each of them. They lead to `/usr/bin` and `/usr/sbin`, which are in the PATH too. The check
  before an event goes on in any case, because this list is information.
- **With `sudo`**, the PATH is that of the administrator. `sudo env "PATH=$PATH" ...` keeps
  your own.
- **Names.** Folders that differ only in upper and lower case are two folders. Network drives
  are looked at like other folders.

## Filesystem boundary

Only ordinary absolute local fixed-drive roots are supported. The adapter opens every ancestor and target with `FILE_FLAG_OPEN_REPARSE_POINT`, checks attributes on the resulting handle and retains directory handles without write/delete sharing through the read. Reparse points, including junctions, symlinks and cloud placeholders, are refused at roots, intermediate components and selected files. There is no fallback traversal.

Ancestor attributes are inspected, never ancestor directory contents. Guard handles also request read-data/list-directory access because Windows attribute-only opens do not enforce ordinary sharing exclusions. The collector does not actually enumerate directories or read executable/script data. Existing writers, insufficient access and unavailable ancestor metadata yield coverage gaps instead of weakening this boundary. Only regular files are accepted. Each manifest handle is held read-only without write/delete sharing only during its bounded probe read, then closed. Relative intermediate-directory guards are released when that probe returns; root and root-ancestor guards remain for the current root inspection. A manifest observation is a point-in-time indicator, not a scan-long file lock. A narrow `GetDriveTypeW` import checks the fixed-drive constraint; no privilege-changing API is used. [Windows open options](https://doc.rust-lang.org/std/os/windows/fs/trait.OpenOptionsExt.html), [CreateFileW](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)

| Budget | Default / hard limit |
| --- | --- |
| Roots | 32 distinct root/selector pairs after lexical deduplication; CLI accepts at most 131 argument tokens |
| Root path components | 32, without parent traversal |
| Candidate probes | 512 |
| Manifest size/read | 64 KiB each |
| Total manifest reads | 512 KiB |
| Elapsed time | Cooperative 2 seconds; library maximum 10 seconds |
| Recursive traversal | None; fixed selectors only |

Time/cancellation checks occur between bounded operations. A synchronous OS call can exceed the elapsed budget; this is not a hard I/O timeout or runtime latency promise. Oversized files are skipped before reading. Bytes returned before an I/O failure still count against the total read budget. Limits/cancellation produce explicit partial/cancelled results. The library accepts an `AtomicBool` cancellation flag; the CLI registers a best-effort Windows Ctrl+C/Break handler. It requests cooperative cancellation and a final partial/cancelled report when the console supports it. See [cancellation and timing](diagnostic-reports.md#cancellation-and-timing) for limits.

## Output and remaining scope

`InventoryResult` retains minimized scope labels, per-root coverage/gaps, findings, execution status and probe/byte counts. The CLI now uses the [M2.5 shared text/JSON projection](diagnostic-reports.md). Internal bounded package versions are omitted from public reports. Missing roots, access denied, sharing conflicts, reparse boundaries, invalid metadata, unsupported platforms/drives and exhausted budgets remain visible even if no tools are found.

An inspected root means only its fixed selectors were checked. Renamed executables, nested/version directories, package-manager databases, pnpm/Yarn stores, ephemeral runner caches, WSL/containers and other undeclared layouts are not validated. [M2.4 snapshots](process-snapshots.md) provide native-name candidates; continuous observation remains M3.

## Verification

Local Windows GNU format, strict Clippy and build passed. Eleven collector unit tests, nine CLI tests and nineteen shared-contract tests passed locally. Seven additional Windows filesystem fixture tests cover exact package generation, no recursion/tool launch, malformed/oversized manifests, missing roots, minimized CLI output, junction refusal and sharing conflicts.

The seven filesystem tests are **locally blocked** by the restricted development session denying ancestor attributes with Windows error 5. The collector reports `Unavailable [AccessDenied]`; these are not local passes. [Hosted Windows CI passed all 46 tests](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/40925592116) for source commit 5a8f937, including these seven filesystem fixtures. Fixtures use only ignored `target/inventory-fixtures`; no installed assistant or personal root was scanned during development.

Fixture results cover portions of INST/SCOPE/NEG/PRIV/FAIL/SAFE requirements, not pinned real-tool installs across both desktop labs. All 33 original scanner acceptance rows remain NOT RUN as end-to-end lab scenarios. Check public status for the exact hosted CI result/commit.

PATH scope validation fails before any collection. Errors name a missing/oversized PATH, a one-based invalid entry index, or the 32 distinct root/selector limit without echoing entries. Empty PATH segments (including a trailing or doubled semicolon) are ignored. An empty-only PATH with no explicit root is rejected; an empty PATH is allowed when explicit valid roots remain; unresolved variables and nonempty relative/network/device/drive-root paths are rejected, using their original one-based PATH position. Select explicit roots for long or mixed PATHs; no nonempty invalid entries are silently skipped. Only [`join`](m5-plan.md#m55-rules) skips them, and takes the last 32 folders of a longer PATH. Equivalent lexical separators/trailing separators are deduplicated before counting the limit, without resolving links.

Windows CLI roots and PATH entries use the same expression check. Resolve
environment references before invoking the scanner. It rejects a nonempty
percent-delimited expression such as `%NAME%` within a single component, even in
an absolute path. A literal percent sign in each of two different components
is allowed. For example, `C:\100%\50%\bin` is valid.

The total read budget applies to the entire request. Once exhausted, no
further selector or directory is opened, including binary-only roots.
Skipped work records `BudgetExceeded` for each affected scope.

## Input and unavailable-scope follow-up (2026-11-02)

Windows roots reject reserved DOS device components (including extensions and
superscript device digits), wildcards, control characters and Win32 illegal
characters before filesystem access. This follows [Microsoft naming rules](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file).

If every requested installation root is Unavailable, collection execution is
Failed. A mixture of inspected/unavailable roots stays Partial, and cancellation
takes precedence. Coverage reasons remain explicit; exit3 and NotIssued are
unchanged. Invalid ScopeId0 cannot link an observation to the first root.

## Directory sharing

The [INV-32 test](test-cases/runs/2026-12-12-project-audit.md) keeps a second
reader open on an ancestor while scanning a child. That reader allows others
to write or delete, and the scan still succeeds. A handle requesting write
access is a different case. Actual conflicts remain visible as
`SharingConflict`, and denied permissions remain `AccessDenied`. The collector
keeps its checked ancestors protected because later probes use those paths.
