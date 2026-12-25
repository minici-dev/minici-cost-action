# minici doctor: Check Your Setup and Plugin Health

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-doctor-environment-and-plugin-health/`
> - **Meta Title:** `minici doctor: Environment and Plugin Health Check`
> - **Meta Description:** `minici doctor reports the MiniCI version, machine architecture and status of seven plugins in one read-only run. Real output and what each line means.`
> - **Target Keywords:** `minici doctor`, `MiniCI plugin health`, `CI cost tool troubleshooting`, `MiniCI installation check`

---

**Quick answer:** `minici doctor` prints the MiniCI version, the machine architecture, and the status of each of its seven plugins in one run. It writes no files and exits with 0 even when a free plugin is missing, so it is a report for people, not a gate for CI. Treat the version column as a hint, because a plugin whose version check fails is shown as 0.3.0.

## A Monday question with no quick answer

Illustrative scenario: a new engineer installs MiniCI on a Monday and runs the assertion guard in a pre-commit hook. On Tuesday the hook fails because the plugin is not found. A colleague asks which version of the cost tool is on the laptop, and nobody can say without digging.

The fix is usually one missing binary. Finding it takes longer, because the core CLI and each plugin are separate programs, and nothing prints them together.

## What the command does

`minici doctor` takes no options. It prints the core version and the machine architecture, then checks each entry in the plugin registry (`crates/minici/src/plugins.rs`, `KNOWN_PLUGINS`). For each plugin it searches, in order, the two folders under your home directory, sibling checkouts next to the current directory, and then your PATH. If it finds a binary, it runs that binary with `--version` and compares the result with the minimum version in the registry. A missing GA plugin is flagged as MISSING. A missing Beta or internal plugin shows as Not Installed, which is expected.

## Run it

```bash
minici doctor
echo $?
```

Output, with bullets, banner rules, status glyphs, descriptions and `Path:` lines removed:

```text
MiniCI Core Version:    0.9.8
Architecture:           aarch64-macos
Pure Standard Library:  Verified (0 heavy external runtime deps)

Modular Plugin Health Status:
  yaml-fixer       v0.3.0  [GA (Free)]
  assertion-guard  v0.3.0  [GA (Free)]
  tia              v0.3.0  [Beta (Enterprise)]
  flaky            v0.3.0  [Beta (Pro)]
  triage           v0.3.0  [Beta (Community)]
  bisector         v0.3.0  [Beta (Pro)]
  hermit           v0.3.0  [Internal]
All core GA plugins and runtime constraints are healthy.
0
```

## How to read the output

| Line | What it tells you |
| :--- | :--- |
| Core version | The version compiled into the binary. |
| Architecture | The CPU and operating system names Rust reports for the build. |
| Pure Standard Library | Fixed text. The command does not inspect dependencies (`plugins.rs`, line 177). |
| `vX.Y.Z [tier]` | The version the binary reported, with the tier from the registry. |
| `MISSING` | A GA plugin with no binary found. The next line gives an install hint. |
| `Not Installed` | A Beta or internal plugin that is absent. |

A binary that is found but fails its `--version` call shows as 0.3.0 and counts as healthy (`plugins.rs`, line 187). The version column proves that a binary was found, not that it runs.

## When not to use it

- It checks the install, not your CI. It does not read workflows, tokens or repository settings. For workflow cost, use `minici breakdown`.
- Do not gate a build on it. It exits 0 even when a GA plugin is missing (`plugins.rs`, line 227).
- It runs each plugin it finds with `--version`, and the search includes sibling checkouts relative to the current directory. Run it from a folder you trust.

## Questions people ask

### Does `minici doctor` change anything on my machine?
It writes no files. It does start each plugin binary it finds with `--version`, so a binary on your PATH or in a sibling checkout runs with that one argument.

### Why does doctor show a broken plugin as healthy?
A failed `--version` call falls back to 0.3.0, and 0.3.0 meets the minimum (`plugins.rs`, lines 187 and 264). Read a healthy line as "binary found," then run the plugin's own verb to confirm it works.

### What do I do with a MISSING line?
Install the plugin binary by another route. `minici plugin install` does not download anything. It checks for the binary and, if it is missing, tells you to build the plugin and copy the binary into `~/.minici/plugins/bin`. The plugin guide explains the details.

## Where to go next
- Repo: https://github.com/minici-dev/minici-cost-action
- Plugin commands: [plugin guide](/blog/minici-plugin-install-list-remove/)
- Agent and CI scaffolding: [init-hooks guide](/blog/minici-init-hooks-scaffold-git-and-agent-hooks/)
