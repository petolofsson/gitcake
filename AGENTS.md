# Working on gitcake

Read [CODERULES.md](CODERULES.md) and the relevant part of [PLAN.md](PLAN.md)
before editing. [CONTEXT.md](CONTEXT.md) defines the vocabulary. Check [PROJECT.md](PROJECT.md)
and [the decision records](docs/adr/) for contracts. The plan describes future
capabilities. Verify current behavior in code and tests.

## How to change the project

1. Inspect `git status` and the affected paths. Protect unrelated edits and user data.
2. Keep the change within the requested phase. Identify the existing behavior,
   failure case and test that will prove the result. Add that test first.
3. Put shared behavior in `core/`, terminal state in `tui/src/app/`, rendering in
   `tui/src/ui/` and wire formats in the CLI or `mcp/`. Keep the product terminal-first.
4. Use temporary cake repos and local bare remotes. Never run mutation tests on
   the source checkout or a person's active cake repo. Avoid live services.
5. Run the focused tests and the checks in [Rule 8](CODERULES.md#8-verify-changes).
   Update docs for changed behavior. Report actual results, skipped checks,
   remaining risks and any manual recovery steps. Leave commits and publishing
   to the user's instructions.

## Decision history

Keep important decisions understandable in the repo. For a durable choice,
record the rationale, rejected alternative and consequences in `docs/adr/`.
Update the plan when sequencing changes.

As a development agent, use Brainy's own tools separately for accepted gitcake
decisions. Pass this checkout's absolute path as `cwd` and the explicit
`gitcake` project. Check the scope with `brainy_next`, look up related
choices with `brainy_search` and `brainy_read`, and use `brainy_decision` to
record an adopted choice and any superseded decision. Do not link or
reconfigure the project automatically. Attach actual commit or PR references when
available and record verification against that implementation. Distinguish
proposals from decisions and partial verification from a pass. If Brainy is
unavailable, keep working and report the pending record.

[ADR 0007](docs/adr/0007-brainy-boundary.md) keeps this permission with the
development agent. Gitcake, its builds, tests, hooks and CI must never write
to Brainy. Leave its source, configuration and live storage untouched.
Use fixtures for any future read-only adapter.
