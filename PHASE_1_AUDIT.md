# Phase 1: Read-only system audit

Audit date: 2026-12-06

## Scope and safeguards

- Read-only inspection only. No service was started or stopped.
- No Switch database rows or credential values were inspected.
- No Cloudflare account settings or secrets were inspected.
- No application code was changed.

## Repository state

- Primary checkout: `/Users/araza/pls/minici-cost-action`
- Branch: `main`, tracking `origin/main`
- HEAD: `3ec863e` (`Prepare MiniCI v0.9.7 release`)
- Pre-existing untracked files: `MINICI_NEXT_ENGINE.MD` and `minici-demo.mp4`; neither is included in this audit commit.
- Switch checkout: `/Users/araza/tt/switch`, branch `main`; existing untracked `console/.minici/` and `examples/agent-templates/minici-finops.template.yaml` are preserved.
- No `~/minici-edge` checkout was found.

## Local services observed

| Service | Observed listener/process | Read-only check |
| --- | --- | --- |
| Switch core | `*:8000` | `GET /openapi.json` returned 401 (`Missing or invalid Authorization header`). |
| Switch console | `[::1]:3000` | Listening on IPv6 loopback. |
| Switch PostgreSQL | Loopback-only app-managed database; previously observed on `127.0.0.1:65229` | No rows or credentials inspected. |
| Ollama | `127.0.0.1:11434` | `GET /api/tags` returned 200; model contents are not recorded here. |
| Ollaya | `127.0.0.1:11435` and `[::1]:11435` | `GET /health` returned 404; prior read-only `GET /v1/systemone` returned 405. |
| `jev-ollaya-bridge.py` | `127.0.0.1:8001` | `GET /health` returned 501. |
| Headroom Proxy | `127.0.0.1:8787` | A 3-second `GET /health` timed out; this is not a MiniCI edge service. |
| OpenCode | Service and stdio server processes present | No application calls made. |
| `cloudflared` | No matching process or LaunchAgent found | No tunnel inspection or changes made. |

The Switch core's wildcard bind is the highest-priority exposure concern. External reachability was not tested, and the listener was not changed during this audit.

## Switch API and integration surface

- Switch's API requires authorization; unauthenticated OpenAPI retrieval returned 401.
- Source inspection found tenant-admin authenticated messaging install routes, including `POST /messaging-apps/{platform}/install`, which starts the platform OAuth flow and returns an authorization URL.
- Room creation and agent attachment are authenticated routes. A direct unauthenticated bot-token registration path or an automatic `approval="auto"` workflow was not established.
- The messaging-install model stores an encrypted bot token. No stored token or database row was read.
- Switch process/configuration code and route behavior were inspected without reading its local `.env` or database contents.

## MiniCI Rust repository and local runtime

- The repository checkout is at the v0.9.7 release-preparation commit; the installed `~/.local/bin/minici` reports `minici 0.9.3`.
- The current shell has `MINICI_JEV_URL`, `MINICI_SYSTEMONE_URL`, `JEV_SYSTEMONE_URL`, and `MINICI_INTERNAL_REASONER` unset.
- Rust SystemOne clients default to `http://127.0.0.1:8000/v1/systemone`. The planned Ollaya endpoint is `:11435`; the existing Python bridge listens on `:8001` and forwards to Ollaya `/v1/decisions`. The bridge returns `confidence`, while the Rust client reads `score` and defaults missing scores to `0.88`. This contract is unresolved.
- MCP advertises eight tools. The inspected schemas do not expose the requested `format`, `live`, or `sync_first` fields, and MCP `serverInfo.version` is hardcoded to `0.9.0`.
- Telemetry snapshots use `.minici/telemetry.lock.json`; the remote-repository analyzer copies an existing local lock file into its resolved snapshot when available. The remote telemetry-pull destination still needs a focused source trace.

## Website and Worker

- The current repository configures `minici.dev` and `www.minici.dev` as Worker custom domains and serves static assets from `./web`; the API is implemented in the root `worker.js`. There is no `functions/` directory in this checkout.
- The homepage contains no customer OAuth start/callback flow or Add-to-Slack/Connect buttons. The Worker has Slack command/event/interaction handlers and GitHub, Linear, Jira, and Google Chat webhook routes; these are not equivalent to customer OAuth provisioning.
- Live `GET https://minici.dev/health` returned HTTP 200 and reported Worker version `0.9.1`, with D1 and KV bound. It does not expose a deployment commit ID. The local Wrangler file leaves D1/KV bindings commented as optional.
- Live homepage HTML was 22,396 bytes (SHA-256 `c24ea7d8a5d464b2aaf921abacecf620efb020d78c99f3a9c626d94ab20bb15d`); local `web/index.html` was 21,660 bytes (SHA-256 `cf5a45309d1d82e2bbfbdf7381de331fe11bfb9f3d666f40e43fc2d6889e4362`). Title and main heading match; the responses are not byte-identical. Exact deployed commit provenance remains unconfirmed.

## Phase 1 verification

- `cargo test --locked --manifest-path crates/minici/Cargo.toml` — passed: 70 unit tests and 20 customer CLI tests; 0 failures. The build emitted one existing dead-code warning for `extract_quoted_literals_after`.
- Local listener and HTTP checks above completed as recorded. The `:8787` health probe timed out and is inconclusive.
- No separate `minici-edge` test suite exists locally because that checkout is absent.

## Phase 1 exit items

- Phase 1 is an inventory, not a remediation: do not expose new webhooks until the Switch wildcard bind and the existing `:8787` service are resolved.
- Before Phase 2, review the unresolved SystemOne endpoint/response contract and decide how to handle the `:8787` Headroom Proxy conflict.
- Before Phase 4, confirm the Cloudflare deployment source/commit and decide whether the existing Worker or a separate Pages project is authoritative.
