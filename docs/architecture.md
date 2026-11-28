# Architecture

## Overview

mdlift is a Cargo workspace with a shared Rust library, a CLI and a GPUI Kit desktop application. Both applications configure and execute the same sequential batch. The `Converter` contract separates conversion from file discovery and publication. Only the Firecrawl adapter uses `POST https://api.firecrawl.dev/v2/parse` and extracts `data.markdown`. Batching is local; this is not Firecrawl batch scraping.

## Components

| Component | Responsibility |
| --- | --- |
| `crates/mdlift-core` | Discovery, output planning, sequential conversion, atomic writes and the Firecrawl adapter |
| `crates/mdlift-cli` | Clap configuration, `.env`, terminal browser and process exit status |
| `crates/mdlift-desktop/src/main.rs` | Desktop configuration, window creation and lifecycle |
| `crates/mdlift-desktop/src/app.rs` | GPUI state, controls, file selection, Markdown/source display and progress |
| `crates/mdlift-desktop/src/files.rs` | Shallow workspace listing, recursive generated Markdown tree and UTF-8 preview reading |
| `crates/mdlift-desktop/src/worker.rs` | Worker thread with a Tokio runtime and asynchronous progress channel |

Dependency direction is applications → core → converter contract/adapter. The core has no graphical, CLI argument or `.env` dependencies. The CLI remains the `mdlift` binary; the graphical binary is `mdlift-desktop`. Default workspace members build only core and CLI.

## Data and state

Input documents remain unchanged. Output replaces each file extension with `.md` and preserves its path relative to the input root. The default root is `.mdlift` inside an input directory or beside a single input file. Configured relative paths resolve from the working directory. Applications load `.env` without overriding process variables, then pass explicit values to the core. There is no database, migration or persistent remote job state.

The plan detects output collisions before uploading. Existing files require overwrite permission. Each successful conversion is written to a temporary file in the destination directory and published atomically. A failure preserves previous Markdown and does not stop later jobs. Conversion is sequential, without automatic retries.

The desktop always initializes GPUI Kit in dark mode before creating its window. It does not follow system appearance or expose theme selection. Desktop state is held in GPUI entities and is not persisted. Blocking directory reads and preview loading run on GPUI's background executor. Conversion runs on a dedicated thread with a Tokio runtime; an async channel delivers the plan, per-file outcome and summary to the UI thread. The UI disables conversion configuration while a batch is active, and reports unexpected worker termination if the channel closes early. Completed outputs are refreshed as files finish. Activity retains the most recent 100 outcomes for the session.

The viewer reads UTF-8 `.md` files up to 5 MB. GPUI Kit `TextView` renders Markdown; source view shows the original text. Local preview requires no credentials and performs no Firecrawl request. There is no editor or filesystem watcher.

## Boundaries and security

Arguments, environment, `.env`, files and HTTP responses are external inputs. Discovery skips hidden entries, symlinks and the output root. Output parent links escaping the resolved root are rejected before conversion. The application does not guarantee safety against hostile concurrent filesystem mutation; working directories must be controlled by the user.

API keys are held only in application/adapter memory and sensitive authorization headers. No key value appears in help, UI or logs. The production endpoint is fixed and redirects are disabled. Remote response bodies are not echoed in errors. Only `success: true` with a string `data.markdown` is accepted. Uploading documents to Firecrawl is the external data boundary.

Closing the desktop process stops in-flight work. Completed files remain; atomic publication protects a previous result if conversion has not completed. Desktop packaging and platform-specific integration are outside this iteration.

## Dependencies and compatibility

Core uses Tokio/Reqwest for I/O and HTTP, serde_json for requests/responses, Walkdir for discovery, tempfile for atomic publication and anyhow for errors. CLI uses Clap, dotenvy and Ratatui/Crossterm. Desktop uses the same core, Clap/dotenvy, GPUI Kit 0.11 and async-channel for communication between the conversion worker and the UI. GPUI Kit supplies compatible GPUI/platform/component crates and bundled icon assets through one dependency. Versions are recorded in `Cargo.lock`.

Official references: [GPUI installation](https://gpui-kit.com/docs/installation/), [getting started](https://gpui-kit.com/docs/getting-started/), [Markdown TextView](https://gpui-kit.com/component/text-view/), [Tree](https://gpui-kit.com/component/tree/) and [async-channel](https://docs.rs/async-channel/latest/async_channel/).

## Status

Implemented on 2026-11-28 following [RFC 0001](rfcs/0001-document-conversion.md) and [RFC 0002](rfcs/0002-desktop-workspace.md). All 19 workspace tests pass: HTTP multipart/errors, batch behavior, CLI configuration, desktop discovery/preview, worker progress and GPUI pointer interactions. Clippy and formatting pass. The native window was built, opened and visually inspected on Linux/X11, including rendered headings, lists, a table and a code block. CLI terminal navigation and restoration were checked with a pseudo-terminal. Live Firecrawl conversion, native Wayland rendering, macOS and Windows remain unverified.
