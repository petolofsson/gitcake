# Phase 0 engineering audit

**12 December 2026 · Linux x86-64 · rustc 1.96.0 · Git 2.56.1**

## Assessment

The three-crate design is worth keeping. A dedicated Markdown checkout,
one shared Rust core and two thin executables are enough to support both a
practitioner and an agent. The main obstacle to daily use is confidence that
one action will preserve everyone else's work. Start Phase 1 with lossless
edits and refresh of stale views. Defer tracker and decision integrations.

The baseline was the working tree at `1b30a0d` with the earlier desktop removal
already applied. It comprised 6,072 lines of Rust across `core`, `tui` and `mcp`.
A checkout of that commit alone would include different workspace members.
Numbers below use the original sources before formatting or moving tests.
The audit covered code, tests, manifests, lockfile, CI, product docs and ADRs.

## Baseline and outcome

| Measure | Before | After Phase 0 |
|---|---|---|
| Format check | Failed across the workspace | Pass |
| Locked check, build, Clippy with warnings denied | Pass | Pass with all targets checked and linted |
| Tests | 58 core, 0 terminal/CLI, 0 MCP | 71 core, 12 terminal/CLI, 3 MCP. All 86 pass |
| LLVM report, mapped lines | 1,076 / 4,363 (24.66%), including inline tests | 3,839 / 5,889 (65.19%), excluding tests |
| Production lines in LCOV export | 508 / 3,576 (14.21%) | 3,741 / 5,656 (66.14%) |
| RustSec lockfile scan | 4 vulnerabilities, 5 warnings | 0 vulnerabilities, 1 warning |
| CI on main and PRs | Build, test and default Clippy targets | Format, check, build, lint, test, coverage and dependencies |

For the comparable LCOV row, count nonzero `DA` records over all production
`DA` records. Exclude dependency, generated and test paths. In the baseline
also exclude the inline test modules beginning at `git.rs:163`, `repo.rs:587`
and `task_file.rs:253`. LCOV counts source lines differently from LLVM's
summary when code has multiple mappings. CI uses the LLVM summary only.
Before Phase 0, the entire terminal crate, server and cake codec had zero
measured coverage.

## Findings in priority order

Severity reflects likely impact. Critical means loss of user data or changes
outside the intended checkout. High includes unintended publication, stale
overwrites and broken workflows. Medium concerns maintainability, performance
and diagnosis. Low covers smaller inconsistencies. File references describe
the baseline where code has since moved.

| Severity | Evidence and consequence | Phase 0 response |
|---|---|---|
| Critical | `core/src/repo.rs` migration skipped bad files and duplicate destinations, then recursively deleted discovered user directories, including unrelated content. It committed the current index. | Validate transfers before writing, create exclusively, verify all destinations, compare before removing individual sources and leave commits to the user. Regression fixtures cover malformed files, duplicate IDs, unrelated files and unchanged HEAD. |
| Critical | ID lookup joined external strings to folder paths. A traversal ID could delete a sibling Markdown file. Folder symlinks redirected creation. `git.rs` also fell back to unlinking after any failed `git rm`. | Validate IDs and file kinds, search all type folders and require confirmed untracked status before filesystem deletion. Tests cover traversal, links, duplicate paths and a busy index. |
| High | In-place rewrites and cached editor state let a later save replace newer work. The original task and cake serializers also disagreed on escaping. | Guard repository mutations, reread, publish through temporary siblings, share quoting, check editor state on save and retain conflicting drafts. Unknown fields still need Phase 1. |
| High | Startup pulled despite Rule 10. Push could include unrelated staged paths. Cake-only edits escaped quit detection. | Keep network actions explicit, check staged paths, include cakes and test two clones with a rejected push. See [ADR 0009](../adr/0009-local-writes-and-explicit-git.md). |
| High | No tests exercised command parsing, wire compatibility, key dispatch or terminal output. Empty assignment search could release a slice. An unavailable cake hid attached slices. | Exercise actual executables and in-memory terminal frames. Keep orphan slices selectable, retain readable cakes and surface bad input. |
| High | The lockfile matched advisories for `serde_json` and `rmcp`. The latter concerned an HTTP client while this server uses stdio. | Update affected dependencies and exercise the protocol after the major SDK upgrade. See dependency review below. |
| Medium | `tui/src/app.rs` (1,576 lines) mixed setup, editing and navigation. `ui.rs` (1,469) combined all screens. `repo.rs` (942 including tests) mixed queries, writes and conversion. CLI and server repeated patch rules. | Split by screen and responsibility, move tests out of production files and share patch construction. The three entry modules are now 437, 628 and 308 lines respectively. |
| Medium | The event loop redrew every 100 ms while idle. Frames recomputed styles and cloned task bodies. Grouped traversal repeatedly scans collections. | Block on terminal events, cache the theme and borrow tasks. This is a structural improvement. No latency or throughput benchmark was run. |
| Low | Help and docs disagreed about pull on open, assignment, CLI and MCP tools. Formatting noise obscured review. | Align user docs with tested behavior, format all crates and enforce formatting in CI. |

## Module ownership

Keep these boundaries when adding behavior. A file split should make a specific
change easier to reason about.

