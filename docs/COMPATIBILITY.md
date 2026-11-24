# MiniCI Compatibility

Verification status per client. Tested on macOS (Darwin 24.1.0) with `minici` 0.9.1 and Claude Code 2.1.309 on 2026-11-24.

## Claude

### MCP server handshake

`minici mcp --path <repo>` speaks JSON-RPC over stdio.

- `initialize` answers `protocolVersion: "2024-11-05"` for every requested version: 2024-11-05, 2025-03-26, 2025-06-18 and 2025-11-25 (probe). The server does not negotiate; it always echoes 2024-11-05. Claude Code connected anyway.
- `tools/list` returns 8 tools, each with a valid `inputSchema` (`type: object`, `properties` object). Structural check only, not a full JSON Schema meta-validation.
- Known gap: no tool exposes a `window` input, and `assumptions` is absent from this branch (it lives on `t/T15` and `t/T17`).

### Claude Code

User scope (all projects):

```bash
claude mcp add --scope user minici -- minici mcp --path /abs/path/to/repo
```

Project scope (writes `.mcp.json`, shared with the team):

```bash
claude mcp add --scope project minici -- minici mcp --path .
```

Verified: user scope in an isolated `CLAUDE_CONFIG_DIR` shows `✔ Connected`. Project scope writes `.mcp.json` and shows `Pending approval` until a user approves it in an interactive `claude` session.

Caveat: inside this repo, `.mcp.json` already defines `minici`, so `claude mcp list` reports it in two scopes. Remove one of them.

Smoke test (headless, capped at $0.30):

```bash
claude -p --mcp-config mcp.json --strict-mcp-config \
  --allowedTools "mcp__minici__minici_breakdown" --max-budget-usd 0.3 \
  --output-format stream-json --verbose \
  "Call the minici_breakdown MCP tool with compact=true, then reply with the single word DONE." < /dev/null
```

`mcp.json`:

```json
{"mcpServers":{"minici":{"command":"minici","args":["mcp","--path","/abs/path/to/repo"]}}}
```

Result on 2026-11-24: server `connected`, `mcp__minici__minici_breakdown` called, `is_error: false`, reported cost $0.093.

### Claude Desktop

Config file, merged into the existing `mcpServers` object:

| OS | Path |
|----|------|
| macOS | `~/Library/Application Support/Claude/claude_desktop_config.json` |
| Windows | `%APPDATA%\Claude\claude_desktop_config.json` |
| Linux (unofficial) | `~/.config/Claude/claude_desktop_config.json` |

```json
{"mcpServers":{"minici":{"command":"minici","args":["mcp","--path","/abs/path/to/repo"]}}}
```

Not run: Claude Desktop is not installed on the test machine. Use the absolute path from `which minici` if Desktop cannot resolve the command (untested).

### Claude Agent SDK (Python)

Installed `claude-agent-sdk` 0.2.188 in a temp venv. Verified run:

```python
import anyio
from claude_agent_sdk import ClaudeAgentOptions, ResultMessage, SystemMessage, query

REPO = "/abs/path/to/repo"


async def main() -> None:
    options = ClaudeAgentOptions(
        cwd=REPO,
        mcp_servers={"minici": {"type": "stdio", "command": "minici", "args": ["mcp", "--path", REPO]}},
        allowed_tools=["mcp__minici__minici_breakdown"],
        model="claude-haiku-5-5",
        max_turns=4,
        max_budget_usd=0.15,
    )
    async for message in query(
        prompt="Call the minici_breakdown MCP tool with compact=true, then reply with the single word DONE.",
        options=options,
    ):
        if isinstance(message, SystemMessage) and message.subtype == "init":
            print([m for m in message.data.get("mcp_servers", []) if m["name"] == "minici"])
        if isinstance(message, ResultMessage):
            print(message.subtype, message.is_error, message.total_cost_usd, message.result)


anyio.run(main)
```

Result: minici `connected`, `success`, `DONE`, cost $0.0018. Note `max_turns` must leave room for the tool call and the final answer: `max_turns=2` stopped with `error_max_turns`, `4` succeeded. A first run with the default model hit `max_budget_usd` 0.3 at $0.34 because the cap is checked after a turn.

TypeScript (`@anthropic-ai/claude-agent-sdk`): not run.

### Plugin and skill

- `claude plugin validate .` passes (marketplace and plugin manifests).
- `skills/minici-cost/SKILL.md` frontmatter: `name` matches the directory; `description` is 736 characters (limit 1024) and includes the "Use this skill whenever..." trigger.
- The plugin ships no hooks. The `init-hooks` command writes `.claude/settings.json` with `minici breakdown --path . --hook pre-tool-use`, a plain command with no shell syntax. Measured at about 0.00 s on macOS. Windows not tested.
- Windows gap: `skills/minici-cost/scripts/ensure_minici.sh` is bash-only (`#!/usr/bin/env bash`, `set -euo pipefail`) and has no PowerShell counterpart.
