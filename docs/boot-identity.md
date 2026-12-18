# Boot identity: fixed self-process telemetry header

Implemented as an M2 diagnostic capability on 2026-11-01. The [Windows 11
restart comparison](test-cases/runs/2026-11-14-windows-11.md) passed; Windows 10
validation remains pending. This is device-local correlation metadata, not an
attestation, hardware ID or globally unique cross-device identifier.

The source is NtQueryInformationProcess information class 64 and the BootId field
of Microsoft's documented PROCESS_TELEMETRY_ID_INFORMATION structure:

- [Query API and compatibility warning](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntqueryinformationprocess)
- [Documented header](https://learn.microsoft.com/en-us/windows/win32/devnotes/process_telemetry_id_information_type)

The adapter dynamically resolves the OS export from the already loaded ntdll,
queries only its own process, and supplies exactly the 96-byte fixed header.
It never retries with a larger buffer, requests another process's telemetry,
follows a variable offset or receives the variable payload containing paths/SIDs/
arguments. The known BUFFER_OVERFLOW behavior is an empirically tested native
capability, not a promise made by the API documentation: accept it only with a
complete known header, matching self PID/creation time and all payload offsets
zero. Any unknown status, layout, length, unavailable export or identity mismatch
leaves MissingBootIdentity in place. Raw boot tokens are never projected publicly.

The token includes a versioned provider prefix and the OS BootId. It applies only
to this Windows installation; callers must not correlate records from different
devices, restored OS images or reinstalled systems using that token alone.
No uptime/wall-clock estimate or random per-scan ID substitutes for boot identity.
A normal-access Windows 11 build 26200.9711 probe returned a 96-byte complete
header with zero variable offsets and stable adjacent-query identity. Controlled
process tests exercise integration. Synthetic tests cover changed boot tokens,
short/malformed headers, error statuses and every variable-offset field.

The Windows 11 restart comparison spans operator-confirmed restarts and a
Windows build change. A separate sleep and resume trial passed with an
unchanged boot identity on build 26300.9974.
[Resume evidence](test-cases/runs/2026-11-14-windows-11-resume.md)

Fast Startup and restore evidence remain outstanding. Windows 10 is best-effort
and no longer required (2026-12-19).

The [manual checkpoint procedure](validation/boot-transition-lab.md) now supports
private before/after comparisons without exposing raw boot tokens. Its record and
same-boot checks do not stand in for an actual restart or restore.
