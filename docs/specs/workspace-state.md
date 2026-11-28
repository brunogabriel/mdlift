# Workspace state format

**Status:** version 1 implemented on 2026-11-28 under [RFC 0004](../rfcs/0004-workspace-state.md). Local tests cover incremental planning, recovery, forced failures, metadata validation and read-only inspection. Live uploads are not part of these tests.

## Location and authority

The default workspace is the nearest existing `.mdlift` directory beside or above the selected input. If none exists, conversion creates `.mdlift` inside the selected directory or beside a selected file. An explicit output path takes precedence. A configured output directory uses the same state format; reopening it requires the same output configuration.

Generated Markdown and `state.json` are authoritative together. A regular Markdown artifact means the document is available. An absent artifact means it is pending, even if a previous record says `succeeded`. Existing output without metadata is supported. Source modifications are not automatically detected; use Force to reconvert.

Inspection is read-only: opening a folder, refreshing, and CLI `--dry-run` do not create the output directory or state file. Runtime state is created only when conversion starts.

## JSON version 1

```json
{
  "version": 1,
  "source_root": "/home/user/documents",
  "recursive": true,
  "files": {
    "sub/report.pdf": {
      "status": "failed",
      "attempts": 1,
      "updated_at": 1795824000,
      "error": "Firecrawl HTTP 429: rate limit reached; try again later"
    }
  }
}
```

| Field | Meaning |
| --- | --- |
| `version` | Schema version; only `1` is accepted |
| `source_root` | Absolute source directory associated with this output root |
| `recursive` | Scope of the last conversion; the desktop restores it when reopening |
| `files` | Map keyed by source paths relative to `source_root`; absolute paths and parent traversal are rejected |
| `status` | `running`, `succeeded` or `failed` for the latest recorded attempt |
| `attempts` | Count incremented before each file attempt, including local validation failures; imported existing artifacts may have zero |
| `updated_at` | Unix timestamp in seconds |
| `error` | Latest sanitized diagnostic, or `null`; no remote response body, key or document content |

The format stores the latest outcome per source, not an unbounded event history. Existing records outside a selected subdirectory remain intact when converting a subset. The source root is preserved so nested selections keep their original relative output paths.

## Execution and recovery

1. Discover supported sources and validate output collisions and state before uploads.
2. Skip available artifacts unless Force is enabled; schedule absent artifacts.
3. Create the output root when execution begins and import existing artifacts into metadata when needed.
4. Publish `running` atomically before attempting a file.
5. Convert and publish the Markdown atomically, then publish `succeeded` or `failed` and its diagnostic.
6. Stop further uploads if state cannot be saved.

Each state replacement uses a temporary file in the output directory and an atomic rename. A `running` record surviving a stopped process is displayed as interrupted. Missing output is scheduled on the next explicit run. If a forced attempt fails or is interrupted while an older Markdown exists, that artifact remains available; its failed/interrupted attempt stays visible and another Force run is required to replace it.

Corrupt JSON, unsupported versions and mismatched source roots are errors before uploads. Metadata is never silently discarded. Only one writer may use a workspace at a time; cross-process coordination and relocation of source roots are outside version 1.
