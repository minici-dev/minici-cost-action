# Optimizer rules (`MINICI-*`)

Source: `crates/minici/src/optimizer.rs`. Guards and classes: `crates/minici/src/optimizer_guards.rs`.

## Equivalence classes

| Class | Meaning | `--apply` writes it? |
|---|---|---|
| `EXACT` | Same behaviour as the original step. | Yes |
| `NEAR` | Same intent, but resolver, linter or runner details differ. | Only with `--allow-near` |
| `NOT_EQUIVALENT` | Behaviour can differ from the original. | Never. Shown as a suggestion only. |

Held-back edits appear in the receipt under `suggestions` (JSON), as `Suggestion [...]` lines (table), and as `Held back` bullets (PR markdown). Rules not in the table default to `EXACT`.

## Rules

Trigger = what the pattern matches. Edit = what is written. "Skip" lists the guards that stop the rule. A skip with "not audited" means the rule's own code decides and no separate guard was added.

### Rust toolchain swaps (`--rust-tools`, default on for `accelerate`)

| Rule | Class | Trigger | Edit | Skipped when |
|---|---|---|---|---|
| `MINICI-RUST-012A` | NEAR | `pip install ...`, `pip3 install ...`, `python -m pip install ...` | `uv pip install --system ...` and an `astral-sh/setup-uv` bootstrap step. Resolver differs from pip (backtracking, index and wheel selection). | Not `--allow-near`. Already `uv`, or `pip install --upgrade pip` alone. |
| `MINICI-RUST-012B` | NEAR | `flake8`, `python -m flake8`, `black --check`, `isort --check` | `uvx ruff check` (`--extend-select I` for isort) and `uvx ruff format --check`. ruff does not run flake8 plugins and does not match black output in every case. | flake8 plugin packages (`flake8-*`, `flake8_*`) declared in requirements, pyproject, setup.cfg, tox.ini or .flake8. `[flake8] require-plugins`. `[tool.black]` keys ruff cannot honour (only `line-length`, `target-version`, `skip-string-normalization`, `skip-magic-trailing-comma`, `include`, `exclude`, `extend-exclude`, `force-exclude` pass). |
| `MINICI-RUST-012C` | NOT_EQUIVALENT | `npx eslint ...`, `eslint .`, `prettier --check` | `npx --yes @biomejs/biome lint|format|ci .`. eslint plugins, custom rules and shareable configs have no biome equivalent. | Any eslint config with `plugins`, `extends`, `plugin:` or a `"scope/rule"` key. A prettier config with `plugins`. (Suggestion only; never written.) |
| `MINICI-RUST-012D` | NEAR | `pre-commit run ...` | `uvx prek run ...` plus the uv bootstrap. prek runs the same hook config, but hook environments are built by prek. | Not `--allow-near`. |
| `MINICI-RUST-012E` | NEAR | `cargo test ...` (not `--doc`, `--bench`, or chained with `&&`) | `cargo nextest run ... && cargo test --doc` plus `taiki-e/install-action@nextest`. nextest runs each test in its own process, so output and test isolation differ. | Not `--allow-near`. |
| `MINICI-RUST-EVERYWHERE-013` | NOT_EQUIVALENT | Step runs a bespoke script (`scripts/*.py`, `tools/*.js`, `ci/*.sh`) | Suggestion only: "Rewrite as a Rust binary". The conversion and its crate build are not run, and nothing is written, even with `--allow-near`. | Not `--allow-near`; always held back. |

### Shrink (`MINICI-SHRINK-*`, `--rust-tools` not needed)

The "Skipped when" column for shrink and migrate rules is taken from the code where it was read. Entries marked "not audited" were not checked in this change.

