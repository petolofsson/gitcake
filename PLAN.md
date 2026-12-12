# gitcake implementation plan

**Delivery order · 2026-12-12**

An engineer should be able to plan, complete and hand off work from the terminal.
Markdown and Git are enough to complete that workflow. A team can later opt
into publishing task updates to its existing board in the same Push.

The [workspace design](docs/design/terminal-workspace.md) describes the user
experience. [ADR 0007](docs/adr/0007-brainy-boundary.md) governs Brainy access.
[ADR 0008](docs/adr/0008-tracker-sync.md) governs publication to trackers.

| Phase | Deliverable | Start when |
|---|---|---|
| 0 | Tested Rust foundation and quality gates | Complete |
| 1 | Safe concurrent edits | Next |
| 2 | Reliable standalone terminal and Git workflow | Edits survive concurrent use |
| 3 | Human and agent handoff | Local work and sync are dependable |
| 4 | Optional read-only decision lookup | A manual trial shows value and safe access exists |
| 5 | One tracker, import only | After phase 3, when a team is ready to pilot |
| 6 | One confirmed Push for Git and board status | Import and conflict detection work for that team |
| 7 | A second tracker, if justified | The first pilot is reliable and another team needs it |

**Phases 1–3 are the standalone release target.** Phase 4 is independent of
phases 5–7. Neither integration requires installing or configuring the other.

## Phase 0 — Establish a tested Rust foundation

