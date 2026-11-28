# RFC 0001: Local document conversion to Markdown

**Status:** accepted on 2026-11-28 following the maintainer's request; CLI, terminal browser, adapter and batch implemented. All 11 core/CLI automated tests pass. Terminal navigation, recursion toggle, missing-key behavior and restoration were verified with a pseudo-terminal on 2026-11-28. Live Firecrawl conversion has not been exercised. [RFC 0002](0002-desktop-workspace.md) refines the workspace structure and adds a desktop application; where they differ, RFC 0002 takes precedence.

Incremental planning and persistent metadata are refined by [RFC 0004](0004-workspace-state.md); where they differ, RFC 0004 takes precedence.

## 1. Problem

Convert a file or directory of documents to Markdown while preserving organization, using either command-line input or interactive selection.

## 2. Model

The CLI and Ratatui browser produce the same input for a local sequential batch. The batch discovers supported files, plans output paths and uses the `Converter` contract. Only the Firecrawl adapter knows HTTP, authentication, formats and remote responses. The key comes from the environment or `.env`. Arguments override process variables, which override `.env` and defaults.

## 3. Examples

`mdlift documents -r` converts `documents/sub/contract.pdf` to `documents/.mdlift/sub/contract.md`. `mdlift contract.pdf -o markdown` writes `markdown/contract.md`. `mdlift` opens the browser in the working directory; `mdlift --tui documents` starts in that directory. The browser reports a missing key and allows exiting without conversion.

## 4. Phases

1. **Implemented:** CLI, adapter and batch with local tests.
2. **Implemented:** file browser, documentation and terminal verification.

## 5. Acceptance criteria

| Scenario | Expected |
| --- | --- |
| Supported file | Authenticated multipart; only `data.markdown` is saved as `.md` |
| Recursive directory | Subdirectories preserved; output, hidden entries and links excluded |
| Non-recursive directory | Only files directly inside the input directory |
| Custom output | Files written under the configured root |
| Same stem with different extensions | Batch rejected before uploading files |
| Existing output | Rejected without `--overwrite` |
| One document fails | Later documents continue and the command exits nonzero |
| Missing key | CLI reports an error; browser indicates unavailability |
| Invalid HTTP or missing Markdown | Error without writing JSON or exposing credentials |
| Browser selection | Enter opens a directory or converts a file; `c` converts the current directory; `r` toggles recursion |

## 6. Out of scope

Additional providers, parallel conversion, automatic retries, credential editing in the browser, batch resumption and databases. Files over 50 MB are rejected. URL conversion is not supported.

## 7. Open questions

None required for this version. Live Firecrawl validation requires a valid key and test document.
