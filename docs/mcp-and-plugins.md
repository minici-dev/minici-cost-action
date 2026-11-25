# MCP server and agent plugin

Two ways to give an AI agent the cost tools: the MCP server (`minici mcp`), and the Claude Code plugin, which bundles the `minici-cost` skill and the same MCP server.

## MCP server

`minici mcp --path <dir>` serves JSON-RPC 2.0 over stdio. It accepts newline-delimited JSON and `Content-Length` framing. `--path` defaults to the current directory.

It exposes eight tools:

| Tool | What it does |
| :--- | :--- |
| `minici_breakdown` | Cost, quota, and wait-time breakdown for a repo. |
| `minici_diff` | Cost delta between a base ref and the working tree. |
| `minici_shrink` | Suggested YAML fixes, with a before/after diff. |
| `minici_migrate` | Runner or platform migration options, with payback. |
| `minici_anomalies` | Spend anomaly check. |
| `minici_sync_live` | Pull live run data from the CI provider. Needs a token. |
| `minici_permissions` | Token scope and telemetry coverage check. |
| `minici_ask` | Answer a plain-language cost question. Uses the offline router unless `MINICI_JEV_URL` is set. |

### Connect a client

Project-level `.mcp.json` (the same file `minici init-hooks` writes):

```json
{
  "mcpServers": {
    "minici": {
      "command": "minici",
      "args": ["mcp"]
    }
  }
}
```

Claude Code, from the command line:

```bash
claude mcp add --transport stdio --scope project minici -- minici mcp --path .
```

Check the connection with `claude mcp list`.

### Reply size

`minici_breakdown` and `minici_diff` return a short digest by default (`compact: false` for the full report). `minici_shrink` returns a digest with `verified_monthly_savings_usd`, and `full: true` returns every edit. `minici_migrate` accepts `to` as an alias for `target`. See [ai-agents.md](ai-agents.md) for per-agent setup and measured results.

### Known limits

- Arguments are checked loosely. An unknown `path`, `ref`, `vendor`, or `target` can return an empty result rather than an error. Only `minici_sync_live` rejects a bad argument. Check the output before you act on it.
- `minici_diff` compares against the `main` ref. In a repository whose base branch is `master`, a bad ref returns zero base jobs with no error.
- `minici_ask` answers offline unless `MINICI_JEV_URL` (or `JEV_SYSTEMONE_URL`) is set. With it set, the question text is sent to that endpoint. See [security.md](security.md#network-use).

## Claude Code plugin

The plugin lives at the repository root. Its manifest is `.claude-plugin/plugin.json`, its marketplace entry is `.claude-plugin/marketplace.json`, and it ships the `minici-cost` skill (`skills/minici-cost/SKILL.md`) and `.mcp.json`.

Install from the marketplace:

```bash
claude plugin marketplace add minici-dev/minici-cost-action
claude plugin install minici-cost@minici
```

Or load a local clone for development:

```bash
claude -p --plugin-dir /path/to/minici-cost-action "Run a cost breakdown for this repo"
```

The plugin adds no hooks. It does not run network calls when it loads. The skill's bootstrap script (`scripts/ensure_minici.sh`) can download a release or run `cargo install` when the skill asks it to. The script needs Bash. On Windows, use Git Bash or WSL.

The plugin's `version` field is `0.9.1` and does not match the CLI version. Use the CLI version (`minici --version`) for bug reports.

## Other agents

`.cursor-plugin/plugin.json` provides a Cursor plugin bundle. The `skills/minici-cost/` folder works with any agent that reads `SKILL.md` files. These paths are in the repository. Only the Claude Code plugin was exercised in this release.
