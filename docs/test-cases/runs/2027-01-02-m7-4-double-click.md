# M7.4 double-click run

- Date: 2027-01-02 (Asia/Calcutta)
- Revision: `b04857682261ace56efe5da025dc2e753b6723a2`. CI ran it at
  `9c5c70bd286a576b19d1b7c0876a85b8dd09d5a4`, which adds only the record of M7.3. The local
  tests ran on these files just before they were committed, so that checkout held
  uncommitted changes. CI used clean ones
- Hosts: Windows 11 build 26300, x64, standard user; GitHub-hosted Windows Server 2022 and
  2025 and Ubuntu ([pull request run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/53277933097))
- Toolchain: Rust 1.99.1, `x86_64-pc-windows-gnu` locally and MSVC in CI
- Procedure: [M7.4 cases](../m7.md#m74-start-with-a-double-click)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M7.4-YES, M7.4-FILES, M7.4-SAME, M7.4-LAST, M7.4-CLOSE, M7.4-LOG, M7.4-ITSELF | PASS | CI and locally |
| M7.4-E2E, M7.4-RIGHTS | PASS | Only in CI, as administrator. Windows asks no question there, because the tests have these rights already |
| M5.5-E2E with the message in a window that a second `cmd` shares | PASS | Only in CI, as administrator |
| 21 deliberate mistakes in copies of the code | All noticed | Among them: a start without the yes, a second join file that is ignored, and a window that closes at once |
| Full Rust suite | PASS | All CI jobs; locally 286 passed, eight intentionally ignored |
| A real double-click on Windows 11, its question about administrator rights, its warning about a program that is not signed, and a window closed with the mouse, which must not wait for Enter | NOT RUN | See [M6.4](../../m6-plan.md#m64-what-is-left-to-run) |
