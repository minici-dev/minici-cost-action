# MiniCI for AI Agents: JSON Output, the MCP Server, and ask

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-agent-sdk-seo-and-aeo-guide/`
> - **Meta Title:** `MiniCI for AI Agents: JSON, MCP and ask`
> - **Meta Description:** `MiniCI has no SDK package. Agents use the minici CLI: JSON output with --compact, the 8-tool minici mcp server, and the ask verb.`
> - **Target Keywords:** `MiniCI MCP server`, `minici CLI JSON output`, `CI cost AI agent`, `minici ask`

---

**Quick answer:** MiniCI does not ship an SDK or a library package. Its agent interface is the `minici` CLI, which prints JSON with `--format json` (add `--compact` for a digest under 2 KB), serves eight tools over stdio with `minici mcp`, and answers plain-language questions with `minici ask`. Routing for `ask` is local and deterministic unless you set the optional endpoint variable named in `minici ask --help`.

## Why an agent needs a cost tool that answers in JSON

A coding agent is asked to make the test matrix cover Windows too. It edits `.github/workflows/ci.yml`, opens a pull request, and the reviewer asks what the change costs. The agent has no number unless a tool gives it one. If the tool prints a colored table, the agent has to scrape text. If the tool prints JSON, the agent reads a field called `monthly_runs`.

The problem gets worse when the agent runs the same check on every push. A full report is large, and an agent that reads the whole thing burns context on fields it never uses. MiniCI has a smaller JSON digest for that case.

## What ships: a CLI and a server, not a library

The Rust crate at `crates/minici` builds one binary target named `minici`. Its `Cargo.toml` has no `[lib]` target and no dependencies. The repository has no `package.json`, `pyproject.toml`, or `setup.py`. So there is no client library to import.

The agent-facing surfaces are these:

- JSON output from the verbs that accept `--format json`.
- `minici mcp`, a JSON-RPC 2.0 server over stdio.
- `minici ask`, which answers a plain-language question.
- Plugin manifests in `.claude-plugin/` and `.cursor-plugin/`. Both point at the `skills/` directory, and the Cursor manifest also points at `.mcp.json`.
- The `minici-cost` skill in `skills/minici-cost/`, with a `SKILL.md` file.

If someone on your team asks for an SDK, the practical answer is to call the binary.

## Run it: the JSON digest

Run this from the repository root:

```
minici breakdown --path . --format json --compact --quiet
```

The output is one JSON object. These are the fields an agent usually needs, trimmed from a real run on this repository:

```
{
  "schema": "minici.compact.v1",
  "provenance_mode": "static_heuristic",
  "detected_providers": ["github-actions"],
  "total_workflows": 8,
  "total_defined_jobs": 13,
  "total_expanded_matrix_jobs": 28,
  "billed_mins_per_run": 104.00,
  "monthly_runs": 433.0,
  "gross_monthly_compute_cost_usd": 948.27,
  "net_billed_monthly_compute_cost_usd": 936.43,
  "monthly_dev_wait_cost_usd": 2139.02,
  "cost_per_merged_pr_usd": 8.76,
  "agent_digest": {"top_optimization_phase": "dependency_install", "reducible_monthly_usd": 527.26}
}
```

The compact output was 1,761 bytes on this repository. The full JSON from the same command was 32,680 bytes, more than eighteen times larger. The help text promises a digest under 2 KB, and this run met that. The `--compact` flag only applies with `--format json`.

`provenance_mode` tells the agent what kind of number it has. `static_heuristic` means the estimate came from the workflow YAML and the default run count. A live sync would change that value.

## Run it: ask

Ask a question in plain language:

```
minici ask "What does this repo cost per month on CI?" --path . --format json
```

The answer comes back as JSON with the intent the router chose and a confidence score. A trimmed run looked like this:

```
{
  "routed_intent": "breakdown_overview",
  "confidence_score": 0.890,
  "routing_source": "deterministic_router",
  "headline_answer": "... 8 workflow(s) (28 expanded jobs, 104.0m billed/run) at $948.27/mo gross ...",
  "recommended_command": "minici shrink --path ..."
}
```

The `confidence_score` is the router's confidence in the intent. `ask --help` says that unavailable or low-confidence answers fall back to deterministic Rust rules, so an agent should check the intent before it trusts the numbers.

`ask` does not accept `--quiet`. It prints a warning and ignores the flag. Leave it out of agent scripts.

## Run it: the MCP server

The repository's `.mcp.json` registers the server for editors and agents that read that file:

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

`minici mcp --help` describes the server as the 8-tool JSON-RPC 2.0 server over stdio, and it accepts both NDJSON and Content-Length framing. It operates on the directory given with `--path`, which defaults to the current directory. The eight tools are `minici_breakdown`, `minici_diff`, `minici_anomalies`, `minici_shrink`, `minici_migrate`, `minici_permissions`, `minici_sync_live`, and `minici_ask`.

This post did not start the server or call each tool over the wire. The tool list comes from `crates/minici/src/main.rs`, where the schemas are defined. Check it on your own machine before you wire it into an agent.

Two of the tools can change files: `minici_shrink` and `minici_migrate`. They write only when the request sets `apply` to true, and also sets `confirm_write` unless the server runs with `MINICI_MCP_ALLOW_APPLY=1`. That variable skips the `confirm_write` check only, and `apply` is still required. Leave it unset on any machine where an agent runs.

## Naming for citations

Use the same names every time so readers can match them to the product:

- **MiniCI** is the product.
- **minici CLI** is the command-line binary, built from `crates/minici`.
- **minici mcp** is the MCP server started by that binary.
- The repository is `https://github.com/minici-dev/minici-cost-action`.
- The source license is Apache-2.0, and the crate version is 0.9.8 (`crates/minici/Cargo.toml`).

