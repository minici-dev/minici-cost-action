# MiniCI Compatibility

Verification status per client. Tested on macOS (Darwin 24.1.0) with Claude Code 2.1.309. The Claude Code, MCP and plugin checks were re-run on 2026-11-29 against a `minici` debug build of `t/T20` merged with `t/T17` (which includes `t/T15`); the server reports `serverInfo.version` 0.9.0. The Agent SDK examples were last run on 2026-11-24 with `claude-agent-sdk` 0.2.188 (Python) and `@anthropic-ai/claude-agent-sdk` 0.3.331 (TypeScript). They were not re-run on 2026-11-29 because the Python package is not installed on the test machine.

## Claude

### MCP server handshake

`minici mcp --path <repo>` speaks JSON-RPC over stdio.

`initialize` negotiates the protocol version. It echoes the client's `protocolVersion` when it is 2024-11-05, 2025-03-26 or 2025-06-18. Any other value, or none, gets the latest supported version, 2025-06-18.

| Client requests | Server answers |
|-----------------|----------------|
| 2024-11-05 | 2024-11-05 |
| 2025-03-26 | 2025-03-26 |
| 2025-06-18 | 2025-06-18 |
| 2025-11-25 | 2025-06-18 |
| (none) | 2025-06-18 |

`tools/list` schemas validate under JSON Schema draft 2020-12 (`Draft202012Validator.check_schema`).

Window and assumptions params (T15/T17), 9 tools:

- `window` (`days`) is advertised on `minici_breakdown` and `minici_sync_live`. Both handlers read it.
- `minici_diff` no longer advertises a window. Its handler ignored `window`, `days`, `date`, `since`, `until` and `tz`: two calls with `days` 7 and 90 returned the same cached result. A windowed diff needs base and head analysis windowed. That is a follow-up.
- `assumptions` is advertised on the 7 cost tools (`minici_breakdown`, `minici_diff`, `minici_permissions`, `minici_anomalies`, `minici_shrink`, `minici_migrate`, `minici_ask`). `mcp_tools_list_exposes_assumptions_on_cost_tools` pins that set. `minici_sync_live` and `list_assumptions` do not advertise it.
- The ticket's "every tool exposes window + assumptions" is not met. Seven tools have no window param because they do not read a window. Advertising one would be a no-op. Open question.

### Claude Code

User scope (all projects):

```bash
claude mcp add --scope user minici -- minici mcp --path /abs/path/to/repo
```

Project scope (writes `.mcp.json`, shared with the team):

```bash
claude mcp add --scope project minici -- minici mcp --path .
```

Verified 2026-11-29: user scope added in an isolated `CLAUDE_CONFIG_DIR`. Project scope in a scratch directory wrote `.mcp.json` with `type: stdio`. `claude mcp list` shows the project entry as `Pending approval` until a user approves it in an interactive `claude` session.

Caveat: inside this repo, `.mcp.json` already defines `minici`, so `claude mcp list` reports it in two scopes. Remove one of them.

Smoke test (headless, capped at $0.30):

```bash
claude -p --mcp-config mcp.json --strict-mcp-config \
  --allowedTools "mcp__minici__minici_breakdown" --max-budget-usd 0.3 \
  --output-format json \
  "Call the minici_breakdown MCP tool with compact=true, then reply with the single word DONE." < /dev/null
```

`mcp.json`:

```json
{"mcpServers":{"minici":{"command":"minici","args":["mcp","--path","/abs/path/to/repo"]}}}
```

Result on 2026-11-29, run with `mcp.json` pointing at the built debug binary: `subtype: success`, `is_error: false`, `result: DONE`, `num_turns: 3`, no permission denials, `total_cost_usd` 0.0031. Earlier run on 2026-11-24: cost $0.104.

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

Not run: Claude Desktop is not installed on the test machine. If Desktop cannot resolve `minici` from its PATH, use the absolute path from `which minici` (untested).

### Claude Agent SDK

Python (`claude-agent-sdk` 0.2.188). Verified run: `minici` connected, `success`, `DONE`, cost $0.0064.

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

TypeScript (`@anthropic-ai/claude-agent-sdk` 0.3.331). Verified run: `minici` connected, `success`, `DONE`, cost $0.0019.

```js
import { query } from "@anthropic-ai/claude-agent-sdk";

const REPO = "/abs/path/to/repo";

for await (const message of query({
  prompt: "Call the minici_breakdown MCP tool with compact=true, then reply with the single word DONE.",
  options: {
    cwd: REPO,
    mcpServers: { minici: { type: "stdio", command: "minici", args: ["mcp", "--path", REPO] } },
    allowedTools: ["mcp__minici__minici_breakdown"],
    model: "claude-haiku-5-5",
    maxTurns: 4,
    maxBudgetUsd: 0.15,
  },
})) {
  if (message.type === "system" && message.subtype === "init") {
    console.log(message.mcp_servers.filter((s) => s.name === "minici"));
  }
  if (message.type === "result") {
    console.log(message.subtype, message.is_error, message.total_cost_usd, message.result);
  }
}
```

Both runs used a `minici` symlink on PATH pointing at the merged debug build. `max_turns` must leave room for the tool call and the final answer: `2` stopped with `error_max_turns`, `4` succeeded. The budget cap is checked after a turn, so an earlier run overshot a $0.30 cap at $0.34; use a cap with headroom.

### Plugin, skill and hooks

- `claude plugin validate <repo>` validates `.claude-plugin/marketplace.json` and reports `success: true`. `claude plugin validate .claude-plugin/plugin.json --json` validates the plugin itself: `success: true`, no errors. The safety scan and policy review are not part of that command.
- `skills/minici-cost/SKILL.md` frontmatter has only `name` and `description`. `name` matches the directory. `description` includes the "Use this skill whenever..." trigger (checked 2026-11-29).
- The plugin ships no hooks of its own. `init-hooks` writes two:
  - PreToolUse (`Edit|Write|MultiEdit`): `minici breakdown --path . --hook pre-tool-use`. 0.018 s wall time on macOS (2026-11-29, debug build).
  - PostToolUse (`Edit|Write|MultiEdit`): `minici diff --path . --compare-to HEAD`. 0.090 s on macOS (2026-11-29, debug build).
  - Both are under the 200 ms budget. Both commands are plain argv with no shell syntax, so they should run on Windows if `minici` is on PATH. Windows not tested.
- Windows gap: `skills/minici-cost/scripts/ensure_minici.sh` is bash-only (`#!/usr/bin/env bash`, `set -euo pipefail`). `SKILL.md` tells the agent to run it with `bash`. There is no PowerShell counterpart.
