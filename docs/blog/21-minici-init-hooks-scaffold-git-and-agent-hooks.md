# minici init-hooks: Scaffold Agent Hooks and a Cost Workflow

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-init-hooks-scaffold-git-and-agent-hooks/`
> - **Meta Title:** `minici init-hooks: Agent Hooks and CI Cost Setup`
> - **Meta Description:** `minici init-hooks writes 16 files: agent hooks, MCP entries, skills and a GitHub workflow. Which three it overwrites, and what to review first.`
> - **Target Keywords:** `minici init-hooks`, `AI coding agent hooks`, `GitHub Actions cost workflow`, `MCP config CI cost`

---

**Quick answer:** `minici init-hooks` scaffolds the files that connect MiniCI to AI coding agents, editors and a GitHub Actions workflow. In an empty folder it creates 16 files, and three of them are overwritten on every run: `.minici/hooks.json`, `.mcp.json` and `.github/workflows/minici-cost.yml`. Commit or branch first, then read the diff.

## Hooks nobody wired up

Illustrative scenario: a team lets an AI agent edit workflow files all week. Nobody connected the cost check to the agent, so the first warning arrives on the monthly invoice. Wiring it up by hand means several config files in different folders, each in the format its tool expects, plus a workflow file and a skill file. Most teams stop partway.

`minici init-hooks` writes that set in one command.

## What the command writes

`minici init-hooks [--path DIR]` calls `scaffold_init_hooks` (`crates/minici/src/main.rs`, lines 1238 to 1440). It writes four groups of files:

- **Hooks:** `.minici/hooks.json`, `.claude/settings.json` and `.agents/hooks.json`. Before an edit they run `minici breakdown --path . --hook pre-tool-use`, and after an edit they run `minici diff --path . --compare-to HEAD`. The `.agents` file also matches `edit_file` and `write_file`, which the source does not tie to a named agent.
- **MCP entries:** `.mcp.json` at the root, plus `.cursor/mcp.json` and `.vscode/mcp.json`. Each starts `minici mcp`. The [MCP guide](/blog/minici-mcp-server-for-ai-agents-and-editors/) covers the tools behind them.
- **Skills:** a `minici-cost` skill folder under `.agents`, `.claude`, `.cursor` and `.github`, each with a SKILL.md and a reference file. `.agents` also gets `agents/openai.yaml`.
- **CI:** `.github/workflows/minici-cost.yml`. It runs `minici-dev/minici-cost-action@v1` on pull requests, on pull request comments that mention `@minici` from owners, members, collaborators or contributors, and on pushes to main or master.

A git pre-commit hook is added only when the folder has a `.git` directory and no pre-commit hook yet. The hook runs `minici diff` and always exits 0, so it never blocks a commit.

## Run it

```bash
mkdir hooks-demo && cd hooks-demo
minici init-hooks --path .
find . -type f | sort
```

Output, with the banner trimmed to the paths:

```text
  1. Shift-Left CLI Hooks  : ./.minici/hooks.json (.agents/hooks.json + .claude/settings.json)
  2. Universal Agent MCP   : ./.mcp.json (+ .vscode/mcp.json LSP stdio)
  3. GitHub Action Workflow: ./.github/workflows/minici-cost.yml (PR sticky cost comment + @minici bot)
  4. Multi-Agent Skill     : ./.agents/skills/minici-cost/SKILL.md (.agents, .claude, .cursor, .github)
```

The `find` command lists the 16 files it created in an empty folder with no `.git` directory, so no pre-commit hook was written:

```text
./.agents/hooks.json
./.agents/skills/minici-cost/SKILL.md
./.agents/skills/minici-cost/agents/openai.yaml
./.agents/skills/minici-cost/references/cli-and-mcp-reference.md
./.claude/settings.json
./.claude/skills/minici-cost/SKILL.md
./.claude/skills/minici-cost/references/cli-and-mcp-reference.md
./.cursor/mcp.json
./.cursor/skills/minici-cost/SKILL.md
./.cursor/skills/minici-cost/references/cli-and-mcp-reference.md
./.github/skills/minici-cost/SKILL.md
./.github/skills/minici-cost/references/cli-and-mcp-reference.md
./.github/workflows/minici-cost.yml
./.mcp.json
./.minici/hooks.json
./.vscode/mcp.json
```

## How to read the output

| File | Written on every run? | What it does |
| :--- | :--- | :--- |
| `.minici/hooks.json` | Yes | Hook definitions, the same content as `.claude/settings.json` |
| `.mcp.json` | Yes | Replaces the whole file with one `minici` server entry |
| `.github/workflows/minici-cost.yml` | Yes | Replaces any file with this name |
| `.claude/settings.json`, `.agents/hooks.json` | Only if missing | Agent hooks |
| `.cursor/mcp.json`, `.vscode/mcp.json` | Only if missing | Editor MCP entries |
| Skill folders | Only if SKILL.md is missing | Instructions for each agent |
| `.git/hooks/pre-commit` | Only if `.git` is a folder and the hook is missing | Non-blocking cost diff |

## When not to use it

- Do not run it on a branch that holds a hand-written `.mcp.json` or workflow file without committing first. Both are replaced without a prompt. The code shows that, but this article did not test a folder that already had those files.
- Every hook runs the CLI on every edit. Measure the overhead in a real agent session before you roll it out to the whole team.
- The workflow pins the `v1` tag of the action. Confirm that tag exists before you merge. The inputs in the template match the `action.yml` in this repository.
- It writes configuration only. It does not install the `minici` binary on a laptop or a CI runner.

## Questions people ask

### Will init-hooks overwrite my existing files?
Three of them, yes: `.minici/hooks.json`, `.mcp.json` and `.github/workflows/minici-cost.yml`. The rest are written only when missing. Commit first, so `git diff` shows exactly what changed.

### Does it add a git pre-commit hook to every repository?
No. It adds one only when `.git` is a folder and no pre-commit hook exists. A linked git worktree has a `.git` file instead of a folder, so it gets no hook.

### Which tools does it set up?
Claude Code (`.claude`), Cursor (`.cursor`), VS Code (`.vscode`), and skill folders under `.agents` and `.github` for the other agents named in the source comments (`crates/minici/src/main.rs`, lines 1347 to 1349).

## Where to go next
- Repo: https://github.com/minici-dev/minici-cost-action
- Tools behind the MCP entries: [MCP server guide](/blog/minici-mcp-server-for-ai-agents-and-editors/)
- Check the install after setup: [doctor guide](/blog/minici-doctor-environment-and-plugin-health/)
