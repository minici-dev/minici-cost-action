# minici permissions: What the Token Audit Proves and What It Doesn't

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-permissions-token-audit-and-consent/`
> - **Meta Title:** `minici permissions: Token Audit and Consent`
> - **Meta Description:** `What minici permissions checks on a CI token, what it cannot prove, and how consent controls ambient credentials. Based on the source and help text.`
> - **Target Keywords:** `CI token least privilege`, `GitHub token read-only audit`, `minici permissions`, `CI credential consent`

---

**Quick answer:** `minici permissions check` (also `audit`) reads the scopes GitHub reports for a token and flags write-capable ones. It sends only GET requests, and the audit itself writes no files. It cannot prove read-only by itself, so issue the token with read permissions and let the audit confirm it. Local credentials, such as a `gh` login, are used only after you grant consent.

## Before you trust a tool with a token, read what it does with the token

Picture a security review asking one question about a new CI tool: what can it do with our GitHub token? A cost tool needs a token that reads workflow runs and billing data. It should not push code, and it should not use a credential you did not hand it.

## What `permissions` does

The help text says the verb checks "Check tokens least-privilege and read-only, report telemetry field coverage, and manage explicit user consent." Its subcommands are `check`, `audit`, `consent list`, `consent grant <PROVIDER|all>`, and `consent revoke <PROVIDER|all>`.

`check` and `audit` run the same audit. In live mode it sends GET requests to a fixed list of endpoints, such as the repository, its workflows, Actions runs and runners, and organization billing usage. It reads the response headers and the repository's `permissions` object (the GitHub probes are around lines 957 to 1066 of `crates/minici/src/permissions.rs`).

I checked the request side in the source. Every HTTP call in that file goes through two `curl` helpers, `probe_github_status` and `probe_http_status_with_header`. Neither sets a method or a body, so all of them are GETs. The hosts are `api.github.com`, `gitlab.com`, `circleci.com`, and `api.bitbucket.org`. The audit writes no files.

## Run it

I did not run `check`, `audit`, or any `consent` subcommand, because they reach the network or write a consent file. The only output below is trimmed from `minici permissions --help`:

```
SUBCOMMANDS:
check, audit                   Run least-privilege read-only token & coverage audit
consent grant <PROVIDER|all>   Authorize github, gitlab, circleci, bitbucket, slack, or cloud-iac
--enforce                      Exit 1 if token has any write scopes (CI least-privilege status check)
--offline                      Audit local static posture without live API probes
```

A reader with a token in the environment would run:

```
minici permissions check --repo owner/repo --format markdown
minici permissions check --repo owner/repo --enforce
minici permissions check --repo owner/repo --offline
```

The first call makes live requests. The second fails the step if a write-capable scope is detected. The third makes no HTTP probes.

## How to read the output

- **Detected scopes** come from the `X-OAuth-Scopes` and `X-Accepted-GitHub-Permissions` response headers, plus an `admin` or `push` flag in the repository's `permissions` object. These are the facts the tool can see.
- **Over-privileged write scopes** lists what `classify_scopes_for_write_risk` flags: `repo`, `workflow`, `admin:org`, any scope containing `write`, `delete`, or `admin`, and a few named scopes such as `public_repo` and `api`. A read-only token shows none.
- **Endpoint probes** show a status per endpoint. They are reads, so they say what the token can read, not what it can write. The scope lines answer the write question.
- **Coverage** lists the telemetry attributes the token makes available, and the next tier up.

## When not to use it

- **It reports the token as issued.** A forgotten write scope shows as a flag, and fixing it means revoking the token.
- **`--offline --enforce` does not check the token.** Offline mode skips the probes, so the only scope source left is the `MINICI_ASSUMED_TOKEN_SCOPES` environment variable. Without it, the write-scope list is empty and `--enforce` exits 0. Use live mode in any gate you rely on.
- **The `permissions` object is a hint.** The code cannot separate the token's rights from the user's role on the repository. I did not verify how GitHub fills that object, so treat `push: true` as a prompt to check the token, not as proof.
- **Comment posting needs write access.** `minici comment --post` sends `PATCH` and `POST` to the GitHub comments API (`upsert_github_pr_comment` in `crates/minici/src/main.rs`, around line 1868). A read-only token cannot post the sticky comment, so that team needs a second, narrowly scoped token.
- **Keep tokens off the command line.** `--token` puts the value in shell history and process listings. Prefer `GITHUB_TOKEN`, `GH_TOKEN`, or `MINICI_GITHUB_TOKEN`, which the code also reads.

## Consent for ambient credentials

Without an explicit token, the audit looks for one on the machine: `gh auth token`, the `glab` config, the CircleCI CLI config, or `~/.minici/test-secrets.env`. The lookup runs first, and consent only decides whether the result is used. In `discover_provider_token_with_consent` (`crates/minici/src/permissions.rs`), `gh auth token` runs when live probes are on and no environment token is set. Consent is checked in this order:

1. `--consent` or `--yes` on the command. `main()` in `crates/minici/src/main.rs` strips them from any verb and grants session consent.
2. `MINICI_CONSENT`. `all` or a provider name grants it, and `1`, `true`, `yes`, and `always` also grant it. `0`, `false`, `no`, `deny`, or `none` refuses it.
3. `~/.minici/consent.json`, which `consent grant` writes.
4. An interactive prompt, shown only when stdin and stderr are terminals and `MINICI_NON_INTERACTIVE` is not set.

A `--yes` left in a script, or `MINICI_CONSENT=all` in a CI variable, silently authorizes the local credentials. Use `consent list` to see what a machine has granted.

## Questions people ask

### Does this prove my token is read-only?

It proves less than the name suggests. It shows the scopes GitHub reports and flags write-capable ones. Issue the token with read permissions only, then confirm `check --enforce` passes.

### Will the audit ever change anything in my repository?

No. It makes GET requests and writes no files. Only `consent grant`, `consent revoke`, and an `always` answer at the consent prompt write, and only to `~/.minici/consent.json`.

### Why does my `--enforce` gate pass when the token has write access?

Most likely the gate ran with `--offline`. Offline mode does not probe, so it sees no scopes. Run the gate in live mode, and check that `MINICI_ASSUMED_TOKEN_SCOPES` is not set in the job environment.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [minici comment: one sticky cost comment per pull request](/blog/minici-comment-sticky-pr-cost-comment/)
- [minici sync: telemetry and billing CSV imports](/blog/minici-sync-telemetry-and-billing-csv/)
