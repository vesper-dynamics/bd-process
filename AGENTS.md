# Working on bd-process

List visible Linux processes with explicit coverage and stable ordering.

1. Check `git status -sb`, recent commits and [HANDOFF.md](HANDOFF.md). Preserve local work.
2. Start in [src/lib.rs](src/lib.rs) and [tests/cli.rs](tests/cli.rs). Read [ownership](docs/architecture.md) when the change touches another subsystem. Keep requests narrow and examples synthetic.
3. Read only bounded status records. Never collect argv or environment values. A PID can be reused. Distinguish unreadable rows, no matches and unavailable memory.
4. Keep modules focused. Use a `//!` ownership header, Rustdoc for public APIs, blank lines between decisions and comments explaining constraints or unusual behavior. Format with Rustfmt.
5. Run `./scripts/check`. Check callers for changed behavior and document any missed coverage. Never collect credentials, personal logs or session material as test data.
6. Review the staged diff. Include `Agent:` and `Requested-by:` trailers on each commit. Keep commits local unless publishing is explicitly requested.

Next design question — Add synthetic process churn and large-directory measurements. CPU measurements need an interval and verified process identity. Do not combine independent PID samples.
