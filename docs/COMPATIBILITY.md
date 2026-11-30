# MiniCI Compatibility

Verification status per client. Tested on macOS (Darwin 24.1.0) with Claude Code 2.1.309. The Claude Code, MCP, plugin and Agent SDK checks were re-run on 2026-11-30 against a `minici` debug build of `t/T20` merged with `t/T17` (which includes `t/T15`); the server reports `serverInfo.version` 0.9.0. Agent SDK versions: `claude-agent-sdk` 0.2.189 (Python, installed in a scratch venv) and `@anthropic-ai/claude-agent-sdk` 0.3.332 (TypeScript, installed in a scratch directory). Claude Desktop was not run.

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

`tools/list` schemas validate under JSON Schema draft 2020-12 (`Draft202012Validator.check_schema`, jsonschema 4.26.0, 2026-11-30: all 9 valid).

Window and assumptions params (T15/T17), 9 tools:

- The window keys (`window`, `days`, `date`, `since`, `until`, `tz`) are advertised on `minici_breakdown` and `minici_sync_live`. Both handlers read them through `mcp_window_args`.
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

Verified 2026-11-30: user scope added in an isolated `CLAUDE_CONFIG_DIR`, and `claude mcp list` reported `minici ... ✔ Connected`. Project scope in a scratch directory wrote `.mcp.json` with `type: stdio`. On 2026-11-29, `claude mcp list` showed the project entry as `Pending approval` until a user approved it in an interactive `claude` session.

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

Result on 2026-11-30, run with `mcp.json` pointing at the built debug binary: `subtype: success`, `is_error: false`, `result: DONE`, `num_turns: 3`, no permission denials, `total_cost_usd` 0.0054. A `stream-json` re-run (cost 0.0029) showed the `mcp__minici__minici_breakdown` tool_use event. Earlier runs: 2026-11-29 cost $0.0031; 2026-11-24 cost $0.104.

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

Python (`claude-agent-sdk` 0.2.189). Verified 2026-11-30: `minici` connected, `success`, `DONE`, cost $0.0102.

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

TypeScript (`@anthropic-ai/claude-agent-sdk` 0.3.332). Verified 2026-11-30: `minici` connected, `success`, `DONE`, cost $0.0018.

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

- `claude plugin validate .` reports "Validation passed" on 2026-11-30, with no findings. `claude plugin validate .claude-plugin/plugin.json --json` validates the plugin itself: `success: true`, no errors or warnings. The safety scan and policy review are not part of that command.
- `skills/minici-cost/SKILL.md` frontmatter has only `name` and `description`. `name` matches the directory. `description` includes the "Use this skill whenever..." trigger (checked 2026-11-30).
- The plugin ships no hooks of its own. `init-hooks` writes two:
  - PreToolUse (`Edit|Write|MultiEdit`): `minici breakdown --path . --hook pre-tool-use`. 0.01 s wall time on macOS (2026-11-30, debug build).
  - PostToolUse (`Edit|Write|MultiEdit`): `minici diff --path . --compare-to HEAD`. 0.09 s on macOS (2026-11-30, debug build).
  - Both are under the 200 ms budget. Both commands are plain argv with no shell syntax, so they should run on Windows if `minici` is on PATH. Windows not tested.
- Windows gap: `skills/minici-cost/scripts/ensure_minici.sh` is bash-only (`#!/usr/bin/env bash`, `set -euo pipefail`). `SKILL.md` tells the agent to run it with `bash`. There is no PowerShell counterpart.
