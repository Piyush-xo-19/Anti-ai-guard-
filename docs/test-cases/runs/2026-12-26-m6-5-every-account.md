# M6.5 every Windows account run

- Date: 2026-12-26 (Asia/Calcutta)
- Revision: `ccb791a0cea638ef5494e1158c1470214ee3091e`
- Hosts: GitHub-hosted Windows Server 2022 and 2025 as administrator
  ([pull request run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51841014583), [push run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51841011877));
  Windows 11 build 26300, x64, standard user
- Toolchain: Rust 1.99.1, MSVC in CI and `x86_64-pc-windows-gnu` locally
- Setup: harmless copies of the test program under known names. One of them ran as a
  temporary scheduled task, which Windows starts as SYSTEM in a session without a desktop
- Procedure: [M6 cases](../m6.md#m65-every-windows-account)

| Check | Outcome | Evidence |
| --- | --- | --- |
| M6.5-SERVICE | PASS | CI, on both Windows Server versions |
| M6.5-CLOSED, M6.5-LIST | PASS | CI and locally |
| All process tests and the measurement of the participant's program, four times on each of ten computers | PASS | [Repeated run](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51841679874), Windows Server 2022, none failed. Before the scan could tell that a program is just ending, the measurement [failed](https://github.com/Piyush-xo-19/Anti-ai-guard-/actions/runs/51837511053) on six of ten computers within six rounds |
| Full Rust suite | PASS | All CI jobs; locally 263 passed, eight intentionally ignored |
| M6.5-SERVICE on Windows 11 | NOT RUN | No administrator run on a desktop |
| A second person who is signed in, and a real AI tool | NOT RUN | Needs a real computer, see [M6.4](../../m6-plan.md#m64-what-is-left-to-run) |
