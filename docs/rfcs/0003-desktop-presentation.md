# RFC 0003: Compact desktop presentation and copyable diagnostics

**Status:** accepted on 2026-11-28 following the maintainer's request; implemented and verified. All 21 workspace tests pass, including layout and clipboard regressions. Native rendering was inspected on Linux/X11 with nested directories and long filenames. Refines [RFC 0002](0002-desktop-workspace.md) for desktop presentation.

Incremental planning and persistent metadata are refined by [RFC 0004](0004-workspace-state.md); where they differ, RFC 0004 takes precedence.

## 1. Problem

Long filenames wrap inside uniform-height generated-tree rows and overlap adjacent entries. The desktop needs a compact, coherent dark visual system and diagnostics users can copy when a batch fails, including rate-limit responses.

## 2. Model

Use a small Tokyo Night Moon-inspired palette, rounded surfaces, compact controls and the Lucide icons already bundled with GPUI Kit. Keep tree rows at a fixed height with one-line labels, ellipsis, indentation and full-path tooltips. Preserve conversion behavior. Display activity in a collapsible, selectable text panel and provide a Copy log action that copies plain text, including the current status and retained outcomes. Do not persist logs or credentials.

## 3. Examples

- A long document name remains on one line; the next row starts below it. Hover reveals the complete path.
- A failed file opens Activity; Copy log copies the status and original diagnostic text for pasting into an issue or a local note.

## 4. Phases

1. **Implemented:** apply shared colors, typography, spacing and icons.
2. **Implemented:** fix tree/workspace layout and expose copyable diagnostics.
3. **Verified:** long filenames, nested folders, clipboard behavior and native rendering.

## 5. Acceptance criteria

| Scenario | Expected |
| --- | --- |
| Long nested filenames | Fixed-height rows, ellipsis, no overlap or horizontal page overflow |
| File and folder entries | Consistent Lucide icons, indentation and selected state |
| Rate-limit or conversion failure | Existing conversion semantics; diagnostics remain visible and copyable |
| Copy log | Exact plain-text status and retained activity on the clipboard |
| Narrow supported window | Controls and panels remain within the window |
| Existing interactions | Preview/source toggles, navigation and conversion control gating continue to work |

## 6. Out of scope

Additional themes, custom icon packs, automatic retries, persistent logs, new conversion providers and Markdown editing.

## 7. Open questions

None required for this iteration.
