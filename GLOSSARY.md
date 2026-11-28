# Glossary

| Term | Meaning |
| --- | --- |
| Adapter | An implementation of `Converter` for a service; initially Firecrawl. |
| Batch | A local list of files planned before uploads begin; each document uses an independent request. |
| Converter | Contract that reports support for a file and returns its Markdown content. |
| Core | Shared conversion library, independent of command-line and desktop interfaces. |
| Generated files | Markdown documents under the configured output root, available in the desktop output tree. |
| Input | A single file or directory selected by the user. |
| Job | One input file and its output path within a batch. |
| Output | Root of generated Markdown files; defaults to `.mdlift` inside the input directory or beside a single input file. |
| Preview | Read-only rendering of an existing Markdown file; opening it does not request conversion. |
| Recursion | Inclusion of files in input subdirectories. |
| Source view | Display of the original Markdown text rather than its rendered appearance. |
| Workspace | The Cargo collection of application/library crates; in the desktop browser, the local directory currently being browsed. |