| Rule | Class | Trigger | Edit | Skipped when |
|---|---|---|---|---|
| `MINICI-SHRINK-001` | EXACT (see open questions) | Workflow has no `concurrency` block | Adds `concurrency` with cancel-in-progress for superseded PR pushes. | Not audited. |
| `MINICI-SHRINK-002` | EXACT | Job has no `timeout-minutes` | Adds a timeout sized from measured p90 job minutes, or a default. | Not audited. |
| `MINICI-SHRINK-003` | NEAR (`--allow-near`) | `actions/checkout` without `fetch-depth`/`sparse-checkout`/`filter`, and the job and repo do not need git history | Adds `fetch-depth: 1` and `filter: blob:none`. A shallow blobless clone drops history and tags, so it is not behaviour-equivalent. | Job already sets `fetch-depth`/`filter`/`sparse-checkout`. Job runs `git describe`, `git log`, `git diff`, `git tag`, `git fetch`, `git merge-base`, `git rev-list`, or sets `fetch-tags`. Job uses history-needing actions (`codecov`, `sonar*`, `release-please`, `semantic-release`, changesets, `github-tag-action`, `semantic-version`, `gittools/actions`, goreleaser, nx/turbo affected, `minici diff`). Repo `pyproject.toml`, `setup.cfg` or `setup.py` names `setuptools-scm`, `hatch-vcs`, `versioneer` or `dunamai` (`repo_needs_git_history`). |
| `MINICI-SHRINK-004` | EXACT | `actions/upload-artifact` with `retention-days` above 7 | Sets `retention-days: 7`. | Not audited. |
| `MINICI-SHRINK-005` | EXACT | `actions/setup-node` or `setup-python` with no cache, and a known cache manager | Adds `cache:` for the detected manager (npm/yarn/pnpm or pip/poetry). | Cache already set, or the job uses uv/custom cache. |
| `MINICI-SHRINK-006` | EXACT | `actions/setup-go` with `go.sum` present | Adds `cache: true`. | Not audited. |
| `MINICI-SHRINK-007` | EXACT | `actions/setup-java` with a detected Maven/Gradle cache | Adds `cache:`. | No java cache manager detected. |
| `MINICI-SHRINK-008` | EXACT | `astral-sh/setup-uv` with uv lock present | Adds `enable-cache: true`. | Not audited. |
| `MINICI-SHRINK-009` | EXACT | Rust toolchain step with no cache | Adds `Swatinem/rust-cache@v2` after the toolchain step. | Not audited. |
| `MINICI-SEC-006` | EXACT | Workflow with no top-level `permissions` (`--security`) | Adds `permissions: contents: read`. | Not in `--security` mode. |
| `MINICI-SEC-PINACT` | EXACT | `--with-fixer` | Runs `minici-yaml-fixer` to pin actions to SHAs. | Fixer not installed. |
| `MINICI-SHRINK-GL1` | EXACT (see open questions) | GitLab job with no `interruptible` / `timeout` / `GIT_DEPTH` | Sets `interruptible: true`, `timeout: 30m`, `GIT_DEPTH: "1"`. | Not audited. |
| `MINICI-SHRINK-GL2` | EXACT | GitLab `artifacts:expire_in` longer than 7 days | Sets `expire_in: 7 days`. | Not audited. |
| `MINICI-SHRINK-BB1` | EXACT | Bitbucket step with no `max-time` / `clone.depth` | Adds `max-time: 30` and `clone.depth: 1`. | Not audited. |
| `MINICI-SHRINK-CCI1` | EXACT | CircleCI step with no `no_output_timeout` | Adds `no_output_timeout: 15m`. | Not audited. |
| `MINICI-SHRINK-CB1` | EXACT | CodeBuild `buildspec.yml` with no local cache | Adds a `cache.paths` block. | Not audited. |
| `MINICI-SHRINK-GCP1` | EXACT | Cloud Build with no `timeout` | Sets `timeout: 1800s`. | Not audited. |
| `MINICI-SHRINK-AZ1` | EXACT | Azure job with no `timeoutInMinutes` | Adds `timeoutInMinutes: 30`. | Not audited. |

### Migrate (`MINICI-MIGRATE-*`, `--to <runner>`)

| Rule | Class | Trigger | Edit | Skipped when |
|---|---|---|---|---|
| `MINICI-MIGRATE-001` | EXACT | GitHub job on an x86 runner, target is an ARM64 runner | Changes `runs-on` to the ARM64 label. | Any of the six gates fail: JEV `arm64_safe` false for a step, x86 pin (`linux/amd64`), a known x86-only image or action (`Skip`), an unlisted image or action (`Check`), GPU/KVM, or a deploy ceremony. |
| `MINICI-MIGRATE-GL1` | EXACT | GitLab `saas-linux-small-amd64` job | Changes the GitLab runner tag. | Same gates. |
| `MINICI-MIGRATE-CCI1` | EXACT | CircleCI `resource_class` with an ARM64 equivalent | Changes `resource_class` to `arm.*`. | Same gates. Only xlarge and 2xlarge reduce credits. |
| `MINICI-MIGRATE-GCP1` | EXACT | Cloud Build `N1_HIGHCPU_8` | Changes the machine type to `E2_HIGHCPU_8`. | Same gates. |
| `MINICI-MIGRATE-IR7X7` | EXACT (cross-vendor) | `--from <vendor> --to <vendor>` or a Jenkinsfile | Emits a new workflow for the target vendor from the pipeline IR. Written to `--out` or the target path. | Not audited. |

