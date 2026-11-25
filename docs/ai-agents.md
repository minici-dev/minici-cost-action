# Using minici with AI agents

minici works without an LLM: `breakdown` names the costly jobs, `diff` prices a branch against `main`, and `shrink` previews the YAML fix. Agents add a conversational layer over the same engine through the MCP server (`minici mcp`, see [mcp-and-plugins.md](mcp-and-plugins.md)). The agent never computes a price; it calls a tool and quotes the result.

## What the tools return to an agent

| Question | Tool | Default reply |
| :--- | :--- | :--- |
| What costs the most in this repo's CI? | `minici_breakdown` | About 2.5 KB digest: monthly cost, top jobs with file, job id, runner, USD per month. |
| What will this PR add? | `minici_diff` | About 2.5 KB digest: monthly delta, job-count delta, changed jobs. Needs a git repo. `compare_to` defaults to `main`. |
| Fix the most expensive workflow. | `minici_shrink` | About 2 KB digest: edit counts per rule, first edits, `verified_monthly_savings_usd`. Writes nothing unless `apply` and `confirm_write` are both `true`. |

Pass `compact: false` (breakdown, diff) or `full: true` (shrink) for the full report. Those are 90 to 120 KB and overflow small local models.

`minici_shrink` edits every workflow file in the repo. It has no per-workflow filter. `verified_monthly_savings_usd` is the saving from exactly those edits, re-priced. The CLI and the agent both report it.

## Setup per agent

All agents start the same server: `minici mcp --path <repo>`. Use an absolute path to the binary if `minici` is not on the agent's `PATH`.

### Claude Code

```bash
claude mcp add --transport stdio --scope project minici -- minici mcp --path .
```

### Cline CLI (`npm i -g cline`)

Cline reads MCP servers from `cline_mcp_settings.json` in its data directory (`~/.cline/data/settings/`):

```json
{ "mcpServers": { "minici": { "command": "minici", "args": ["mcp", "--path", "/abs/path/to/repo"] } } }
```

Run with OpenRouter (the key comes from the environment; do not pass it with `-k`, which saves it to disk):

```bash
OPENROUTER_API_KEY=... cline -P openrouter -m openai/gpt-4o-mini -y "What costs the most in this repo's CI?"
```

`-y` auto-approves every tool, including shell commands. In one run Cline tried `git push` after a fix task. Use a scratch checkout.

### Command Code (`npm i -g command-code`)

```bash
cmd mcp add-json minici '{"command":"minici","args":["mcp","--path","."]}'
cmd -p "What costs the most in this repo's CI?"
```

The MCP registration works. `cmd -p` requires a Command Code account (`cmd login`), so it was not run in this evaluation.

### Any OpenAI-compatible model (OpenRouter, Ollama)

`scripts/mcp_agent_eval.py` is a stdlib-only MCP client that runs the three tasks against a model and scores the run:

```bash
python3 scripts/mcp_agent_eval.py --setup-fixture /tmp/fx            # small git repo with a PR change
OPENROUTER_API_KEY=... python3 scripts/mcp_agent_eval.py --provider openrouter --model qwen/qwen-2.5-72b-instruct --repo /tmp/fx
python3 scripts/mcp_agent_eval.py --provider ollama --model qwen2.5:7b --repo /tmp/fx
```

## Evaluation results

Repo for hosted models: `ggml-org/llama.cpp` workflows (65 files, 154 jobs) with one PR edit (a job moved from `ubuntu-26.04` to `macos-latest`). Local models used a 3-workflow fixture. Ground truth: the top job is `ios-xcode` at $375.84/mo (llama.cpp); the PR adds about $194/mo.

"Success" means: task 1 names the top job; task 2 states the monthly delta; task 3 calls `minici_shrink` and files change on disk. "Halluc." counts dollar figures in the final answer that appear in no tool output (checked by script; 0 in every run).

| Agent / model | T1 top cost | T2 PR delta | T3 fix | Tool calls (T1 / T2 / T3) | Wrong args | Halluc. |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| Cline CLI + openai/gpt-4o-mini | pass | pass | partial (see notes) | breakdown / diff / breakdown, shrink, migrate | 1 (`to` on migrate) | 0 |
| openai/gpt-4o-mini | pass | pass | pass | breakdown / diff / breakdown, shrink, migrate | 0 | 0 |
| meta-llama/llama-3.3-70b-instruct | pass | pass | pass | breakdown / diff / shrink | 0 | 0 |
| qwen/qwen-2.5-72b-instruct | pass | pass | pass | breakdown / diff / breakdown, shrink | 0 | 0 |
| mistralai/mistral-small-3.2-24b | pass | pass | fail before the description fix, pass after | breakdown / diff / breakdown (then shrink) | 0 (1 after fix) | 0 |
| ollama qwen2.5:7b | pass | pass | pass | breakdown / diff / breakdown, shrink | 0 | 0 |
| ollama qwen3.5:9b | pass | pass | pass | breakdown / diff / breakdown, shrink, shrink | 0 | 0 |
| ollama gpt-oss:20b | pass* | pass | pass | breakdown / diff / breakdown, shrink, migrate | 0 | 0 |
| ollama deepseek-coder-v2-tool-calling:16b | fail | fail | fail | none (never calls a tool) | n/a | n/a |
| Command Code CLI | blocked | blocked | blocked | needs `cmd login` | n/a | n/a |
| google/gemini-2.5-flash, anthropic/claude-haiku-4.5 | blocked | blocked | blocked | OpenRouter returned 402 (credit limit) | n/a | n/a |

\* The answer named the right job as "the macOS job in ci.yml" instead of by job id; the script's exact-id check scored it a miss.

### What went wrong, and what changed

- **Oversized replies.** `minici_breakdown` and `minici_shrink` returned 117 KB and 89 KB by default. Now they return digests unless asked.
- **Two shrink savings.** The shrink reply carried `in_place_shrink_monthly_savings_usd` ($882/mo, a model that assumes ARM64 and caching) next to a verified saving of $97/mo. A model quoted the $882 figure as "the verified saving". The digest now carries only the verified figure.
- **Unknown argument `to`.** Cline passed `to: "github-arm64"` to `minici_migrate`; the schema only knew `target`, so the server silently used its default. `to` is now accepted as an alias and `target` lists its values.
- **Models fixing without being asked.** gpt-4o-mini, via Cline, set `apply` and `confirm_write` on a read-only question and rewrote 63 files in a scratch copy. `confirm_write` stops a bare `apply` but not a model that sets both. The tool descriptions now say never to set them for a question. Run agents on a clean branch.
- **Stopping at the report.** Mistral answered "fix it" by describing the fix. The `minici_breakdown` description now points to `minici_shrink`.
