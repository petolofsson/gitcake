# 0009 — Guard local edits and keep Git synchronization explicit

**Accepted · 2026-12-12**

## Context

The TUI, CLI and MCP can edit the same checkout. A stale editor buffer could
erase a newer description. Opening a legacy checkout could delete unrelated
files, commit staged work and start a pull.

## Decision

Use the repository directory as an advisory lock for cooperating writers.
Reread while holding it and publish complete files from temporary siblings.
Check editor changes against the slice loaded at editor launch. Retain the
draft on a conflicting save. Never hold the guard while a human edits.

An open can convert recognized legacy Markdown locally after validation.
Verify the destinations before removing individual sources. Keep history and
network operations explicit. Require a reviewed commit for tracked legacy
moves. Refuse a Push that would include staged paths outside the managed folders.

## Consequences

This avoids a persistent lockfile in the cake repo and keeps ordinary editing
offline. Explicit initialization can still commit the new config. A rejected
push can leave a local commit. A slow sync can delay other writers.

The guard coordinates gitcake on supported local filesystems. It cannot
control arbitrary editors or external Git processes. Multi-file migration can
leave duplicate copies if interrupted. Phase 1 covers recovery and lossless
edits to unfamiliar metadata. See the [audit](../audit/phase-0-baseline.md).
