# Process inspection ownership

bdprocess calls the same list function as a Rust client. Each status read is capped at 64 KiB. Query filters the kernel name. The result keeps 1–4096 rows and reports examined, matched and skipped counts. RSS is in KiB. Missing RSS sorts last. Process enumeration spans time.

## Invariant

Read only bounded status records. Never collect argv or environment values. A PID can be reused. Distinguish unreadable rows, no matches and unavailable memory.

## Change one behavior

Start with [src/lib.rs](../src/lib.rs). Reproduce it in [tests/cli.rs](../tests/cli.rs) before changing the implementation. Run `cargo run --locked --example basic` for a small working example.

Direct sibling dependencies in the manifest — `bd-cli`, `bd-search`, `bd-ui`, `bd-terminal` and `bd-theme`. Other packages resolve through Cargo.lock.

## Interactive process browser

The [browser](../src/tui/mod.rs) owns time, modes, shortcuts and sample refresh. The [view](../src/tui/view.rs) draws an existing snapshot. Selection follows PID and kernel name as a navigation hint only. A changed identity closes details. Do not calculate rates or authorize an action from that hint.

The default `tui` feature enables bd-ui, bd-theme and bd-terminal with Linux signals. `list` and the library use the same status parser and comparison function. The [PTY test](../scripts/tui-test.py) exercises a disposable foreground application and checks that stdout stays empty. It keeps process names out of test reports.

## Current integration

The dashboard appears at 56 × 15. A separate selection pane begins at 108 columns. The compact view and list-only build remain supported. Tests cover three completion script syntaxes when the corresponding shells are installed.