| Area | Responsibility |
|---|---|
| `core/src/models/`, `error.rs` | Domain types, patch semantics and errors |
| `core/src/repo.rs`, `repo/{paths,mutations,migration}.rs` | Repository access, unique IDs, guarded operations and v1 conversion |
| `core/src/storage.rs`, `task_file.rs`, `cake_file.rs` | Filesystem publication, YAML and Markdown codecs |
| `core/src/git.rs` | System Git, status, index checks and process failure reporting |
| `tui/src/app.rs`, `app/` | Screen state, event dispatch, selection, transitions and editor lifecycle |
| `tui/src/ui.rs`, `ui/`, `config.rs` | Shared presentation, individual screen renderers and preferences |
| `tui/src/cli.rs`, `cli/{args,output}.rs` | Command dispatch, clap and presentation |
| `mcp/src/{main,args}.rs` | Stdio protocol, schema and adapter errors |

## Test strategy and quality gates

Use [Rule 8](../../CODERULES.md#8-verify-changes) for the full command list.
Start with a focused test, then run the workspace. Keep fixtures disposable.
No round trip to a hosted remote, tracker or Brainy is needed.

| Test target | Purpose |
|---|---|
| `cargo test --locked -p gitcake-core --lib` | Original parsing, lifecycle, migration and Git examples |
| `cargo test --locked -p gitcake-core --test integrity` | Real Markdown, invalid inputs, competing updates, staging failures, local bare remote and two clones |
| `cargo test --locked -p gitcake-tui --bin gitcake` | Synthetic keys, Ratatui TestBackend, narrow terminals, confirmations and injected editor outcomes |
| `cargo test --locked -p gitcake-tui --test cli` | Real CLI, JSON, stderr, status codes, explicit clearing of fields and missing remote |
| `cargo test --locked -p gitcake-mcp --test stdio` | Real JSON-RPC handshake, tool discovery and calls, invalid requests, invalid config and EOF |

`tests/support/mod.rs` provides temporary Git identities, directories and child
environments. Run with `GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1` to
isolate Git in integration tests linked against the normal core library.
CI sets both. The tests use barrier synchronization for competing patches,
injected editor callbacks and bounded waits for MCP replies.

`python3 scripts/coverage.py` runs instrumented tests including child binaries,
merges fresh profiles and fails below **60%** production line coverage.
This leaves about five points for compiler and mapping variation. Review
new uncovered behavior even above the floor. Raise the minimum as event and
error paths gain tests. The final run covered 98% of storage lines, 90% of
repository mutations and 86% of server lines. Interactive setup, dialog
branches and real terminal restoration still need attention.

Evaluated `cargo-llvm-cov` as a possible wrapper. It was unavailable locally.
The checked-in script uses the matching Rust LLVM tools and Python 3 so the
same measurement runs locally and in CI. LLVM 22 reported four mismatched
profiles. Its diagnostic dump identified only excluded `hashbrown` and
`foldhash` functions. Hosted Actions and other operating systems were not run.

## Dependency review

- The original lockfile matched RUSTSEC-2026-0462 for `rmcp` 1.7.0 and
  RUSTSEC-2026-0649, 0650 and 0659 for `serde_json` 1.0.150. The new lockfile
  resolves `rmcp` 3.13.0 and `serde_json` 1.0.157. Adapted the server API and
  tested every exposed tool. Updated `anyhow`, `rustix` and `tokio`. Updating
  `ratatui-core` to 0.1.2 brought in `lru` 0.18.5.
- Removed the unused core JSON dependency. `tempfile` now provides same-directory
  writes and editor drafts. `cargo machete core tui mcp` found no unused direct
  dependencies. `cargo deny --offline check sources` passed with default source
  rules. This check covers sources only.
- `cargo audit --no-fetch` scanned 295 locked dependencies using the local
  RustSec checkout dated 2026-12-11. The sandbox prevented locking the crates.io
  index, limiting yanked-package checks. CI runs an online audit. The remaining
  warning is RUSTSEC-2026-0543 for unmaintained `chrono` 0.4.44. The advisory
  lists no fixed upgrade. No advisory was suppressed.

## Remaining debt in delivery order

| Priority | Risk | Next proof of completion |
|---|---|---|
| High · Phase 1 | Whole-file serialization drops unmodeled YAML and trims Markdown. Editor comparison sees modeled values only. No live local refresh. | Golden files retain unfamiliar fields, whitespace and body bytes on unrelated edits. Cross-interface conflict tests recover base, draft and latest content. Refresh by ID without pulling. |
| High · Phase 1 | An interruption after publishing some migration destinations can leave duplicate copies. A directory lock coordinates cooperating local writers only. | Inject failures between publication and cleanup. Prove a safe restart or explicit recovery with no lost source. Exercise external edits during save. |
| Medium · Phase 2 | Network calls hold the write guard. Push stages whole managed folders and a rejection can leave a local commit. | Test retry after conflict resolution, preview staged content and distinguish committed from published work. |
| Medium · Phase 2 | Number shortcuts intercept digits in titles. Some team scans suppress warnings. Deep or cyclic parent links and large trees need characterization. | Test `Fix HTTP 401`, malformed team data, missing parents, cycles, keyboard order and a large fixture before optimizing. |
| Medium · Dependencies | Replacing `chrono` can change local timestamps and persisted data. | Compare maintained options using existing timestamp and duration fixtures before changing libraries. |
| Low · Ongoing | Long layout functions and a few broad event handlers remain. | Extract independently testable decisions as those screens change. Keep render and selection tests paired. |
