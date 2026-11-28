# mdlift

Convert local documents to Markdown with Rust and Firecrawl. Use the command line for automation or the GPUI desktop application to browse files and read generated Markdown.

## Workspace

| Crate | Responsibility |
| --- | --- |
| `mdlift-core` | Converter contract, Firecrawl adapter, discovery, batch planning and atomic output |
| `mdlift-cli` | The `mdlift` command and Ratatui file browser |
| `mdlift-desktop` | GPUI Kit application with local browsing, rendered Markdown, source view and conversion progress |

Both applications use the same core. Core and CLI are the default workspace members, so terminal builds do not compile graphical dependencies.

## Setup

Use Rust 1.92 or newer and Cargo. In the repository root:

```bash
cp .env.example .env
cargo install --path crates/mdlift-cli
```

Set `FIRECRAWL_API_KEY` in `.env` or export it in your shell. `.env`, its local variants and the default `.mdlift/` output are ignored by Git. The key is never displayed. Existing Markdown can be read in the desktop application without a key.

## Desktop

```bash
cargo run -p mdlift-desktop
cargo run -p mdlift-desktop -- ./documents
cargo run -p mdlift-desktop -- ./documents/result.md
cargo run -p mdlift-desktop -- ./documents --recursive --output ./markdown
```

The desktop uses [GPUI Kit](https://gpui-kit.com/) with a fixed dark theme, regardless of the system appearance. Native libraries and a graphical session are required; see the [official installation guide](https://gpui-kit.com/docs/installation/) for platform requirements. On Linux, GPUI needs a working Vulkan driver and Wayland or X11, plus development libraries for Fontconfig, Wayland, xkbcommon and X11/XCB. A terminal without a graphical display can still run the CLI. macOS and Windows have not been validated for this project.

- Use **File...** or **Folder...** to choose an input, or type its path and click **Open**.
- Browse **Workspace** to navigate directories and select files. **Parent** moves up one level.
- Choose or type an output path. Leave it blank to use `.mdlift` inside the input directory, or next to an input file.
- Enable **Recursive** to include subdirectories and **Overwrite** to replace existing Markdown.
- Click **Convert** to start a sequential batch. Progress and individual errors appear in the window while it stays responsive.
- Open **Generated** to browse the output tree. Click a `.md` file to read it, then **Show source** to inspect its original Markdown.
- **Refresh** reloads the visible directories, including the configured output. There is no filesystem watcher.

Preview supports UTF-8 `.md` files up to 5 MB. This limit only applies to viewing; larger generated files are still saved. This is a read-only viewer, not an editor. Closing the application during conversion stops the process; completed files remain and the current file is published only after successful conversion.

## CLI

```bash
# Convert one file to ./documents/.mdlift/contract.md
mdlift ./documents/contract.pdf

# Convert files directly inside a directory
mdlift ./documents

# Include subdirectories and choose the output root
mdlift ./documents --recursive --output ./markdown

# Open the terminal browser
mdlift
mdlift --tui ./documents

# Configure a non-interactive run through the environment
FIRECRAWL_API_KEY=fc-YOUR-KEY MDLIFT_PATH=./documents MDLIFT_RECURSIVE=true mdlift

mdlift --help
```

In the terminal browser, use Up/Down to select, Enter to open a directory or convert a file, Left/Backspace to go back, `c` to convert the current directory, `r` to toggle recursion and `q`/Esc to quit. It shows the path, output and key availability. Conversion restores the terminal and reports progress per file. Configure credentials and output before opening the browser.

## Configuration

| Variable | Argument | Default |
| --- | --- | --- |
| `FIRECRAWL_API_KEY` | None | Required for conversion |
| `MDLIFT_PATH` | `[PATH]` | Current directory; CLI opens its terminal browser |
| `MDLIFT_OUTPUT` | `-o`, `--output` | `.mdlift` inside the input directory, or beside an input file |
| `MDLIFT_RECURSIVE` | `-r`, `--recursive` | `false` |

Precedence: arguments > process environment > `.env` > defaults. Applications look for `.env` in the working directory and its ancestors. Variables already present in the process are preserved, including empty values. Relative paths are resolved from the working directory. UI selections apply to the current desktop session and are not saved to `.env`.

The CLI uses `--overwrite` to replace existing Markdown. To disable recursion inherited from the environment in a CLI run, use `MDLIFT_RECURSIVE=false`.

`documents/sub/report.pdf` becomes `documents/.mdlift/sub/report.md`. Files such as `report.pdf` and `report.docx` in the same input directory cause an output collision before any uploads. The output root cannot be the input itself or one of its ancestors.

## Formats and operation

The adapter accepts the formats documented by [Firecrawl Parse](https://docs.firecrawl.dev/api-reference/endpoint/parse): PDF, HTML/HTM/XHTML, DOC/DOCX/DOCM, ODT/ODS/ODP, RTF, XLS/XLSX/XLSM/XLSB, PPT/PPTX/PPTM, EPUB and CSV. The local limit is 50 MB per file. Directory conversion excludes unsupported files, hidden files/directories, symbolic links and the output root. An explicitly provided file must have a supported format.

Each document is uploaded independently to Firecrawl. Conversion needs network access, account permissions and credits. There are no automatic retries; rerunning a file may incur another charge. Individual failures do not stop the batch. The CLI exits with code 1 if any file fails; the desktop reports the summary and failed files. Planning rejects collisions and existing output unless overwrite is enabled. Temporary files and atomic publication preserve previous output if conversion fails.

## Development

```bash
cargo fetch
cargo run -p mdlift-cli -- --help
cargo test -p mdlift-core -p mdlift-cli
cargo test -p mdlift-core --test batch
cargo test -p mdlift-core --test batch non_recursive_batch_and_single_file_default_output
cargo test --workspace -j 4
cargo fmt --all --check
cargo clippy --workspace --all-targets -j 4 -- -D warnings
cargo build -p mdlift-desktop -j 4
cargo build -p mdlift-cli --release
```

The first desktop build compiles a substantial native dependency graph. `-j 4` limits concurrent compiler processes; adjust it to available memory. HTTP tests start a local mock server and require local sockets, but no real API key.

Read [AGENTS.md](AGENTS.md), [architecture](docs/architecture.md), [glossary](GLOSSARY.md), [conversion RFC](docs/rfcs/0001-document-conversion.md) and [desktop RFC](docs/rfcs/0002-desktop-workspace.md). To add a provider, implement `Converter` in `crates/mdlift-core/src/converter/` and select it in application startup. The batch does not depend on Firecrawl types.

**Validation status (2026-11-28):** all 19 workspace tests pass, including local HTTP mocks, CLI configuration, desktop file/preview handling, batch progress and GPUI interaction tests. Formatting and Clippy pass. The native desktop was built, opened and visually checked on Linux/X11 using sample Markdown with headings, lists, a table and a code block. Terminal navigation and restoration were checked with a pseudo-terminal. Live Firecrawl conversion, native Wayland rendering, macOS and Windows have not been exercised.
