# MiniCI MCP Server: 8 CI Cost Tools for AI Agents

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-mcp-server-for-ai-agents-and-editors/`
> - **Meta Title:** `MiniCI MCP Server: 8 CI Cost Tools for AI Agents`
> - **Meta Description:** `Run minici mcp to give an AI agent or editor 8 CI cost tools over local stdio. Tool list, the two write flags, and the calls that reach GitHub.`
> - **Target Keywords:** `MCP server for CI cost`, `AI agent GitHub Actions cost`, `minici mcp`, `CI/CD FinOps tools`

---

**Quick answer:** `minici mcp` runs a JSON-RPC 2.0 server over standard input and output that exposes eight MiniCI tools: breakdown, diff, sync_live, permissions, anomalies, shrink, migrate and ask. An agent or editor that speaks MCP can call them to get cost figures computed from the repository's own workflow files. Only shrink and migrate can change workflow files, and only when the call sets `apply` to true and either `confirm_write` is true or the `MINICI_MCP_ALLOW_APPLY` variable is set to 1.

## A matrix that grew while nobody was looking

Illustrative scenario: a platform engineer asks an AI editor to add Windows and macOS runners to a test matrix. The agent writes valid YAML, then says the change adds "a few dollars a month." That number came from the model's memory of runner prices, not from the repository, and the pull request looked fine.

A month later the matrix has 28 jobs instead of 4, because a second axis was added on another branch.

MiniCI already computes these figures from the workflow files. The MCP server lets an agent call the same code while it edits the YAML, so the figure it quotes comes from the repository.

## What `minici mcp` does

`minici mcp` reads JSON-RPC 2.0 requests from standard input and writes responses to standard output. The help text says it accepts both newline-delimited JSON and Content-Length framing (`crates/minici/src/main.rs`, the `mcp` entry in the help output). It opens no listening port. An editor or agent starts it as a child process and talks to it over the pipe. The `--path` flag sets the repository that tools use when a call does not pass its own `path`.

The server advertises eight tools:

| Tool | What it answers | Inputs worth knowing |
| :--- | :--- | :--- |
| `minici_breakdown` | Workflow cost, quota burn, developer wait time, per-job YAML line spans | `format` (json or slack), `compact`, `live`, `sync_first` |
| `minici_diff` | Cost change for a pull request against a base branch | `compare_to` |
| `minici_sync_live` | Pulls GitHub Actions telemetry, or imports a billing CSV | `repo`, `billing_csv`, `window_days`, `max_runs` |
| `minici_permissions` | CI token scope audit and telemetry field coverage | `repo`, `vendor`, `billing_csv`, `live` |
| `minici_anomalies` | Spend velocity, projected month-end bill, quota exhaustion | `format`, `live`, `sync_first` |
| `minici_shrink` | Comment-preserving YAML optimizations, checked with a shadow diff | `apply`, `confirm_write`, `security`, `rust_tools` |
| `minici_migrate` | Runner migration or cross-platform CI translation | `from`, `target`, `apply`, `confirm_write` |
| `minici_ask` | Answers a plain-language cost question with deterministic figures | `question` (required), `compare_to` |

## Run it

Ask the server for its tool list. The two requests go in on standard input, and the process exits when input ends.

```bash
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | minici mcp --path .
```

Output, trimmed to the start of each response:

```text
{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"minici",...}}}
{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"minici_breakdown","description":"Calculate ...
```

The second response holds the eight tool definitions. An agent reads their input schemas to choose arguments. To wire the server into a repository, `minici init-hooks` writes a `.mcp.json` entry that starts `minici mcp`.

## How to read the output

- `protocolVersion` names the MCP revision. The server answered with `2024-11-05`.
- `inputSchema` lists each tool's arguments. A call that omits `path` uses the `--path` value.
- Writes need two conditions. `minici_shrink` and `minici_migrate` change files only when `apply` is true and either `confirm_write` is true or `MINICI_MCP_ALLOW_APPLY` is set to 1 (`crates/minici/src/main.rs`, lines 417 to 421 and 449 to 453).
- `minici_sync_live` saves a lockfile or a telemetry snapshot in the target directory (`crates/minici/src/main.rs`, lines 344 to 385).

## When not to use it

- The server lives only as long as the editor keeps its process open. It is a tool for one developer's machine. For a comment on every pull request, the GitHub Action is the right place.
- Path arguments are not checked against `--path`. A call can point a tool at any directory the user can read, so give agents only the access you would give a developer.
- Calls that set `live` or `sync_first`, the sync tool, or a path written as `owner/repo` reach GitHub. A path written as `owner/repo` is cloned from GitHub when it is resolved (`crates/minici/src/main.rs`, around line 862).
- The figures are estimates from the rate catalog and your inputs, not your invoice. To reconcile against billing data, pass a CSV to `minici breakdown --billing-csv`.

## Questions people ask

### Does `minici mcp` send my workflow files anywhere?
The server itself opens no listening port. Outbound requests happen when a call asks for live data, names a repository as `owner/repo`, or runs the sync tool without `billing_csv`. The ask tool's endpoint must be a loopback address or a local file, so it cannot point at a remote host. The `minici ask --help` text describes that endpoint.

### Can an agent change my workflow files through this server?
Only `minici_shrink` and `minici_migrate`, and only with `apply` set to true plus either `confirm_write` or `MINICI_MCP_ALLOW_APPLY` set to 1. Leave that variable unset in shared agent configuration files.

### Which editors can use it?
Any client that can start a command and speak MCP over standard input and output. `minici init-hooks` writes a `.mcp.json` at the repository root, plus `.cursor/mcp.json` and `.vscode/mcp.json` when those files do not exist yet.

## Where to go next
- Repo: https://github.com/minici-dev/minici-cost-action
- Hooks and config files: [init-hooks guide](/blog/minici-init-hooks-scaffold-git-and-agent-hooks/)
- Check what is installed first: [doctor guide](/blog/minici-doctor-environment-and-plugin-health/)
