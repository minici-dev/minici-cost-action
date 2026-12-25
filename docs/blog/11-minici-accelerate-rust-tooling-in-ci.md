# MiniCI accelerate: Rust Tooling in CI, Priced Before You Merge

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-accelerate-rust-tooling-in-ci/`
> - **Meta Title:** `MiniCI accelerate: Rust tooling swaps in CI, priced`
> - **Meta Description:** `Swap pip, black, eslint and cargo test for uv, ruff, biome and nextest in CI. See how MiniCI accelerate prices the change before you merge.`
> - **Target Keywords:** `Rust tooling in CI`, `uv instead of pip GitHub Actions`, `cargo nextest CI`, `ruff biome CI speed`

---

**Quick answer:** `minici accelerate` proposes replacing CI steps that use pip, flake8, black, eslint, prettier and cargo test with uv, ruff, biome and nextest. It can also generate a Rust wrapper crate for a standalone CI script. The wrapper still runs the original script, and its receipt includes the shrink edits too. A plain run is a dry run that prints the cost and billed-minute change, and `--apply` writes the verified YAML patches and crates.

## The test job that spends its first minutes installing

Illustrative scenario: a test job starts by installing Python tools with pip, runs flake8 and black, and then runs `cargo test`. Every step is correct, and nobody has measured how many minutes the setup takes. The job runs on every push, so those minutes are billed on every push.

A faster tool cuts billed minutes on every run, and the saving repeats for every pull request. The place to look is the workflow file, because the slow part is usually a single line that nobody revisits.

## What accelerate changes

The help text says `accelerate` swaps CI steps to Rust toolchains (uv, ruff, biome, nextest) and, with `--apply`, can generate a Rust wrapper crate for a CI script, and the wrapper still runs the original script. It has two rule families. MINICI-RUST-012 rewrites steps. For example, `pip install ...` becomes `uv pip install --system ...`. The legacy tools it targets are pip, flake8, black, eslint, prettier and cargo test (`minici shrink --help` lists the same set). MINICI-RUST-EVERYWHERE-013 converts standalone scripts under `scripts/`, `tools/`, `ci/` or `.github/scripts/` into cached Rust binaries. With `--apply`, those land under `.minici/rust-everywhere/`.

Accelerate also runs the shrink rules, which is why its receipt lists shrink edits next to the Rust ones. Both Rust families are on by default for this command.

## Run it

```bash
minici accelerate --help
minici accelerate --path .
minici accelerate --path . --format json | grep -o 'MINICI-RUST[A-Z0-9-]*'
minici shrink --path . --rust-tools --format json
```

On the MiniCI repository, the accelerate plan prints this receipt, trimmed to the lines that matter:

```
MINICI SURGICAL WORKFLOW ACCELERATE RECEIPT (7 file(s), 25 edit(s) • DRY-RUN)
  • Monthly Compute : $948.27/mo -> $811.44/mo (-136.83/mo • -14.4%)
  • Billed Mins/Run : 104.0m -> 90.0m (-14.0m/run)
  • Artifact Storage: $94.72/mo -> $18.95/mo (-75.77/mo)
```

The grep line prints the two Rust rule IDs the plan proposed on this repository:

```
MINICI-RUST-012E
MINICI-RUST-EVERYWHERE-013
```

The same repository under `shrink` alone shows -77.94/mo and 10.0 fewer billed minutes per run. Under `shrink --rust-tools`, which turns on only the toolchain swaps, the verified compute change is -107.38/mo and 12.0 minutes per run. So on this repository, the nextest edit accounts for about $29.44/mo and 2.0 minutes per run, and the script converter accounts for the rest: $29.45/mo and 2.0 minutes. Those are differences between plan runs, not separate measurements.

## How to read the output

| Item | What it means | What to check |
| --- | --- | --- |
| MINICI-RUST-012 edits | A step rewritten to a Rust tool | Does your runner image have the tool? |
| MINICI-RUST-EVERYWHERE-013 | A script proposed for conversion to a Rust binary | Who owns the new crate? |
| MINICI-SHRINK edits | The shrink rules, unchanged | See the shrink post |
| Billed Mins/Run | Minutes per run, before and after | The number to watch after merge |

## When not to use it

- **Tests can change.** Swapping pip for uv or black for ruff changes the tools and their defaults. Run your suite on a branch before you merge. The receipt runs no scripts, tests or jobs, but it runs `cargo check` on a generated crate in a temp directory.
- **Nextest runs each test in its own process.** A test that depends on state shared across the run can pass under `cargo test` and fail under nextest.
- **The converter is always on in accelerate.** The command has no flag to turn it off. If you want the toolchain swaps alone, use `minici shrink --rust-tools`.
- **Converted scripts are crates.** Someone has to maintain them, and any job that builds them needs a Rust toolchain on its runner.

## Questions people ask

### Will accelerate change what my tests check?

It changes the tools that run them, not the tests. Whether a test still passes is for your test run to decide. The receipt reports cost and minutes, and it does not run your suite.

### Why does the accelerate receipt include shrink edits?

Accelerate runs the shrink rules too, so one receipt covers both sets. On this repository, 23 of the 25 edits are shrink rules and two are Rust rules.

### Can I get only the toolchain swaps?

Yes. `minici shrink --path . --rust-tools` turns on the toolchain rules without the script converter. Shrink leaves the converter off unless you pass `--rust-everywhere`.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Accelerate CI toolchains with native Rust tooling](/blog/accelerate-ci-toolchains-with-native-rust-tooling/)
- [MiniCI shrink: verified workflow cuts before you merge](/blog/minici-shrink-verified-workflow-optimizations/)
