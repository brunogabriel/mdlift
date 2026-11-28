# RFC 0002: Shared core and GPUI desktop application

**Status:** accepted and implemented on 2026-11-28 following the maintainer's request. All 19 workspace tests pass, including 8 desktop tests for file handling, worker events and GPUI interactions. Formatting and Clippy pass. The native window was built, opened and visually inspected on Linux/X11. Live Firecrawl conversion, native Wayland rendering, macOS and Windows have not been exercised. Refines [RFC 0001](0001-document-conversion.md): the conversion contract remains unchanged; the workspace and desktop interface described here take precedence.

Presentation is refined by [RFC 0003](0003-desktop-presentation.md); its visual and diagnostics decisions take precedence.

Incremental planning and persistent metadata are refined by [RFC 0004](0004-workspace-state.md); where they differ, RFC 0004 takes precedence.

## 1. Problem

Users need to inspect generated Markdown alongside local files without leaving mdlift. CLI and desktop must share conversion behavior without coupling the core to either interface.

## 2. Model

A Cargo workspace contains `mdlift-core` (conversion and batch execution), `mdlift-cli` (the existing `mdlift` command and terminal browser), and `mdlift-desktop` (a GPUI Kit window). The desktop opens existing Markdown without credentials, lets users select conversion inputs and output, and runs the shared batch on a worker thread with a Tokio runtime. Progress is delivered back to the window; UI updates remain on the UI thread. Credentials stay in the environment or `.env`, loaded by applications rather than the core. All comments, interface text and documentation are English.

## 3. Examples

- `cargo run -p mdlift-cli -- documents -r` keeps existing CLI behavior.
- `cargo run -p mdlift-desktop -- documents` opens a desktop workspace.
- Selecting an existing `.md` file displays its rendered content and offers a source view without a network request.
- Choosing a PDF or directory and clicking `Convert` starts a sequential batch; generated files appear in the output tree and can be opened immediately.

## 4. Phases

1. **Implemented:** extract the core and preserve CLI tests.
2. **Implemented:** add the GPUI window, file browsing, Markdown preview and source view.
3. **Implemented:** connect conversion, progress and output refresh; validate and document requirements.

## 5. Acceptance criteria

| Scenario | Expected |
| --- | --- |
| CLI after extraction | Existing flags, environment configuration and conversion behavior remain available |
| Core used independently | No Clap, dotenvy, Ratatui or GPUI dependency |
| Open Markdown without a key | Local preview and source view work |
| Browse generated files | Subdirectories remain visible and selecting Markdown updates the preview |
| Conversion in progress | Window stays responsive; duplicate starts and configuration changes are disabled |
| Batch progress | Per-file success/failure and final summary reach the UI |
| Missing key | Clear indication; viewing remains available and conversion is disabled |
| Invalid file or preview | User-visible error; no silent failure |
| Worker failure | Error shown and conversion controls become available again |

## 6. Out of scope

Markdown editing, history databases, filesystem watchers, additional providers, automatic retries, credential editing and platform installers. Initial validation targets Linux; other desktop targets require separate verification.

## 7. Open questions

None needed for this version. Live Firecrawl validation still requires a key and an approved document.
