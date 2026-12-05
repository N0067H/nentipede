# nentipede

A local MCP server that queues a workspace's checkpoints for another agent to resume. Each checkpoint stores up to 65536 bytes of opaque UTF-8 text.

## Principles

- No database.
- No daemon.
- No additional inference.
- No global instructions.
- No project configuration.
- Only two MCP tools.

## Installation

### Build

```sh
cargo build --release
```

Use the absolute path to `target/release/nentipede` in the registration commands below. Both clients must run with the same workspace directory and user data directory. If a client does not start the server in the intended directory, register it with `--workspace /absolute/path/to/project`. Use the same workspace path in both clients.

### Claude Code

```sh
claude mcp add --transport stdio nentipede -- /absolute/path/to/nentipede --workspace /absolute/path/to/project
```

### Codex

```sh
codex mcp add nentipede -- /absolute/path/to/nentipede --workspace /absolute/path/to/project
```

Ask an agent to save its current work with `checkpoint`, then ask the other agent to retrieve it with `resume`. Each save adds a checkpoint to the end of the workspace queue. Each `resume` retrieves and removes the oldest pending checkpoint. Pending checkpoints remain available after a restart, and a checkpoint saved by an older version becomes the first pending item. On Linux, files are stored under `~/.local/share/nentipede/checkpoints/` (or the XDG data directory when configured). They may contain sensitive information.

## Example Scenario

You're implementing a feature with Claude Code, but you're approaching your usage limit. Instead of losing your progress or manually explaining the context to another agent, you can use nentipede to hand off your work.

**1. Save your progress in Claude Code.**

> Save the current work state using nentipede.

The agent calls `checkpoint` with a concise summary of the current goal, progress, decisions, blockers, and next steps.

**2. Switch to Codex.**

Launch Codex in the same working directory.

**3. Resume your work.**

> Resume the previous work using nentipede.

The agent calls `resume`, retrieves the saved context, and continues the unfinished work after checking the current codebase.

The same workflow works in reverse, from Codex to Claude Code.

No manual context transfer, project-specific configuration, or additional LLM API calls. Just checkpoint, switch, and resume.
