# Phase 0 handoff

**Completed 12 December 2026.** Work stops at the end of Phase 0.
The [implementation plan](../PLAN.md) tracks the remaining milestones.

## What changed

The Rust workspace now contains the core library, the terminal and CLI binary,
and the MCP server. The desktop scaffold is gone. Gitcake runs independently
of Brainy and external trackers. [ADR 0007](adr/0007-brainy-boundary.md)
defines the separate role of development agents in recording decisions.

Opening a checkout no longer pulls or commits. A legacy checkout can still
undergo a local file conversion. Back it up first and review and commit the
moves before pushing. Competing gitcake writers share a lock. A conflicting
editor save retains a draft. See [ADR 0009](adr/0009-local-writes-and-explicit-git.md).

## Verification

Linux checks passed for formatting, all-target compilation and Clippy,
locked builds and 86 tests. LLVM measured 65.19% production line coverage
against a 60% minimum. The [audit](audit/phase-0-baseline.md) documents the
baseline, exclusions and dependency review. The cached RustSec scan found
no known vulnerabilities and one maintenance warning for `chrono`. The
crates.io index check was limited. Hosted CI and macOS results are separate
from this local verification.

## First task for Phase 1

Start with a temporary cake repo. Create a slice fixture with an unfamiliar
YAML field, comments, blank lines, bites and crumbs. Change only priority
through CLI and MCP in separate runs. Require byte-for-byte preservation of
everything outside the requested change. Reproduce the current loss before
editing `core/src/task_file.rs` or `core/src/repo/mutations.rs`.

Then cover interrupted migration recovery, concurrent edits from a real MCP
session and refreshing a visible slice by ID. Keep refresh independent of Git.
Follow the [engineering rules](../CODERULES.md) and [agent guide](../AGENTS.md).

## Delivery estimate

These are planning ranges for one full-time Rust developer with prompt reviews.
They include tests and documentation. No team velocity data is available yet.

| Milestone | Estimated working days | Main uncertainty |
|---|---:|---|
| Phase 1 · Safe concurrent edits | 4–8 | Lossless YAML edits and recovery after interruption |
| Phase 2 · Standalone terminal and Git workflow | 4–7 | Conflict recovery, terminal input and platform differences |
| Phase 3 · Human and agent handoff | 2–5 | Gaps found during an end-to-end handoff |
| Standalone release total | **10–20** | Reassess after the first preservation fixtures |

Allow roughly **2–4 working weeks** for the standalone release. If the team
chooses to pilot one tracker, provisionally allow another **3–6 working weeks**
for phases 5 and 6 after access, status mapping and a test project are available.
This excludes waiting for provider permissions or pilot feedback. Phase 4
and a second provider are optional and need separate validation before scheduling.
