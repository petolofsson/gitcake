# 0007 — Keep gitcake independent and Brainy access read-only

**Accepted · 2026-12-12**

## Context

Brainy already stores research, adopted decisions, alternatives, supersession
and verification evidence. A developer can use that history while working on a
slice. Team members may have different local libraries or no Brainy installation.

## Decision

gitcake and Brainy remain independently usable and independently released.
All gitcake interfaces, integrations, hooks, builds and tests must leave Brainy's
live data, configuration, installation and source untouched. gitcake must never
write to Brainy, directly or indirectly.

Optional decision lookup requires enforced read-only access. If opening a library
could create files, migrate a schema or register a project, disable that path.
Do not couple gitcake to Brainy's private database schema. Test against fixtures
or isolated snapshots. Local work and Git sync must still work when lookup fails.

An agent working **on the gitcake codebase** may separately use Brainy's own
tools to record adopted gitcake decisions, their rationale, rejected alternatives,
implementation references and verification evidence. Keep proposals separate
from adopted choices. This permission never transfers to the product.

## Consequences

Keep shared work understandable without the library. A reference can become
unavailable or superseded. Surface that condition and preserve the original link.
Recording a decision or verification remains a separate development action.

Embedding a writable Brainy client or copying the private library into Git would
couple releases and expose private evidence to the cake repo's audience.

See the [workspace design](../design/terminal-workspace.md).
