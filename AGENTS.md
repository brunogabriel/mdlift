# Guidelines for development agents

This is the single instruction file for every coding agent in this repository, adapted from `/home/bruno/Documents/workspace/agent-docs-template`. Do not duplicate it in tool-specific files.

@/home/bruno/.codex/RTK.md

mdlift is a Rust workspace for converting local documents to Markdown. The CLI and GPUI desktop app share `mdlift-core`; only the Firecrawl adapter knows the remote API. All comments, interface strings and documentation must be English.

## Read first

- Read [README.md](README.md), [architecture](docs/architecture.md) and [GLOSSARY.md](GLOSSARY.md) before changing project foundations.
- Read the relevant RFC, ADR or spec in `docs/` before changing that area.
- Update terminology, examples and affected documentation with the code that changes them.
- When documents disagree, trust the code and the most recent accepted document, and report which document is stale.

## How we work

Record decisions before or with the code, using the lightest form that fits:

| Change | Record |
| --- | --- |
| Fix, refactor or detail within an existing design | Code, meaningful tests and affected documentation |
| Hard-to-reverse decision with a real trade-off | ADR |
| New capability with multiple parts or a boundary/acceptance change | RFC first; ADR only if a decision warrants it |
| Format, API or security rules | Spec |
| Using a capability | Guide; the README is enough for initial usage |

- Copy `docs/rfcs/0000-template.md` and `docs/adr/0000-template.md` for sequentially numbered documents starting at `0001`.
- Do not rewrite decision history. A later document names what it supersedes, and the earlier document links to it. Language corrections may preserve the same decision.
- Distinguish implemented behavior, automated verification and live service validation. Update status lines when verified.
- Keep code, tests and documentation for a change together. Do not create empty directories, registries or future placeholders.
- Run focused tests and required checks. Never weaken tests to make them pass.

## Commits and branches

- Do not commit, push, merge or open a PR unless asked. No additional branch policy has been defined.
- When requested, commits use English Conventional Commits, an imperative verb and a subject under 72 characters.
- Include only files belonging to the change. Never stage secrets, local settings or generated output. Do not add AI attribution trailers.

## Scope and boundaries

- Authorized scope is recorded in [RFC 0001](docs/rfcs/0001-document-conversion.md) and [RFC 0002](docs/rfcs/0002-desktop-workspace.md). New capabilities require a maintainer request or accepted RFC.
- Not implemented: additional providers, parallel conversion, batch resumption, automatic retries, Markdown editing, credential editing or platform installers.
- Validate paths, environment values and external responses at boundaries. Do not log secrets or remote response bodies.
- Check official documentation and compatibility before adding dependencies; explain their need in commit bodies when commits are requested.
- The core must not import Clap, dotenvy, Ratatui or GPUI. Applications load configuration and pass it to the core.
- The batch depends on `Converter`, not a concrete adapter. Do not add a provider registry before there is a second provider.
- Conversion always returns Markdown. Do not follow symlinks during discovery or publish output outside the resolved output root.
- Run directory scans, document reads and conversion on background workers. Update GPUI entities only on the UI thread.
- The desktop uses only the dark theme, independent of system appearance. Do not add a theme selector or automatic light mode.

## Commands

Run in the repository root, prefixed with `rtk` as required by local instructions:

```bash
rtk cargo fetch
rtk cargo run -p mdlift-cli -- --help
rtk cargo run -p mdlift-desktop
rtk cargo test -p mdlift-core -p mdlift-cli
rtk cargo test -p mdlift-core --test batch
rtk cargo test -p mdlift-core --test batch non_recursive_batch_and_single_file_default_output
rtk cargo test --workspace -j 4
rtk cargo fmt --all --check
rtk cargo clippy --workspace --all-targets -j 4 -- -D warnings
rtk cargo build -p mdlift-desktop -j 4
rtk cargo build -p mdlift-cli --release
```

Tests do not need a real key. HTTP tests use an ephemeral local server and need local sockets. Live conversion requires network access and `FIRECRAWL_API_KEY`, and consumes credits. Native desktop validation requires graphical system libraries, a Wayland or X11 session and a working Vulkan driver on Linux. Ask for sandbox escalation when needed rather than bypassing it.

## Architecture map

- `crates/mdlift-core/src/batch.rs`: discovery, output planning, sequential execution and atomic writes.
- `crates/mdlift-core/src/converter/`: the `Converter` contract and Firecrawl adapter.
- `crates/mdlift-cli/src/main.rs`: `.env`, arguments, environment, mode selection and exit status.
- `crates/mdlift-cli/src/tui.rs`: terminal navigation; restores the terminal before batch execution.
- `crates/mdlift-desktop/src/main.rs`: configuration and GPUI lifecycle.
- `crates/mdlift-desktop/src/app.rs`: window state, controls, browsing and progress display.
- `crates/mdlift-desktop/src/files.rs`: directory listing, output tree and bounded Markdown reading.
- `crates/mdlift-desktop/src/worker.rs`: background conversion and progress channel.
- Persistent state consists only of input documents, generated Markdown and local configuration. There is no database.
