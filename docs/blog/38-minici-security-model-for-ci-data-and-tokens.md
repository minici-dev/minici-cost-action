# What MiniCI Reads, Sends, and Enforces in Your CI

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-security-model-for-ci-data-and-tokens/`
> - **Meta Title:** `MiniCI Security Model for CI Data and Tokens`
> - **Meta Description:** `What the MiniCI CLI, GitHub Action, and MCP server read and send, which controls the code enforces, and a checklist for any CI cost vendor.`
> - **Target Keywords:** `CI cost tool security review`, `CI token least privilege`, `MCP server write guard`, `CI vendor security questions`

---

**Quick answer:** The MiniCI CLI has no external Rust crates, reads your pipeline files and a few manifests on the runner, and needs no token for a local run. Some controls are enforced in code: the MCP server changes files only when a confirmation flag is present, though an environment variable can skip that flag. Ambient credentials are read before consent is checked, and consent only decides whether a token is used. Other claims are only partly true or not implemented, including the checksum fail-closed story for the Action and any verification of plugin binaries.

## Why a security lead reads a CI cost tool differently

A CI cost tool sees your pipeline definitions and sometimes your tokens. A security page is a claim, and the code is the control. This post separates the two.

## What it reads on the runner

The local breakdown reads your pipeline files, plus manifest and Terraform files to classify your stack (`detect_language_and_iac_signals` in `crates/minici/src/engine.rs`). `SECURITY.md` says MiniCI does not read application source. Manifests and Terraform are not application code, but they are more than CI YAML, so say so in your review.

It also caches provider API responses in `~/.minici/http_etag_cache` and fetched workflow files in `~/.minici/cache/repos/`. On a shared runner, those are data at rest.

## What it sends, and when

In the code paths I reviewed, a local breakdown makes no network calls. The engine module, `crates/minici/src/engine.rs`, contains no HTTP code and no process spawning. For a local path, `resolve_target_to_dir_ext` in `crates/minici/src/main.rs` returns before the remote branch runs.

Network calls happen in these cases:

- A remote target, such as `--repo owner/name`, fetches workflow files through the provider API.
- `--live`, `sync`, and `telemetry pull` call GitHub, GitLab, or Bitbucket APIs.
- `comment ... --post` writes a note or comment through the provider API.
- `share` and `cloud-sync` send data to the MiniCI API when you have a key. `share` uploads the rendered report, including workflow file and job names. The payload also carries the repo slug, the provider, and cost totals (`crates/minici/src/main.rs`, lines 5029-5038).
- `cloud-price --live` queries an upstream pricing API, gated by an `allow_network` flag that is off by default.
- `ask` routes a question locally, unless you set the endpoint variable that `minici ask --help` names. When that variable is set, the question can leave the machine.

## Tokens: what is read, and when

Explicit tokens from environment variables are used as given. That covers `GITHUB_TOKEN`, `GH_TOKEN`, the `MINICI_` prefixed variants, `GITLAB_TOKEN`, `CIRCLE_TOKEN`, and `BITBUCKET_TOKEN`. The function `discover_provider_token_with_consent` in `crates/minici/src/permissions.rs` returns those directly. An explicit empty value opts out.

Ambient credentials are different. The tool looks for a GitHub CLI login through `gh auth token`, a GitLab CLI config, a CircleCI CLI config, and `~/.minici/test-secrets.env`. Using any of them requires consent, granted by a flag (`--consent` or `--yes`), the `MINICI_CONSENT` variable, a stored consent file, or an interactive prompt. Without a terminal, the tool skips the credential and prints a notice. Setting `MINICI_CONSENT` to `all`, `1`, `true`, `yes`, or `always` grants every provider at once (`crates/minici/src/permissions.rs`, line 134), so treat it as a policy decision.

The `test-secrets.env` file deserves a line in your review. It sits in the home directory, and its name suggests tests. MiniCI reads `test-secrets.env` whether or not consent is granted, and uses the token only with consent. Slack webhooks follow the same rule for an ambient `SLACK_WEBHOOK_URL`, and MiniCI also reads `~/.minici/slack.env`.

## Writes: what can change your files

Locally, `shrink` and `migrate` write only with `--apply` or `--write`. Without them, the output is a dry run. The comment verbs write to a provider only with `--post`.

The MCP server has one more path. `minici_shrink` and `minici_migrate` write only when the request asks for `apply` and also includes `confirm_write`. The server checks for those as text in the raw request (`crates/minici/src/main.rs`, the `minici_shrink` and `minici_migrate` handlers). It does not parse the JSON and read the field. The environment variable `MINICI_MCP_ALLOW_APPLY=1` skips only the `confirm_write` check. The request still needs `"apply": true` (`crates/minici/src/main.rs`, lines 417-421).

That guard protects against accidents, not against an agent with request access. Keep the variable unset, and keep a human in the loop for any write.

## Binaries and plugins

The composite Action downloads a prebuilt binary only for a semantic version tag, such as `v1.2.3`, and checks its SHA-256. On a mismatch it does not stop. It falls through to `cargo build` from the action's own source, and a branch ref always builds from source (`action.yml`).

The install script is stricter. It exits on a checksum mismatch or a missing entry. If it cannot download the asset or the checksum file, it builds from source instead of stopping: at a fixed commit for `latest`, or at the version tag for a pinned version (`scripts/install.sh`).

Plugins have no integrity check. `minici plugin install` downloads nothing. It looks for a binary with the plugin's name on your `PATH`, in `~/.local/bin`, in `~/.minici/plugins/bin`, and in a sibling checkout's build output. If it finds one, it reports the plugin as installed. The version shown is whatever the binary prints for `--version`, and when that fails, `plugin list` and `doctor` show `0.3.0` (`crates/minici/src/plugins.rs`). Treat a plugin as code you installed yourself.

## Supply chain for MiniCI itself

`crates/minici/Cargo.toml` declares no dependencies, which you can check in one file. The `supply-chain.yml` workflow runs `cargo audit`, generates a CycloneDX SBOM, and pins checkout and upload-artifact to commit SHAs. Whether `main` requires that job to pass is a branch protection setting I did not check.

## Enforced, partly enforced, or policy

| Claim | Status | Where to look |
| :--- | :--- | :--- |
| No external crates | Enforced by the manifest | `crates/minici/Cargo.toml` |
| Ambient credentials need consent | Partly: the `gh auth token` read (lines 492-507) and the secrets and config reads (lines 461-489) run before the consent check (line 518). Consent decides only whether a token is used | `crates/minici/src/permissions.rs` |
| MCP writes need `confirm_write` | Enforced, with a bypass variable | `crates/minici/src/main.rs` |
| Fail-closed checksums | Partly: install script stops, Action builds from source | `scripts/install.sh`, `action.yml` |
| No application source access | Partly: manifests and Terraform are read to classify the stack | `crates/minici/src/engine.rs` |
| No write permissions requested | Analysis only. The GitHub App manifest requests write on checks, issues, and pull requests | `integrations/github-app-manifest.json` |
| Local breakdown makes no network calls | Holds for the local path in the code reviewed | `crates/minici/src/engine.rs`, `main.rs` |
| Slack webhook signature check | Partly: inbound Slack interaction signatures are tested; outbound webhooks are not signed | `tests/test_worker_omnichannel.mjs`, lines 162-179 |
| Verified plugin binaries | Not implemented | `crates/minici/src/plugins.rs` |

## Checklist: questions to ask a CI cost vendor before you grant a token

1. Which exact permissions does the token need, and which of them does the free analysis use?
2. Which write permissions do you request, and which code path uses each one?
3. Does the tool read anything beyond CI definitions and manifests? Which files, and are any of them sent off the runner?
4. What leaves the runner, command by command? Ask for the endpoints, the payload fields, and the retention period for each.
5. Does a local run need network access? Ask for the command that does and the flag that turns it on.
6. How are binaries delivered, and what happens on a checksum mismatch? Does the tool stop, or does it fall back to a build?
7. Can the tool write to my repository? Which flag or environment variable allows it, and can I disable the bypass?
8. Does the tool read ambient credentials, such as keyring entries, CLI config files, or secrets files? Which ones?
9. Do you pin dependencies, publish an SBOM, and run a vulnerability audit on every change?
10. How do I revoke the token, and does the tool keep working after I do?

## What to do this week

1. On each runner, remove `~/.minici/test-secrets.env` and any CLI config files for providers you do not use.
2. Keep `MINICI_CONSENT` and `MINICI_MCP_ALLOW_APPLY` unset on shared runners and agent machines.
3. Pin the Action to a full release tag, not a branch, so the prebuilt binary and its checksum are used.
4. Run `minici permissions check --enforce` in one workflow to see whether your token has write scopes.

## Questions people ask

### Does MiniCI need write access to my repository?

The analysis commands I reviewed issue read requests. Posting a note needs permission to write comments. The GitHub App manifest asks for more, including write on checks, issues, and pull requests, so review what the App can do before you install it.

### Does MiniCI send my source code anywhere?

Not in a local run. In the code paths I reviewed, a local breakdown reads workflow files and manifests and makes no network calls. Remote targets, live sync, posting, paid sharing, and the optional `ask` endpoint do make network calls. Review the shared report before you share it, because it lists workflow files and job names.

### How do I stop MiniCI reading a token from my machine?

Remove the `gh` login, the CLI configs, and the `~/.minici` secrets files. Explicit environment tokens are still used as given, so unset any `GITHUB_TOKEN` or `GITLAB_TOKEN` the tool should not see.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Zero-egress CI log triage with a local model](/blog/zero-egress-ci-log-triage-local-ollama/)
- [MiniCI for AI agents: JSON output, the MCP server, and ask](/blog/minici-agent-sdk-seo-and-aeo-guide/)