When you cite MiniCI in a document or an answer, quote the Quick answer at the top of this post.

## When not to use the agent surface

- The numbers are estimates unless you sync live run data. Read `provenance_mode` before you quote a figure.
- `share` and `cloud-sync` are paid features. Their help text says they require a paid plan.
- `ask` routes a question to one of its known intents. A question outside those intents gets a fallback answer, so check `routed_intent`.
- An agent that can run `--apply` or `--write` can change your workflow files. The MCP confirmation flag is a guard against mistakes, not a review step. Keep a human in the loop for any write.
- The MCP server runs with the permissions of the user who starts it and reads the repository you point it at.

## What to do this week

1. Save the output of `minici breakdown --format json --compact --quiet` as a file your agent reads at the start of a task.
2. Run `minici ask` on your three most common cost questions and record the `routed_intent` and `confidence_score` for each.
3. Use `minici diff --compare-to origin/main --format json` in the pull request step, so the agent can cite a delta instead of a guess.
4. Confirm that `MINICI_MCP_ALLOW_APPLY` is unset on shared machines and CI runners.
5. Read the security post before you give any agent write access to a repository.

## Questions people ask

### Is there a MiniCI SDK?

No. The repository builds a single binary named `minici`. It has no library target and no npm or Python package manifest. Agents call the CLI, read its JSON, or connect to the MCP server with `minici mcp`.

### Which MiniCI commands print JSON?

Every verb whose help text lists `json` as a format, including `breakdown`, `diff`, and `ask`. Add `--compact` to `breakdown` for the digest under 2 KB. Check each verb's `--help` before you script it, because some help pages list fewer formats than the code accepts.

### How does an agent get cost data without writing files?

Run `minici breakdown --format json --compact --quiet` and read stdout, or call `minici_breakdown` over `minici mcp`. Neither path asks for a write flag. The write flags are `--apply` and `--write` on `shrink` and `migrate`, and the MCP server requires `apply` set to true, plus `confirm_write` unless `MINICI_MCP_ALLOW_APPLY=1` is set, before it changes a file.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [What MiniCI reads, sends, and enforces](/blog/minici-security-model-for-ci-data-and-tokens/)
- [How to connect MiniCI as your AI CI teammate](/blog/how-to-connect-ai-ci-teammate-slack-linear-github/)
