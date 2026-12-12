# Cargo workspace with a shared core library

The Cargo workspace has three crates. The terminal and MCP interfaces share
business logic through `gitcake-core`. See the [interface decision](0003-tui-as-primary-interface.md).

```
gitcake-core    ← business logic, no UI dependencies
gitcake-tui     ← Ratatui TUI and CLI subcommands
gitcake-mcp     ← MCP server for AI integration
```

This makes the open-source extension model explicit: anyone can build a new frontend — a VS Code extension, a Neovim plugin, a web dashboard, an AI agent — by depending on `gitcake-core` without forking the whole project. It also allows each frontend to be developed and released independently, and keeps the core library testable in isolation.

The alternative — a single crate with logic and UI intertwined — was rejected because it would make community frontends impractical and the core logic harder to test.

## Rule

`gitcake-core` must never import `ratatui`, `crossterm`, or any other UI/platform crate. See CODERULES.md Rule 9.