**Completed · 2026-12-12.** The [handoff](docs/phase-0-handoff.md) covers
verification, the next task and delivery estimates. The [audit](docs/audit/phase-0-baseline.md)
contains the original measurements, module map, acceptance evidence and ordered
debt register. [Rule 8](CODERULES.md#8-verify-changes) lists the full gates.

### 0.1 — Audit the baseline

- [x] Inventory `Cargo.toml`, `Cargo.lock`, the three crate trees, docs and CI.
      Reproduce failures, measure coverage and rank risks before editing.
- **Dependency and risk.** Start from the terminal workspace. A different
  checkout could mix the earlier desktop removal into the comparison.
- **Acceptance.** Record the results of `cargo fmt --all -- --check`,
  `cargo test --locked --workspace`, build, check, Clippy and dependency review.
  The audit separates observed defects from suspected performance costs.

### 0.2 — Set engineering and agent rules

- [x] Update `CODERULES.md` and add `AGENTS.md`. Establish ownership of shared
      behavior, file safety, explicit sync, verification and decision records.
- **Dependency and risk.** Use 0.1 to avoid unenforceable blanket limits.
- **Acceptance.** Review the rules against ADRs 0007–0009, run `git diff --check`
  and confirm a standalone build needs no connected service.

### 0.3 — Characterize the interfaces

- [x] Add `tests/support/mod.rs`, `core/tests/integrity.rs`, `tui/src/app/tests.rs`,
      `tui/tests/cli.rs` and `mcp/tests/stdio.rs`. Capture good behavior and
      reproduce failures before fixes.
- **Dependency and risk.** Apply 0.2. Real Git and child processes must use
  disposable data and local remotes.
- **Acceptance.** Run `cargo test --locked --workspace --no-fail-fast`. Confirm
  CLI output and protocol contracts against the baseline. Explain each new
  failing case before modifying production behavior.

### 0.4 — Split modules by responsibility

- [x] Separate `core/src/repo/`, `tui/src/app/`, `tui/src/ui/`, `tui/src/cli/`
      and `mcp/src/args.rs`. Move inline tests to sibling files.
- **Dependency and risk.** Use the 0.3 fixtures to catch changed dispatch and imports.
- **Acceptance.** `cargo check --locked --workspace --all-targets` passes and
  the existing library tests still exercise the same public contracts.

### 0.5 — Refactor incrementally

- [x] Share patch semantics in `core/src/models/task.rs`. Consolidate updates
      in `repo/mutations.rs`. Borrow render data and wait for input in the TUI.
- **Dependency and risk.** Follow 0.4. Keep omitted and cleared fields distinct.
- **Acceptance.** `cargo test --locked -p gitcake-tui` and
  `cargo test --locked -p gitcake-mcp` preserve output, navigation and tool behavior.

### 0.6 — Protect data and surface failures

- [x] Harden `core/src/storage.rs`, `repo/`, both codecs, `git.rs` and
      `tui/src/app/editor.rs`. Guard writes, reject unsafe paths, verify
      conversions and preserve drafts. Remove implicit pull and migration commit.
- **Dependency and risk.** Use 0.3–0.5 to separate expected changes from regressions.
  A partial migration or failed staging step must leave work recoverable.
- **Acceptance.** `cargo test --locked -p gitcake-core --test integrity` and
  `cargo test --locked -p gitcake-tui editor` cover the documented failures,
  collisions, stale saves, competing writers and Git rejection.

### 0.7 — Measure regression protection

- [x] Add `scripts/coverage.py` and exercise child binaries, editor conflicts,
      orphan slices, quit cancellation and malformed inputs.
- **Dependency and risk.** After 0.6, exclude test source and stale profiles.
  A workspace percentage can hide gaps in individual screens.
- **Acceptance.** `python3 scripts/coverage.py` passes the 60% minimum.
  Record per-area gaps and compare with 0.1 using production-only lines.

### 0.8 — Automate checks

- [x] Update `.github/workflows/ci.yml` and review the manifests and lockfile.
      Run format, all-target check and lint, locked build, tests, coverage,
      advisory, source and unused-dependency checks.
- **Dependency and risk.** Reuse the measurements from 0.7. Advisory freshness
  and new SDK versions can change the outcome.
- **Acceptance.** Run the Rule 8 checks locally with available dependency
  metadata. Record any offline limitations and keep online scanning in CI.

### 0.9 — Reconcile docs and verify

- [x] Update `README.md`, `PROJECT.md`, `CONTEXT.md`, the workspace design,
      ADR 0009 and this plan. Recheck the audit against final results.
- **Dependency and risk.** After 0.8, distinguish verified fixes from remaining
  work so the next phase starts with a reproducible failure.
- **Acceptance.** Run `cargo test --locked --workspace` and `git diff --check`,
  validate local document links and review the diff for scope. Keep remaining
  recovery and compatibility work visible in phases 1 and 2.

## Phase 1 — Protect work already in progress

**First pull request.** Add a golden Markdown fixture with extra YAML fields,
comments, whitespace, bites and crumbs. Change only the priority through the
CLI and compare the file bytes. Repeat through MCP. Preserve all unrelated
content in `core/src/task_file.rs` and `core/src/repo/mutations.rs`.

- [x] Load fresh editor content, skip unchanged saves and retain conflicting
      drafts after modeled changes or deletion.
- [x] Guard cooperating writers, reread under the guard and publish complete files.
- [ ] Keep the original, draft and latest content available on conflict.
      Exercise a real MCP edit while a TUI editor is open.
- [ ] Test restart and recovery after interruption during legacy migration.
- [ ] Preserve unfamiliar frontmatter and Markdown content across unrelated
      changes. Add round-trip fixtures for existing slices, bites and crumbs.
- [ ] Refresh open lists and detail when local files change. Keep selection by
      ID, preserve filters and handle a removed slice without editing its neighbor.
- [ ] Add regression coverage for two writers, interrupted saves and stale
      views. CI runs all three crates with `cargo test --locked --workspace`.

**Done when** an agent can update a visible slice without reopening the view,
independent edits survive, and competing changes to the same text leave both
versions recoverable. Refreshing local files never pulls from Git.

## Phase 2 — Make standalone use dependable

- [ ] Share initialization between the TUI and a CLI `init` command. Explain
      missing Git identity and support a local Git repo without a remote.
- [x] Check slice IDs across tasks, bugs and incidents. Report existing
      duplicates with their paths before any ambiguous edit.
- [ ] Fix text entry so titles like `Fix HTTP 401` survive. Test narrow panes,
      navigation, cancellation and editor failure. Align help and README with
      the keys available in each view.
- [x] Remove pull on startup. Follow [Rule 10](CODERULES.md) for all Git
      actions. Document exactly what Pull, Push and sync do in each interface.
- [ ] Account for cakes, slices and deletions in the changes preview. Keep
      unrelated staged files out of commits and preserve the user's index.
- [x] Test two local clones against a temporary bare remote, divergent
      assignments, rejected pushes and missing remotes.
- [ ] Test retry after conflict resolution.
      Report what succeeded and the next safe action.

**Done when** a new user can initialize, create, assign, finish and reopen work
offline. With a remote, a second clone sees exactly the intended changes after
explicit sync. Cancellation and failed sync preserve local work.

## Phase 3 — Complete the human and agent handoff

- [ ] Expose team-wide discovery and cake listing, creation and membership
      through CLI and MCP. Reuse core validation and return stable IDs and
      actionable errors. Document the tools and test them against the same repo.
- [ ] Make flagged slices easy to find. Use the existing flag and slice body
      for a question, answer and explicit acknowledgement. Keep ownership and
      completion separate from a request for input.
- [ ] Run a real task through planning, assignment, a question, review and
      completion. Have a fresh session pick up the work from the repo alone.
      Record what context was missing before adding dependencies or new states.

**Done when** a human and an agent can take turns on the same work without
copying state between tools or relying on chat history. Run this exercise
without Brainy, a tracker or an orchestrator. Ship the standalone workflow
at this point.

## Phase 4 — Offer optional Brainy context

**Manual trial.** Put a plain-text reference to an existing Brainy decision in
a slice. Keep enough context for a teammate without Brainy. Check whether
looking it up saves repeated research and whether doing so manually causes
friction. Skip the integration if plain-text references suffice.

- [ ] Validate an enforced read-only interface or a separately supplied
      snapshot. If lookup can create, migrate or register anything in Brainy,
      keep it disabled. Use isolated fixtures for every test. Never open a
      live library from builds or tests.
- [ ] Round-trip optional project and decision IDs in Markdown. Resolve only
      with local opt-in. Test two code projects sharing one cake repo.
- [ ] Display missing, unavailable and superseded decisions. Preserve the
      original link and show which revision any verification covers.
- [ ] Verify a disconnected clone can still edit and sync. Check that private
      evidence and machine-specific settings stay out of Git and tracker data.

**Done when** a user can inspect a linked decision with writes denied, and a
user without access can complete the same task. Agent decision recording stays
outside gitcake.

## Phase 5 — Pilot one tracker in read-only mode, later

- [ ] Choose Azure DevOps or Jira with a pilot team. Document one project's
      identity, permissions, assignment rules and status transitions.
- [ ] Require local opt-in for the destination. Store credentials outside Git.
      A cloned link cannot trigger a request on its own.
- [ ] Preview assigned work and import selected items. Link each by provider,
      instance, project and stable remote ID. Preserve local IDs, notes and
      bites across repeat imports, renames and reassignments.
- [ ] Keep a local baseline of status and remote revision. Compare local,
      baseline and remote values. Show incoming, outgoing, equal and conflicting
      changes. Reconcile a fresh clone before treating any difference as outgoing.

**Done when** importing twice creates one slice per item, a remote change never
silently discards local work, and tests observe zero tracker writes.

## Phase 6 — Publish status with one confirmed Push

- [ ] Map only status. Preview the Git destination, revision or proposed
      changes, affected items and allowed transitions. Offer Git only, both
      destinations or cancel. Require a fresh preview after local changes.
- [ ] Publish Git first and bind each approved update to the published content.
      Stop on Git failure. Require the tracker to reject stale revisions before
      enabling writes for a provider.
- [ ] Persist pending outcomes locally before sending updates. Report results
      per item. After a timeout or restart, read back the item before retrying.
      Ask for review if it has diverged.
- [ ] Test cancellation, expired access, board outage, concurrent edits, a lost
      response and partial success. Verify ordinary `git push` and default
      CLI/MCP sync never contact the board.

**Done when** the [example bug](docs/design/terminal-workspace.md#what-an-engineer-should-be-able-to-do)
can be completed from the terminal with one confirmation. A failed board update
can be resolved without republishing Git or repeating a successful transition.

## Phase 7 — Expand only after the pilot

- [ ] Review missed updates, manual recovery and time spent leaving the terminal
      with the pilot team. Fix recurring problems before expanding scope.
- [ ] If another team needs the second provider, run the same import and
      publication tests against it. Extract only behavior shared by both.
      Keep provider-specific permissions and transitions explicit.

**Done when** either provider works independently and the standalone suite
still passes without credentials or network access. Revisit richer field sync,
remote item creation or a plugin API separately if real workflows require them.
