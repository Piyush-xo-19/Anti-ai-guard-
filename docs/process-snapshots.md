# M2.4: bounded process snapshots

The maintainer authorized M2.4/M2.5/M2.6 on 2026-10-29. This collector uses the current Windows token without elevation and preserves the diagnostic boundary. The 2026-11-01 [pinned native pilot](artifact-identity.md) adds corroborated identity for reviewed artifacts (four pins as of 2026-11-02); all unpinned variants remain candidates.

```powershell
.\target\debug\anti-ai-guard.exe processes --consent
```

Help requires no consent; collection does. The Windows Toolhelp process snapshot supplies PIDs and executable basenames transiently. Only programs with a [known name](#known-program-names) are considered for enrichment. Since 2026-12-26 the programs of every Windows session count, no longer only those of the current one. Generic Node, Python, package managers, shells and arbitrary substrings are not findings.

Handles request read-only `PROCESS_QUERY_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE` for image binding, falling back to limited query/synchronize when denied. Creation time, full executable image location, exit code and zero-time exit-state checks use the same owned handle. There are no command-line, environment, process-memory, module, terminal-history or source-code queries. No terminate, suspend, injection or memory-write API is used. All handles are non-inherited and closed by RAII. [Toolhelp snapshot](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot), [process entry layout](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/ns-tlhelp32-processentry32w), [creation time](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes), [image query](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew), [exit code](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getexitcodeprocess)

A program that Windows does not let the scan open, which is usual for one of another account even as administrator, is no gap. It is a candidate by its name, with the creation time from `NtQuerySystemInformation` (class 5), the list of all programs. Microsoft does not document where the time is in that list, so a test compares it with `GetProcessTimes`. The debug privilege, which would open such programs, is never enabled.

Full image paths are used transiently, then discarded. An optional link to an installation indicator means only the same declared executable location in this report. It is not artifact identity, package-entry-point proof or permission to upgrade identity. A fingerprint is kept only for the running process that it was made of, by process ID and start time, never by path.

The pre-snapshot checkpoint uses GetSystemTimePreciseAsFileTime to avoid coarse-clock false races. An image basename differing from its snapshot entry, or creation after that checkpoint while the image cannot be read, yields `ProcessIdentityChanged`; that row cannot inherit the old snapshot identity. A process launched in the capture window whose own image has the known name is reported with its own creation time. Access denied, exiting processes, unavailable start identity and enumeration failures remain distinct gaps. While a process ends, Windows refuses questions about it as if rights were missing; once it has an exit code, only `ProcessExited` is reported for it. These checks do not claim perfect snapshot atomicity.

Defaults bound enumeration to 4096 rows, findings to 512 and elapsed time to two cooperative seconds. Fingerprints are not part of those two seconds; they have ten seconds of their own. Library hard bounds are 16384 rows, 512 findings and ten seconds. Native snapshot construction and synchronous OS calls are not hard time-limited. Cancellation and limits prevent further queries and remain explicit in execution/coverage status. All this is about Windows; the scan [on Linux](#on-linux) has a section of its own.

**Identity limitations:** names alone stay candidates. Strong identity is limited to the four reviewed native artifact pins in the [artifact identity pilot](artifact-identity.md); all other variants remain candidates. Renamed/custom assistants and script-hosted agents hidden behind a generic interpreter name remain outside this native-name selector. No command-line substring inference is added to fill that gap.

**Boot/correlation:** the [guarded self-header adapter](boot-identity.md) supplies a device-local OS token only when its checks succeed; no token is fabricated from uptime or wall-clock estimates. Unavailable identity retains `MissingBootIdentity` and incomplete coverage. A Windows 11 restart comparison passed; Fast Startup and restore evidence remain pending; Windows 10 is best-effort. PID reuse with differing known start times is rejected; cross-scan same-instance correlation remains conservative.

Boot availability is checked once after successful capture, independently of
snapshot contents. An empty snapshot or one containing only benign processes
still reports `MissingBootIdentity` when correlation is unavailable or blank.
That identity limitation keeps coverage incomplete; it is not evidence of an
assistant and does not become an operational failure. A capture failure reports
its actual error without inventing a boot-capability verdict.

Exit 0 means requested name selectors were inspected without gaps, never a clean device. Exit 3 means partial/failed/cancelled coverage. Missing consent/invalid arguments return 2 before snapshot creation. Report integration is M2.5; continuous launch events remain M3.

Provider-driven tests cover consent/cancellation/budgets before capture, interpreter negatives, capture failure, denied/exited/changed metadata, PID/image races and weak installation linkage. The native integration fixtures launch copies of their own test binary under the names of known tools, pass a fake secret argument and verify candidate classification plus omission of arguments/paths. One copy closes itself to everyone, and in CI one runs in another Windows session. They never launch a real assistant. Exact test results are recorded in public status and validation evidence; fixture passes do not validate pinned real assistant artifacts or both Windows desktop labs.

Artifact enrichment uses [guarded SHA-256 and native image binding](artifact-identity.md), never a path hash alone. A pinned live instance may receive a diagnostic closure-and-rescan suggestion; unpinned/ambiguous evidence remains under review. All eligibility stays NotIssued. Default process fixtures are self-built; the separate real-artifact lab is opt-in and deliberately paused for deterministic image observation.

## On Linux

Since 2027-01-02 the scan also works on Linux, as the first part of the
[M8 plan](m8-plan.md#m81-running-programs). It reads the folder `/proc`, in which every
running program has a folder, and opens only the files that
[Privacy](privacy.md#what-it-reads-on-linux) names.

- **Two names count.** The name that a program was started with, and the name of its file.
  The command `claude`, for example, is a link to a file that is named after its version.
  Linux cuts the first name to 15 letters, so a longer known name also counts in this form.
- **It needs `sudo` to see everything.** Linux tells only administrators which file a
  program of another account is. Without that, the scan is
  [not complete](#complete-scans), but it still finds tools by the name that they were
  started with.
- **It says where it cannot see the computer.** In a container and in WSL it reports
  `Unsupported`, and where Linux hides the programs of other accounts `AccessDenied`. Then
  it lists nothing.
- **Never two programs mixed up.** The start time is read before and after the names. If it
  changed, the number belongs to another program by now. Linux counts it from the start of
  the computer, so it is no time of day, and the report leaves `creation_filetime` empty.
- **Exact versions.** The file of a program with the name of Codex, Claude Code or OpenCode
  is compared with the [known versions](artifact-identity.md#on-linux). Everything else is a
  candidate by its name.

## Complete scans

A scan is complete if it read the system's whole list and skipped no
[known name](#known-program-names) in it, except for programs that had ended. On Linux, a
program also counts as skipped if one of its names could not be read and the other is not
known. A scan that is not complete fails the check before an event and counts as a gap of
the watch. A complete scan can fail the check too, because an AI tool runs.

A detail that is missing about a tool does not make a scan incomplete, for example because
the tool runs from a USB stick or a network drive. The tool is reported all the same, and
the report still lists the missing detail as a gap. The same goes for a missing boot token.

## Known program names

The scan compares the name of each running program with this list. A name has to match as a
whole, but upper and lower case do not matter. No real app was run.

On Windows, checked on 2026-12-23:

| Tool ID | Program names | Source |
| --- | --- | --- |
| `codex-cli`, `claude-code`, `opencode-unknown-generation` | The `.exe` names in the [inventory guide](installation-inventory.md#selectors-and-evidence) | The same guide |
| `chatgpt` | `ChatGPT.exe` | [Bug report, December 2026](https://github.com/openai/codex/issues/70233) |
| `copilot` | `Copilot.exe`, `mscopilot.exe` | [Windows event log, 2025](https://learn.microsoft.com/en-us/answers/questions/3878618/microsoft-copilot-does-not-open); [article, April 2026](https://pureinfotech.com/windows-11-copilot-is-edge/) |
| `gemini` | `Gemini.exe` | Weaker: only other public projects that look for `%LOCALAPPDATA%\Google\Gemini\Gemini.exe` |
| `perplexity` | `Perplexity.exe` | Weaker: a [file database](https://www.freefixer.com/library/file/Perplexity.exe-322009/), which shows Perplexity's signature |
| `ollama` | `ollama.exe`, `ollama app.exe` | [Installer script](https://github.com/ollama/ollama/blob/4594b8afa0b82a8ba7eccb87d53c16a7a65ef0af/app/ollama.iss) |
| `lm-studio` | `LM Studio.exe`, `llmster.exe` | [Bug report, December 2026](https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/2767) |
| `llama-cpp` | `llama-server.exe`, `llama-cli.exe`, `llama.exe` | Build files of the [server](https://github.com/ggml-org/llama.cpp/blob/4aec11771dacb1bb4cdd03a37cfc5021bef799da/tools/server/CMakeLists.txt), the [command line](https://github.com/ggml-org/llama.cpp/blob/868803eb50d0c014f8c68a6ab94a877e90920416/tools/cli/CMakeLists.txt) and the [app](https://github.com/ggml-org/llama.cpp/blob/868803eb50d0c014f8c68a6ab94a877e90920416/app/CMakeLists.txt) |
| `jan` | `Jan-Desktop.exe`, `jan.exe`, `jan-cli.exe` | [App settings](https://github.com/janhq/jan/blob/49a84bdeaebdfc0f36c00f252eb638f516a48432/src-tauri/tauri.conf.json); [release notes](https://github.com/janhq/jan/releases/tag/v0.8.5); [installer test](https://github.com/janhq/jan/blob/49a84bdeaebdfc0f36c00f252eb638f516a48432/src-tauri/tests/windows_installer_resources.rs) |
| `koboldcpp` | `koboldcpp.exe`, `koboldcpp-nocuda.exe`, `koboldcpp-oldpc.exe`, `koboldcpp-arm64.exe` | [Build script](https://github.com/LostRuins/koboldcpp/blob/e44117d70a35033d38ba231ba7930f167ead5358/make_pyinstaller.bat); [release notes](https://github.com/LostRuins/koboldcpp/releases/tag/v1.127) |

On Linux, checked on 2027-01-02. For Gemini and Perplexity, no app for Linux was found:

| Tool ID | Program names | Source |
| --- | --- | --- |
| `codex-cli` | `codex`, `codex-x86_64-unknown-linux-musl`, `codex-aarch64-unknown-linux-musl` | [Guide](https://github.com/openai/codex/blob/cfbdbdcc4a6308425c91e70d30fca332f1bdd530/README.md) |
| `claude-code` | `claude`, `claude-desktop` | [Setup](https://code.claude.com/docs/en/setup); desktop app: [guide](https://code.claude.com/docs/en/desktop-linux), [bug report](https://github.com/anthropics/claude-code/issues/121561) |
| `opencode-unknown-generation` | `opencode`, `.opencode`, `opencode2-node`, `.opencode-node` | Start scripts of [version 1](https://github.com/anomalyco/opencode/blob/c618499abc63a8f3006ab640c698e45b1e77ccf8/packages/opencode/bin/opencode) and [version 2](https://github.com/anomalyco/opencode/blob/e869cc92902b6be7ec0b74362819e0572a8ae7bf/packages/cli/bin/opencode.cjs) |
| `chatgpt` | `ChatGPT` | [Bug report](https://github.com/openai/codex/issues/70990); [guide](https://learn.chatgpt.com/docs/linux/linux-app) |
| `copilot` | `copilot` | [Bug report](https://github.com/github/copilot-cli/issues/5424) |
| `ollama` | `ollama` | [Installer script](https://github.com/ollama/ollama/blob/968b8f9f975b499a9dc03ead0d45443593c5eff0/scripts/install.sh) |
| `lm-studio` | `lm-studio`, `llmster` | Bug reports [1161](https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1161), [1610](https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1610) and [1885](https://github.com/lmstudio-ai/lmstudio-bug-tracker/issues/1885) |
| `llama-cpp` | `llama-server`, `llama-cli`, `llama` | The same build files as for Windows |
| `jan` | `Jan-Desktop`, `jan`, `jan-cli` | [App settings](https://github.com/janhq/jan/blob/49a84bdeaebdfc0f36c00f252eb638f516a48432/src-tauri/tauri.conf.json), and [those for Linux](https://github.com/janhq/jan/blob/49a84bdeaebdfc0f36c00f252eb638f516a48432/src-tauri/tauri.linux.conf.json) |
| `koboldcpp` | `koboldcpp.sh`, `koboldcpp-linux-x64`, and the last one with `-nocuda`, `-oldpc` or `-rocm` | [Guide](https://github.com/LostRuins/koboldcpp/blob/e44117d70a35033d38ba231ba7930f167ead5358/README.md); [build script](https://github.com/LostRuins/koboldcpp/blob/e44117d70a35033d38ba231ba7930f167ead5358/koboldcpp.sh); [release notes](https://github.com/LostRuins/koboldcpp/releases/tag/v1.127.1) |

What a match means:

- The program is running, not that somebody used it. Ollama, for example, adds itself to
  the Startup folder [the first time it runs](https://github.com/ollama/ollama/blob/4594b8afa0b82a8ba7eccb87d53c16a7a65ef0af/app/cmd/app/app_windows.go), and
  then starts without a window. Participants should quit such programs before the check.
- It is a candidate, so it asks an organizer to look. Any program can carry any name.
- The ID can name the wrong tool. The Claude desktop app is also called `claude.exe`,
  GitHub's Copilot command line may be `copilot.exe`, and Ollama runs its own
  `llama-server.exe`. All of these are AI tools as well.

Left out on purpose:

- `chat.exe` is [GPT4All](https://github.com/nomic-ai/gpt4all/blob/b666d16db5aeab8b91aaf7963adcee9c643734d7/gpt4all-chat/CMakeLists.txt),
  but also any chat program that a participant wrote.
- `lms.exe` is LM Studio's command line, but also an
  [Intel service](https://www.pcmatic.com/libraries/process/i/lms.exe.html). LM Studio
  itself is found by the names in the table.
- `main.exe` and `server.exe`, the old names of llama.cpp programs, are too common.

Also not found: renamed programs, a model that runs inside Python or another program, a tool
that runs inside Node such as Gemini's command line, AI editors such as Cursor (V1-D05), AI browsers, the Microsoft 365 Copilot app, and any app
that is not in the table. AI websites have to be blocked on the venue's network. An
installed chat app or local runtime that is not running is not listed either.

To add a program, extend `KNOWN_TOOLS` in [src/processes/mod.rs](../src/processes/mod.rs),
raise the rule version beside it, and add the source here.
