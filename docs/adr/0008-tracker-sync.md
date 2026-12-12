# 0008 — Make external work tracking optional and publication explicit

**Accepted direction · 2026-12-12 · Implementation deferred**

## Context

Engineers want to work from a terminal while colleagues continue to use an
existing board. Requiring a provider account would remove the standalone Git
workflow. Updating a board silently could change team-visible work by accident.

## Decision

Keep Markdown and Git usable on their own. Introduce tracker connections only
when the standalone workflow is reliable. Azure DevOps and Jira are candidates.
Neither is required, and the first provider remains undecided.

Allow an engineer to pull assigned items and include mapped task updates in one
explicit gitcake Push. Show the destination and intended changes before writing.
Keep Git-only publication available. Opening gitcake, editing a file, ordinary
Git commands and existing automation must never silently publish to a tracker.
Report conflicts and partial outcomes per destination and support safe recovery.

Writable tracker connections confer no write capability on decision lookup.
[ADR 0007](0007-brainy-boundary.md) applies independently.

## Consequences

Connectors need stable identity, explicit field mappings and a way to detect
concurrent edits. Git and a board can succeed independently. A user must be able
to tell what happened and retry without duplicating an update.

Background mirroring and a mandatory hosted backend would add hidden writes
and a service dependency. Defer a general plugin framework until concrete
providers demonstrate a shared need.

See the [proposed Push workflow](../design/terminal-workspace.md#what-push-means).
