# bd-process

List visible Linux processes with explicit coverage and stable ordering.

bdprocess calls the same list function as a Rust client. Each status read is capped at 64 KiB. Query filters the kernel name. The result keeps 1–4096 rows and reports examined, matched and skipped counts. RSS is in KiB. Missing RSS sorts last. Process enumeration spans time.

## Try it

Use Rust 1.100.1 on Linux. Keep local dependencies in sibling directories. Direct siblings — `bd-cli`, `bd-search`, `bd-ui`, `bd-terminal` and `bd-theme`. Each sibling has its own lockfile and lists its dependencies in turn. The [project guide](../baby-dragon/README.md) can print the complete checkout set.

```sh
cargo run --locked --example basic
cargo test --locked --all-features
./scripts/check
```

Read the [working example](examples/basic.rs), [architecture](docs/architecture.md) or [current checkpoint](HANDOFF.md). Run `cargo doc --locked --no-deps --all-features` for the public API.

## Contract

Read only bounded status records. Never collect argv or environment values. A PID can be reused. Distinguish unreadable rows, no matches and unavailable memory.

## bdprocess

```sh
cargo build --locked --release
./target/release/bdprocess --describe
./target/release/bdprocess list --sort memory --limit 10
./target/release/bdprocess list --filter "^system" --format json
```

Plain output uses tab-separated columns. JSON includes `rows`, `examined`, `matched` and `skipped`. A successful empty filter result has zero matches. Failure to read any process returns status 1. Invalid options return 2. A closed pipe is a normal exit.

## Interactive process browser

```sh
./target/release/bdprocess tui
./target/release/bdprocess tui --paused --theme matrix --sort pid --filter '^system'
./target/release/bdprocess tui --interval 1000
```

The default view samples every two seconds in descending RSS order. Use a 250–60000 ms interval. The header shows the sample number, position within matches, retained rows and skipped records. Bars compare resident memory with the largest sampled RSS. A dash means unavailable. RSS includes shared pages. This view never sends signals to processes or reads their arguments.

| Keys | Action |
| --- | --- |
| `/`, Enter, Esc | Edit the kernel-name filter, keep it, or restore the prior filter and focus. Esc in the table clears it. |
| Ctrl+U, Backspace | Clear or remove a grapheme. Paste is a single edit. |
| ↑ ↓, `j k`, PgUp PgDn, Home End | Move through results. Enter opens details. |
| `s` or Tab | Cycle RSS, PID and name order. Fuzzy relevance takes precedence. |
| Space, `r` | Pause or resume, refresh once even when paused. |
| `t`, `?`, `q` | Cycle theme, show keys, quit. Ctrl+C also quits while editing. |

Try `bprc` for fuzzy matches, `^bdprocess$` for an exact name or `~80 python` for a similarity threshold. Filters and sorting apply to up to 4096 retained records. A partial sample shows retained/examined counts. Refresh to sample again in the new order. For larger sets `list --filter` tests each record before retaining rows.

The interactive command requires a terminal on stdin and stderr. It leaves stdout empty. Set `NO_COLOR=1` for monochrome. Use `cargo build --locked --release --no-default-features` to build the list-only variant without the display stack. Cargo still resolves optional sibling manifests.

## Screen sizes and pipelines

At 56 × 15 the browser frames the summary, filter and results. At 108 columns it adds a selection pane with the current process and relative RSS. Smaller screens retain compact controls. Scroll with the wheel or use the keyboard. All views share one sample and selection.

```sh
./target/release/bdprocess --schema
./target/release/bdprocess --examples
./target/release/bdprocess --completions zsh
./target/release/bdprocess list --sort memory --limit 5 --format table
./target/release/bdprocess list --filter '^sys' --format jsonl
./target/release/bdprocess list --format raw
```

`--format json` preserves the full report including coverage. `jsonl` returns one row per line, `table`, `csv` and `tsv` include a header, and `raw` emits only PIDs. The row schema describes individual records. Names and PIDs may be private. Treat CSV values as text on import. Use `--capabilities` and `--man` for command discovery.

## Rendering cost

The interactive browser reuses a `bd_ui::surface::Surface` and presents borrowed rows. A 500 × 150 terminal is supported within the default cell budget. Larger displays exceeding 262,144 cells use a bounded fallback. Repainting, sorting and resizing reuse the current process snapshot. The refresh timer and explicit refresh own sampling. The list-only build keeps its independent dependency graph.
