# bd-process checkpoint · 2026-12-17

Reuse cell buffers and borrowed screen rows. Test a 500 × 150 display and an identical redraw while preserving list-only operation.

The dashboard appears at 56 × 15. A separate selection pane begins at 108 columns. The compact view and list-only build remain supported. Tests cover three completion script syntaxes when the corresponding shells are installed.

**Development branch.** List visible Linux processes with explicit coverage and stable ordering.

Read [src/lib.rs](src/lib.rs) and [tests/cli.rs](tests/cli.rs) for the current contract. Use `./scripts/check` for formatting, type checks, Clippy, tests, Rustdoc and the example. The ecosystem [verification record](../baby-dragon/HANDOFF.md) distinguishes exercised paths from pending work.

Use [tui/mod.rs](src/tui/mod.rs) for input and sampling, [tui/view.rs](src/tui/view.rs) for columns and [tui-test.py](scripts/tui-test.py) for the real PTY. Run `./scripts/check`, then `cargo build --locked --release`.

**Next investigation.** Measure large-directory latency under process churn. CPU measurements need an interval and verified process identity. Do not combine independent PID samples.
