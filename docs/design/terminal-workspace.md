# gitcake as a terminal workspace

**Design direction · 2026-12-12**

The [implementation plan](../../PLAN.md) tracks delivery. [ADR 0007](../adr/0007-brainy-boundary.md)
and [ADR 0008](../adr/0008-tracker-sync.md) record the accepted boundaries.
The interactions and storage details below are proposals. No connector ships today.

## What an engineer should be able to do

An engineer can pick up work, break it down, ask for a decision, review the result
and report progress without leaving the terminal. Someone working alone can do
this with Markdown and Git. A team that uses an external tracker can keep its
existing board and reporting workflow.

Consider a bug already assigned to Alex in Azure DevOps.

1. Alex pulls assigned work into gitcake. Work item 4821 appears once in Personal.
2. Alex adds two bites, “Reproduce the redirect” and “Preserve query parameters”.
   These stay in the cake repo. The team board still has one bug.
3. An agent starts the slice and flags a question about external redirects.
   The open TUI shows the question. Alex can answer from the terminal.
4. If Alex has connected Brainy, the slice can show whether the decision governing
   redirects is still current. Without Brainy, Alex can still finish the bug.
5. Alex presses Push. The preview shows the Git changes and the proposed change
   to item 4821. Alex confirms once. The result shows whether Git and the board
   each accepted their part.

Remove the tracker from this story and Alex starts by creating a local slice.
Remove the agent and Alex can do the same work by hand. None of these choices
requires migrating the cake repo.

## Where we start

| Area | Present behavior | Gap to close |
|---|---|---|
| Storage | One Markdown file per slice, grouped by type. Cakes group slices. | Preserve new fields across edits and detect competing writes. |
| Terminal | Personal, Planner, Backlog, detail and create views. | An open view can miss an agent's edit. Keep the selection stable on refresh. |
| Automation | CLI and MCP share the Rust core. Both can read and update slices. | Agents lack cake management and a complete view of team work. |
| Git | TUI offers explicit Pull and confirmed Push. CLI and MCP sync pull before pushing. | Make retry and conflict recovery clear across interfaces. |
| Integrations | No built-in decision lookup or tracker synchronization. | Validate each workflow independently before adding a dependency. |

The [UI specification](../../DESIGN_DOC.md) covers layout. The earlier
[orchestration note](../roadmap/gitcake-as-orchestration-substrate.md) explores
agent roles and dispatch. Those experiments do not define the delivery sequence.

## Ownership and permissions

| System | Owns | What gitcake may do |
|---|---|---|
| Cake repo | Slice identity, planning, local notes, bites, grouping and Git history | Read and edit locally. Publish via explicit Git actions. |
| Brainy | Research, decision history, rejected options and verification evidence | Optionally resolve references and display context, strictly read-only. |
| External tracker | Remote item identity, allowed transitions and accepted values on the team board | Import selected work and publish explicitly confirmed changes to mapped fields. |
| Agent or orchestrator | Choosing tools, executing work and reporting results | Use gitcake's existing interfaces for work state. Dispatch stays outside gitcake. |

Keep the TUI, CLI and MCP on the same core rules. Implement the first concrete
integration behind a small boundary for the operations it actually needs.
Decision lookup has no write operation. Tracker updates have a separate path.
Defer a plugin system until multiple implementations show what they share.

### Decisions and verification

Start with a human-readable reference in a slice body. If the trial proves useful,
support an optional list of references containing provider, project and stable
decision ID. A single cake repo can span several code projects. Looking up the
cake repo's own working directory can therefore select the wrong Brainy project.

- Preserve the original decision ID when a decision changes. Show a superseded
  warning and offer the replacement for review. Never silently retarget work.
- Show verification against its recorded implementation or revision. A completed
  slice can have missing or failed verification. One passing check for an older
  revision cannot certify the current change.
- A teammate may have no access to Alex's library. Keep the slice understandable
  on its own and display “unavailable” when a reference cannot be resolved.
  Keep private reports, local paths and verification output out of shared files
  and tracker updates. Only share references intended for the repo's audience.
- A read command that may initialize or migrate a library is insufficient.
  Require an enforced read-only path or a separately supplied snapshot.
  If neither is available, leave lookup disabled.

An agent **developing gitcake** can independently record an adopted choice in
Brainy under the gitcake project. No gitcake command, hook, build or automated
test inherits that permission. The [boundary decision](../adr/0007-brainy-boundary.md)
applies even when both tools run on the same machine.

### Tracker links and changes

The first trial maps one existing remote item to one slice. Keep the local slice
ID stable across renames, reassignment and type changes. Identify remote work by
provider, instance, project and stable item ID. A display key or title can change.
Check for an existing link before import and surface ambiguous duplicates.

Start with a single mapped status field. Map values explicitly for each project.
If several board states map to “in progress”, preserve the original state until
the engineer chooses a valid outgoing transition. Defer creating or deleting
remote items, comments, attachments and bulk updates.

Store credentials outside Git. A tracked link alone cannot authorize network
access. Each user enables the destination locally and authenticates separately.
Keep the last observed remote revision, mapped values and retry state local.
On a new clone, fetch a baseline and reconcile differences before publishing.
Never infer permission to overwrite a board from a Git pull.

## What Push means

**Git-only remains the default.** A configured engineer can include tracker
updates in a single confirmed gitcake Push. An ordinary shell `git push` has no
tracker side effects. Existing CLI and MCP sync calls retain Git-only behavior
unless the caller explicitly requests a supported destination and scope.

1. **Compare.** Check the local slice, last agreed values and current remote
   item. Accept equal values. Preview incoming or outgoing changes when only
   one side changed. Ask the engineer to resolve divergent edits.
2. **Preview.** Show the Git destination, target project, item ID and field
   changes. Allow Git-only publication or cancellation. Invalidate the preview
   if the local content changes before confirmation.
3. **Publish Git first.** Bind outgoing updates to the confirmed Git revision.
   A failed Git push stops tracker writes. Use the published snapshot even if
   another edit arrives while the request is in flight.
4. **Update the board.** Recheck the remote revision and apply only approved
   changes. Require a safe way to reject stale writes before enabling publication.
5. **Report each outcome.** Git and a board cannot commit atomically. Preserve
   outstanding work across restarts and reconcile before retrying.

| Situation | What the engineer sees and can do |
|---|---|
| No integrations enabled | The normal Git workflow, with no connector calls. |
| Board unreachable during preview | Continue with Git only or cancel. No deferred write without confirmation. |
| Git push rejected | Board unchanged. Resolve the Git divergence and preview again. |
| Git succeeded, board rejected a transition | The published revision and failed item remain visible. Choose another transition or leave it pending. |
| Board response lost | Read the item again. If it already matches, mark it complete. If it diverged, request review. |
| One of several items failed | Show success per item. Retry only unresolved changes after comparison. |

## Decisions to defer

- Choose Azure DevOps or Jira for the first pilot based on a real team workflow.
  Establish the permissions, status mapping and revision checks with that team.
- Decide whether decision references should also be inherited from a cake after
  testing how often slices share the same constraints.
- Consider another connector, richer dependencies or review states only when
  repeated work shows where the simpler model breaks down.
