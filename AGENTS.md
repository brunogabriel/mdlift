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

- Authorized scope is recorded in [RFC 0001](docs/rfcs/0001-document-conversion.md), [RFC 0002](docs/rfcs/0002-desktop-workspace.md), [RFC 0003](docs/rfcs/0003-desktop-presentation.md) and [RFC 0004](docs/rfcs/0004-workspace-state.md). New capabilities require a maintainer request or accepted RFC.
- Not implemented: additional providers, parallel conversion, automatic retries, Markdown editing, credential editing or platform installers.
- Validate paths, environment values and external responses at boundaries. Do not log secrets or remote response bodies.
- Check official documentation and compatibility before adding dependencies; explain their need in commit bodies when commits are requested.
- The core must not import Clap, dotenvy, Ratatui or GPUI. Applications load configuration and pass it to the core.
- The batch depends on `Converter`, not a concrete adapter. Do not add a provider registry before there is a second provider.
- The output workspace and `state.json` are authoritative; inspection must not mutate files. Default runs skip existing artifacts, and Force explicitly reconverts. Preserve root-relative paths and stop uploads if checkpoint writes fail. See `docs/specs/workspace-state.md`.
- Conversion always returns Markdown. Do not follow symlinks during discovery or publish output outside the resolved output root.
- Run directory scans, document reads and conversion on background workers. Update GPUI entities only on the UI thread.
- The desktop uses only the Tokyo Night Moon-inspired dark theme, independent of system appearance. Keep colors and density tokens in `crates/mdlift-desktop/src/theme.rs` and use the bundled Lucide icons. Do not add a theme selector or automatic light mode.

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
- `crates/mdlift-core/src/workspace.rs`: workspace discovery, metadata validation and atomic checkpoint publication.
- `crates/mdlift-core/src/converter/`: the `Converter` contract and Firecrawl adapter.
- `crates/mdlift-cli/src/main.rs`: `.env`, arguments, environment, mode selection and exit status.
- `crates/mdlift-cli/src/tui.rs`: terminal navigation; restores the terminal before batch execution.
- `crates/mdlift-desktop/src/main.rs`: configuration and GPUI lifecycle.
- `crates/mdlift-desktop/src/app.rs`: application state, navigation, progress and diagnostic reporting.
- `crates/mdlift-desktop/src/app/views.rs`: compact window layout, file rows, preview and activity panel.
- `crates/mdlift-desktop/src/theme.rs`: shared palette, typography, radii and row height.
- `crates/mdlift-desktop/src/files.rs`: directory listing, output tree and bounded Markdown reading.
- `crates/mdlift-desktop/src/worker.rs`: background conversion and progress channel.
- Persistent state consists of input documents, generated Markdown, versioned workspace metadata and local configuration. There is no database.
