# Change history

## 0.5.0-dev · 2026-12-17 · unreleased

Reuse cell buffers and borrowed screen rows. Test a 500 × 150 display and an identical redraw while preserving list-only operation.

Use framed responsive panels with a wide selection pane and wheel navigation. Add a row schema, richer discovery and five batch formats while retaining existing plain and JSON output.

## 0.5.0-dev · 2026-12-16 · unreleased

- Added a read-only live process table with fuzzy filtering, snapshot controls, theme switching and PTY tests. The list-only build omits the display stack.

New implementation in the Baby Dragon split.

bdprocess calls the same list function as a Rust client. Each status read is capped at 64 KiB. Query filters the kernel name. The result keeps 1–4096 rows and reports examined, matched and skipped counts. RSS is in KiB. Missing RSS sorts last. Process enumeration spans time.
