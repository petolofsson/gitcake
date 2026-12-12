# TUI as primary v1 interface (ratatui)

The primary interactive interface is a Ratatui terminal UI in the `gitcake`
binary. It runs in a split pane alongside an editor, shell or agent so the
developer can keep slices visible while working.

The original design used a floating desktop widget. The team chose a terminal
interface because it works over SSH, requires no desktop permissions and fits
the tools developers already use.

## Amendment · 2026-12-12

The desktop scaffold was removed from the workspace and roadmap. Maintaining
a second UI and its separate build tools added overhead to a terminal-focused
project. The supported interfaces are the TUI and CLI in `gitcake` and the
`gitcake-mcp` server. They use the [shared Rust core](0006-cargo-workspace-with-shared-core.md).
