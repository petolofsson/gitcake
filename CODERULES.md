# Gitcake engineering rules

These rules cover all three Rust crates. Use the [Phase 0 audit](docs/audit/phase-0-baseline.md)
to find the evidence behind them and the remaining work.

## 1. Keep control flow simple

Use early returns and name decisions in the domain language. Avoid recursion
over user-controlled data. Prefer a helper once loops nest beyond two levels.
Avoid traits or crates with a single speculative use.

## 2. Bound work

Give retries a limit and return a useful error when they run out. An event or
server loop must block while idle and have a shutdown path. External process
tests need bounded waits for replies and cleanup on failure.

## 3. Give each function one job

Aim for 50 lines of logic or less. A long declarative layout or match may
stay together when splitting it would obscure the mapping. Separate parsing,
business decisions, effects and output. Split files by responsibility when
a change repeatedly touches unrelated code.

## 4. Keep rendering cheap

Draw from borrowed state. Load data outside the frame, cache derived styles and
avoid cloning slices, spawning Git or reading files in render functions. Budget
for widget and text construction. Measure large-list costs before adding caches
that can go stale. Selection and rendering must agree about ordering and visibility.

## 5. Make failure visible

Propagate recoverable errors with context. Include the operation and relevant
path or ID. Report partial success, especially when staging or pushing fails.
Keep JSON and MCP stdout clean. A partial list needs a warning. Explain any
deliberately ignored cleanup error. Production code must avoid `unwrap()`,
`expect()` and panics on external input. Test assertions should explain what failed.

## 6. Keep state local

Keep terminal state in `App`, short-lived values near their use and mutations
inside the owning module. No mutable globals or unsafe Rust. Tests must use
temporary directories, local identities and local remotes. Set environment on
child processes. Never change process-wide user configuration from a parallel test.

## 7. Validate at the boundary and protect files

Validate external IDs, paths, file kinds, frontmatter and command input. Resolve
one unambiguous slice across all type folders before a mutation. Reject unsafe
links and collisions. Take the repository guard, reread, apply the requested
fields and publish a complete file from the same directory. Use exclusive
creation for new IDs. Recheck stale editor saves and preserve conflicting drafts.

Preflight migrations, verify new files and remove only verified sources.
Never recursively clean up a user directory. Add a regression test for every
file-format change and document any conversion or loss of fidelity.

## 8. Verify changes

Start a refactor with a characterization test. Reproduce a defect with a test
before fixing it. Exercise failure paths as well as success. Keep test modules
in `tests.rs` or `tests/` so coverage measures production code. Explain lint
exceptions locally and keep the lockfile in sync. Run these checks from the root.

```sh
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
cargo build --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python3 scripts/coverage.py
cargo audit
cargo deny check sources
cargo machete core tui mcp
```

Coverage requires Python 3 and the matching `rustup component add llvm-tools-preview`.
CI enforces 60% workspace line coverage. Protect critical behavior with named tests
even when the total passes. Dependency checks require `cargo-audit`, `cargo-deny`
and `cargo-machete`. Review advisories and justify dependency or lockfile changes.

## 9. Keep the product independent

`gitcake-core` owns the file format, identities, validation, mutations and Git.
Keep UI, CLI parsing and MCP dependencies in the adapters. Keep the CLI and
TUI in one binary. The standalone workflow requires neither an agent nor a
tracker. Gitcake must never write to Brainy. Follow [ADR 0007](docs/adr/0007-brainy-boundary.md).

## 10. Keep Git explicit

Opening a repository must never pull, commit or push. Initialization may commit
its config after an explicit request. Local actions can stage their affected
paths. Only an explicit Pull, Push, sync or confirmed prompt may change remote
state or integrate remote work. Reject unrelated staged paths and preserve
local work on failure. Never force-push or reset to recover automatically.

Do not add AI attribution or co-author trailers to commits.
