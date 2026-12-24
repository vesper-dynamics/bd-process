# Independent ownership of bd-process

**Accepted for the local development layout, 2026-12-16.**

List visible Linux processes with explicit coverage and stable ordering. Embedding this behavior in a single application would couple its tests and release policy to that host. The project therefore has an independent manifest, test entry point and history. New implementation in the Baby Dragon split.

Read only bounded status records. Never collect argv or environment values. A PID can be reused. Distinguish unreadable rows, no matches and unavailable memory.

The tradeoff is a coordinated checkout for unpublished path dependencies. A lockfile alone does not freeze a sibling directory. The overview repository records tested revisions. Verify the local contract with `./scripts/check` and the actual consumer before changing an interface.
