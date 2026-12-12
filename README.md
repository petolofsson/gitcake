# gitcake

Personal work tracker for developers, backed by a dedicated git repo. Track slices locally, sync to share with the team. No browser, no login, no lock-in — plain markdown files in git.

## Install

Requires Rust and a system `git` binary.

```sh
cargo install --git https://github.com/petolofsson/gitcake gitcake-tui
cargo install --git https://github.com/petolofsson/gitcake gitcake-mcp  # optional, for AI tools
```

## Setup

1. Choose a dedicated local Git repository. Configure Git `user.name` and
   `user.email` there. Gitcake derives the owner by lowercasing the name and
   replacing spaces with hyphens. Use ASCII letters, digits and hyphens.
2. Run `gitcake` and enter the path. For an empty Git repository, confirming
   the name creates and commits `gitcake.toml`. For an existing cake repo,
   Gitcake reads the name from that file.
3. For team sync, configure a remote and an upstream branch. You can work offline
   without either.

**Upgrading a legacy checkout** — Back it up first. Opening a recognized v1
layout can move local Markdown files. Review `git status` and the old and new
paths, then commit the migration yourself before pushing. If interrupted,
compare both copies before removing anything.

## TUI

```sh
gitcake                        # open last used repo
gitcake --repo /path/to/repo   # open a specific repo (session only)
gitcake --new                  # fresh setup screen
```

### Personal view

| Key | Action |
|---|---|
| `W` / `S` | Navigate |
| `D` | View slice detail |
| `Tab` / `Shift+Tab` | Switch between Personal, Planner and Backlog |
| `Ctrl+V` | Create new slice |
| `Shift+V` | Create new cake |
| `Q` | Filter by title, hex ID, owner, type, status, cake. Esc to clear |
| `Shift+H` | Toggle done visibility |
| `Ctrl+R` | Assign to any user (opens picker) |
| `Ctrl+B` | Move to backlog (clears owner) |
| `Ctrl+D` | Permanently delete slice |
| `Shift+T` | Pull |
| `Ctrl+T` | Push (commit + push) |
| `Ctrl+Q` | Quit |

### Backlog view

| Key | Action |
|---|---|
| `D` | View slice detail |
| `Ctrl+R` | Assign to any user (opens picker) |
| `Ctrl+D` | Permanently delete |

### Detail view

| Key | Action |
|---|---|
| `A` / `Esc` | Back to list |
| `W` / `S` | Navigate fields |
| `1`–`6` | Directly cycle the field |
| `F` | Cycle the focused field's value |
| `Space` | Cycle personal slice status |
| `E` | Edit in `$EDITOR` |
| `Ctrl+R` | Assign to user |
| `Shift+T` | Pull |
| `Ctrl+T` | Push |
| `Ctrl+Q` | Quit |

Editing opens `$VISUAL`, `$EDITOR` or `vi`. If a competing update or deletion
prevents a save, check the reported draft path before closing the session.
The filter survives a trip to detail and back. Press Esc to clear it.

## Git behavior

Opening the app leaves Git history and remotes alone. Local edits save to
disk. Assignment, moves and deletion may also update the index.

- `Shift+T` runs `git pull`.
- `Ctrl+T` asks before staging changes in `tasks/`, `bugs/`, `incidents/` and
  `cakes/`, committing if needed and pushing. Quit also offers to push when
  those folders have uncommitted changes. Press `Y` to confirm.
- CLI and MCP `sync` pull first, then perform the same commit and push.
  Resolve unrelated staged files separately. If a push is rejected, the
  commit stays local. Inspect `git status` and reconcile upstream changes
  before retrying.

## CLI

```sh
gitcake list [--json] [--status open|in-progress|done] [--backlog]
gitcake create "title" [--type task|bug|incident] [--assign username]
gitcake show <id> [--json]
gitcake set <id> [--title "..."] [--description "..."] [--block | --unblock]
gitcake start <id>
gitcake done <id>
gitcake delete <id>
gitcake assign <id> --to <username>
gitcake sync

# run any command against a specific repo without changing saved config
gitcake --repo /path/to/repo list
```

## MCP

`gitcake-mcp` exposes gitcake to Claude Code, Cursor, and any MCP-compatible AI tool.

Add to `~/.claude/.mcp.json` (use the full binary path):

```json
{
  "mcpServers": {
    "gitcake": { "command": "/home/you/.cargo/bin/gitcake-mcp" }
  }
}
```

The server uses the saved repository path. It exposes `list_slices`,
`create_slice`, `get_slice`, `edit_slice`, `start_slice`, `done_slice`,
`assign_slice`, `list_users` and `sync`.

## Platform notes

**Linux** — fully supported.

**macOS** — fully supported. Use the `gitcake-macos-aarch64` binary from the release page, or install via `cargo install`.

**WSL** — use the Linux binary. Keep the gitcake repo under the WSL filesystem (`~/...`) rather than on the Windows drive (`/mnt/c/...`) to avoid slow git operations.

**Windows (native)** — not supported in v1.

## Development

Run `cargo test --locked --workspace` from the checkout. See the
[engineering rules](CODERULES.md) for all checks and the
[Phase 0 audit](docs/audit/phase-0-baseline.md) for test coverage and remaining risks.

## Project direction

Phase 0 is complete. The [handoff](docs/phase-0-handoff.md) summarizes the
verified changes and the first task for Phase 1.

The [implementation plan](PLAN.md) starts with reliable local editing and Git
sync. The [terminal workspace design](docs/design/terminal-workspace.md)
describes the proposed handoff between engineers and agents, optional read-only
Brainy lookup and future Azure DevOps or Jira connections. No connector ships yet.