#### ARM64 guard (`optimizer_guards::arm64_job_guard`)

Applies to `MINICI-MIGRATE-001` and the other migrate runner rules. It classifies every `image:` and `uses:` reference in the job.

- `Skip` (never migrated): a `linux/amd64` pin, or a known x86-only reference: `amd64/*`, `microsoft/mssql-server-linux`, `oracle/database`.
- `Check` (not migrated until a human checks it): any reference not in the known arm64 list. The reason is not yet shown in the receipt (see open questions).
- `Ok`: every reference is in the known arm64 list: `actions/*`, `docker/*`, `astral-sh/*`, `swatinem/*`, `dtolnay/*`, `taiki-e/*`, local `./` paths, and official `node`, `python`, `golang`, `rust`, `alpine`, `ubuntu`, `debian`, `postgres`, `redis`, `mysql`, `nginx` images.

The known lists are short and hand-maintained. Extend them by PR, with a link to the vendor's arm64 documentation.

## Validation before writing

Every file that `--apply` or `--out-file` would write goes through `optimizer_validate::check_edit` first (`optimizer.rs`, before `pending_writes` is written). A file that fails keeps its original text; the other files are still written. Each run prints one `Validation` line per file in the receipt.

- Existing file: parse both texts. The edited file must keep every top-level key (only `concurrency` and `permissions` may be added), every job name and every comment line. Then the provider tool (`actionlint` for `.github/`, `circleci config validate -` for `.circleci/`) must not report more findings than the original. Then `yamllint` must not report new `(syntax)` or `(key-duplicates)` errors. Style findings (`line-length`, `truthy`, `document-start`) are not gated, because the customer's file already has them.
- New file (migrate output): must parse, and the provider tool and `yamllint` must report no syntax errors.
- Not validated: a missing tool is printed as `NOT validated`, never as ok. Not wired yet: `check-jsonschema` with the SchemaStore schemas, `glab ci lint`, and the Bitbucket, Azure, CodeBuild and Cloud Build schemas. Those files pass the parse and key checks only.

## Savings figures

Both figures are priced from the edited YAML (the head report), not from the pre-edit potential. Only edits in the set count, so with no edit the saving is 0.

- `in_place_shrink_monthly_savings_usd`: the verified compute and storage drop between the base and head reports (T40 rule).
- `arm64_migration_monthly_savings_usd`: the runner compute the ARM64 (`migrate`) edits save, from the same head report. It is 0 when the set has no migrate edit. The pre-edit potential from `engine::arm64_migration_savings_usd` is still shown by `breakdown`, not by the receipt.
- `savings_basis` labels both. `measured (...)` when `.minici/telemetry.lock.json` carries job minutes, so the job minutes drive the price. Otherwise `est. (...)` names the assumption keys in use (`prs_per_week`, `pushes_per_pr`, `runner_arm_vcpu_usd_per_min`; see `list_assumptions`).
- Held-back suggestions are not in the head YAML, so they are not priced. The receipt shows them without a saving.
- A measured figure comes only from the trial run (`minici apply --trial`, see Trial below).

## Trial (`minici apply --trial`)

Opt-in. Needs `--apply` and a write token (`GH_TOKEN` or `GITHUB_TOKEN`; only the presence is checked). Steps: create `minici/try-<short-sha>`, commit the edited workflow files, push that branch, open a draft PR (`gh pr create --draft`), wait for its CI run, then report pass or fail and job minutes before and after. It never pushes to `main` or `master`. Without a write token it prints the exact commands and changes nothing.

## Open questions

- `SHRINK-001` (cancel-in-progress) and `SHRINK-GL1` (`interruptible: true`) cancel superseded runs. That is a behaviour change, arguably `NEAR`. They are `EXACT` for now.
- `SHRINK-002` (`timeout-minutes`) and `SHRINK-GL1` (`timeout: 30m`) can kill a job that runs longer than the default. The timeout is sized from measured p90 job minutes when that data exists, but the default case is not checked. `SHRINK-002` is still `EXACT`.
- The ARM64 `Check` reason is not surfaced in the receipt. Only the job is left on x86.
- Held-back suggestions (NEAR without `--allow-near`, NOT_EQUIVALENT) are not priced. Pricing them needs a shadow run with those edits applied.
- Validation is per file, not per edit. If one edit in a file fails, the whole file's edit set is dropped.
- `validation_notes` is in the table output only. It is not in the JSON or the PR markdown yet.
