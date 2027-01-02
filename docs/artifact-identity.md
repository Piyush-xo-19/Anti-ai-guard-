# Pinned native artifact identity (M2 pilot)

Implemented 2026-11-01. This is a narrow, offline diagnostic matcher, not a claim
that every version, packaging method, renamed program or coding behavior is known.
[Boot identity](boot-identity.md) | [M2 completion](m2-completion.md)

## Trust root and initial scope

[catalog/artifacts.json](../catalog/artifacts.json) is compiled
into the scanner. It contains exact x64 pins of Codex CLI 0.166.0,
Claude Code 2.1.316, OpenCode 1.19.5 and OpenCode 2.2.5: four for Windows and, since
2027-01-02, four [for Linux](#on-linux). The
[ground truth record](validation/native-artifacts.md) distinguishes release digests,
signed manifests and the weaker official-HTTPS provenance of OpenCode 2. Catalog
changes require repository review; there is no participant-provided catalog flag,
runtime network lookup, automatic update or acceptance of arbitrary upstream
rule strings. This trusts the reviewed release provenance and SHA-256, not an
unrelated writable package name, pathname or publisher-looking metadata.

The validator bounds catalog size/rows/identifiers, checks the schema, architecture,
approval, exact official URL shapes and digest encoding, and rejects duplicate
rules/digests. Unsupported versions/packaging remain candidates. The matching
digest identifies OpenCode's generation; its shared basename cannot do so.
A rule's approval is `diagnostic-closure`, or `session-evidence` once the maintainer
allows it to suspend a participant ([M4.5 rules](m4-plan.md#m45-rules)). The four
rules for Windows have the second value since 2026-12-27, those for Linux the first.
Do not treat this pilot as completion of the full matrix.

## Binding a digest to the actual process image on Windows

1. Consent and known native-name selection still happen
   before enrichment. Unknown/generic interpreters are not opened for hashing.
2. First check the selected tool family has a reviewed pin; unpinned selectors skip all image file I/O. Catalog errors remain visible. Only pinned families request QUERY_INFORMATION in addition to limited query/synchronize, with a
   limited-query fallback if denied. No VM read, write, inject, suspend or terminate
   right is requested by the scanner. Ring 3 and the current token are retained.
3. Open the selected image on a fixed local drive without following reparse points.
   Retain ancestor and final-file no-write/no-delete-sharing guards throughout the
   operation. The final file handle includes read/execute/attribute/synchronize
   access for the OS comparison; that access does not launch the file.
4. If no reviewed pin has exactly this size, read no executable content and leave
   the observation a candidate. Otherwise require a native image-file mapping
   comparison against the opened file handle, and a negative comparison against
   the unrelated scanner process. A same-path file or same-bytes copy is insufficient.
5. Stream SHA-256 with 64 KiB buffers and cooperative
   cancellation. All fingerprints of a scan share 10 seconds, apart from the two
   seconds for the list of programs: a program whose fingerprint is not done stays a
   candidate, and the list is still complete. Pins are capped at 512 MiB per
   executable; all image reads share a 1 GiB invocation budget. A recognized tool
   is kept in memory by process ID and start time, so its file is read once and not at
   every scan. Anything else is tried again. Nothing is kept by path or across a restart
   of the scanner.
6. Recheck native file/image binding and liveness while guards and the original
   process handle remain held. Only a complete digest match can produce
   Corroborated evidence with the compiled rule reference and its approval.
   Missing boot/start identity still prevents stable-instance closure suggestions.

The native comparison uses NtQueryInformationProcess class 44 with a file handle
input. It is an **experimental native compatibility capability**, not an officially
documented Win32 identity contract. [Microsoft warns that the native query may
change](https://learn.microsoft.com/en-us/windows/win32/api/winternl/nf-winternl-ntqueryinformationprocess).
The positive/negative controls, exact-success checks and file guards fail closed
on unsupported behavior. Access failures or unavailable identity checks stay
candidates with explicit gaps; no unsupported mapping result counts as proof.
One exception: when the image file or one of its folders denies this token, as
the protected WindowsApps folder does for Microsoft Store apps, the process stays
an unconfirmed candidate exactly like an unpinned artifact, without a collector
gap. The process snapshot itself was complete; only the optional identity upgrade
was unavailable. Sharing conflicts, reparse points and other failures remain gaps.
Additional Windows 11 desktop builds still require trials; Windows 10 is
best-effort and not required.

This identifies the process's original mapped executable artifact; it does not
attest memory integrity or rule out injection/hollowing, an administrator-controlled
OS, or a separate tool calling APIs. A match flags a participant for an organizer's review;
nothing is enforced on the laptop, and there is no eligibility decision.
The existing selected-name boundary still misses arbitrary renamed/custom agents.

## On Linux

Since 2027-01-02, as a part of the [M8 plan](m8-plan.md#m84-installed-tools-and-exact-versions).
The same code compares the size and the fingerprint, and it has the same limits for time
and bytes. Only the way to the file is another one:

- `/proc/N/exe` opens the very file that program N runs, also if an update has deleted it or
  put another one in its place. So no path has to be proven, and no folder is held.
- Before and after it is read, the program must have the same start time and run the same
  file, by the numbers of its disk and of the file. A program can put another one in its own
  place (`exec`) and keep its number and its start.
- A tool that was recognized is remembered by all of these, so its file is read once.
- Only an administrator may open the files of programs in other accounts. Some files are
  closed even to them, such as those of an AppImage. Then the tool stays a candidate by its
  name, without a gap, as on Windows.
- One scan reads at most 1 GiB. All four tools together are a little larger, so one of them
  stays a candidate then, and the report says `BudgetExceeded`.
- A match asks an organizer to look, and the report names the exact version. It suspends
  nobody before the maintainer has decided that it counts as proof on Linux too
  ([V1-D09](decisions.md)).

## Reports and compatibility

Schema v2 gains optional `artifact_rule_id` and `artifact_catalog_version` on
findings with an exact approved catalog reference. They are omitted otherwise;
arbitrary upstream strings remain suppressed. Text shows the same approved IDs.
The obsolete `no-trusted-strong-identity-catalog` limitation is replaced by
`strong-identity-limited-to-reviewed-native-artifact-pins`, an extensible diagnostic
code change. The synthetic goldens intentionally reflect that limitation change;
the schema version and action semantics are unchanged. Artifact hashing is bounded
internally; the existing metadata_bytes metric remains inventory metadata bytes,
not a claim about total image hashing I/O.

## Controlled evidence and reproduction

Default tests use self-built benign processes, standard SHA-256 vectors, identical-file
copy rejection, a same-name benign image padded to the exact pinned size, budget/
cancellation checks, allowlisted report IDs and malformed catalog cases. They do
not download or execute real assistants. The ordinary native child helper and a
separate real-tool lab test are intentionally ignored in automatic discovery.

The explicit real-tool test requires GUARD_PINNED_LAB_CONSENT=yes, an exact catalog
GUARD_PINNED_LAB_RULE and an absolute GUARD_PINNED_LAB_ARTIFACT path. It hashes
and verifies the guarded file before creating a process. It creates only that
owned process suspended with a fixed --version command, observes its image, then
resumes it and waits; timeout cleanup can target only that test-owned handle.
No paid/model request, installation, user-profile scan or collector process-control
operation is performed. This suspended-image trial demonstrates live image identity,
not interactive assistant use, recall, or coverage of every installation variant.

```powershell
$env:GUARD_PINNED_LAB_CONSENT = 'yes'
$env:GUARD_PINNED_LAB_RULE = 'codex-win-x64-0.166.0-sha256-v1'
$env:GUARD_PINNED_LAB_ARTIFACT = 'C:\approved\lab\codex.exe'
try {
    cargo test --locked --offline --lib artifact::windows::tests::pinned_native_lab -- --ignored --exact --nocapture
} finally {
    Remove-Item Env:GUARD_PINNED_LAB_CONSENT
    Remove-Item Env:GUARD_PINNED_LAB_RULE
    Remove-Item Env:GUARD_PINNED_LAB_ARTIFACT
}
```

Download the exact artifact named in the compiled catalog into a consenting lab
scope and independently check its official provenance. Never substitute a copied
filename as ground truth. Keep the artifact and real reports ignored/private;
public evidence contains only reviewed status/platform/catalog summaries.
