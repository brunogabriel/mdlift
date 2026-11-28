# RFC 0004: Persistent workspace state and incremental conversion

**Status:** accepted on 2026-11-28 following the maintainer's request; implemented and locally verified with 27 workspace tests, including checkpoint recovery and UI regressions. Native rendering was inspected on Linux/X11; live uploads were not performed by the agent. Refines RFCs 0001–0003: existing Markdown is skipped by default; `--force` explicitly requests reconversion.

## 1. Problem

Reopening a converted directory should recover its Markdown, previous outcomes and remaining work. Re-running a recursive batch should upload only missing files rather than rejecting existing output. Desktop controls and text also need more usable space.

## 2. Model

The output directory is the source of truth: `.mdlift` by default, or the user's configured equivalent. Regular `.md` artifacts determine availability; an atomic, versioned `state.json` records the source root and each attempted document's running/succeeded/failed status, attempt count, timestamp, last recursive scope and last error. Existing directories without metadata are recognized through their artifacts. Missing artifacts are always pending, even if metadata reports success. A failed forced attempt preserves its old Markdown and error; ordinary runs still skip that available artifact. Input changes require Force to reconvert. No fingerprints or automatic retries are introduced.

The planner reports available and pending paths before execution. CLI `--dry-run` and desktop inspection work without credentials or uploads. A fresh run persists state before each attempt and after publication/failure; a metadata-write failure stops further uploads. Reopening the desktop discovers the nearest existing `.mdlift`, displays its generated files, pending count and retained errors. The desktop uses larger text/controls and a wider, resizable navigation panel.

## 3. Examples

- `mdlift papers -r --dry-run` lists only documents whose expected Markdown is absent.
- `mdlift papers -r` uploads those missing documents and keeps completed artifacts.
- `mdlift papers -r --force` reconverts all selected documents. `--overwrite` remains an alias for compatibility.
- Deleting `.mdlift/sub/report.md` makes `sub/report.pdf` pending on the next inspection.

## 4. Phases

1. **Implemented:** persist atomic workspace state and implement incremental planning.
2. **Implemented:** expose dry-run/force and workspace recovery through both applications.
3. **Implemented and checked:** increase desktop density scale and validate layout and recovery.

## 5. Acceptance criteria

| Scenario | Expected |
| --- | --- |
| Existing output without metadata | Recognized and skipped, with no upload |
| Recursive partial output | Only missing artifacts are scheduled; paths retain their structure |
| Force enabled | All selected supported documents are scheduled |
| Successful metadata but deleted artifact | Source becomes pending |
| Failed conversion or interruption | Persisted record remains visible on reopen; absent output remains pending |
| Forced failure with old output | Existing Markdown remains readable; failure is recorded |
| Corrupt/unsupported metadata | Clear error before uploads; metadata is not silently discarded |
| Reopen or navigate within a workspace | Root output remains associated with the source root |
| Dry run or desktop inspection | No API key required and no network conversion |
| Desktop sizing | Readable typography, consistent icons and a resizable sidebar |

The UI also reserves a 26 px line box for 16 px filenames to avoid clipped descenders. Markdown uses nearly the full reader panel width with its scrollbar on the right, rather than a narrow centered column. Its scrollbar has a transparent track and appears during scrolling, then fades.

## 6. Out of scope

Automatic retries, content hashing, automatic stale-input detection, concurrent writers, database storage and background filesystem watchers. Only one writer may use a workspace at a time. `state.json` contains local paths and diagnostics, never credentials or document bodies.

## 7. Open questions

“Forte” is interpreted as Force (explicit reconversion).
