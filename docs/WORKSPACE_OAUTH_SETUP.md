# Workspace OAuth Setup

This Worker implements OAuth/install callbacks for Slack, Linear, and GitHub. It exchanges provider authorization on the server, then sends credentials to MiniCI Edge over HTTPS using the signed provisioning contract. The browser never receives provider tokens. Edge stores provisioned credentials encrypted; its encryption key must be configured before provisioning is enabled.

## Readiness snapshot

Checked on 2026-12-08 after the Tunnel was configured:

- The local MiniCI Edge health check succeeds at `http://127.0.0.1:8788/health`.
- Port `8787` is a different local listener. The Tunnel must route to Edge on `127.0.0.1:8788`, never `8787`.
- `cloudflared` is running and `https://edge.minici.dev/health` returns `200` with `ready: true`. `X25519MLKEM768` negotiated successfully with TLS 1.3 on both `edge.minici.dev` and `minici.dev`.
- Both hosts still accept TLS 1.2, so the zone's minimum TLS version is not yet 1.3.
- The live Worker returns `404` for all three `/oauth/<provider>/start` paths, so the OAuth implementation in this repository is not deployed to the live Worker yet.
- At the last authenticated Wrangler check, the configured Worker's secret inventory was empty. Wrangler is not installed in the checkout or on `PATH`; an authenticated temporary Wrangler CLI was used for that inventory check.
- No Tunnel token/config was found in the locations or environment available to this session. The Tunnel is running, but its persistent configuration still needs documenting/confirming.

Consequently, the code and mocked tests are ready, but Phase 4 is **not live or complete**. The steps below require the Cloudflare account owner and provider-app credentials.

## Required endpoints

| Purpose | URL |
|---|---|
| MiniCI Worker origin | `https://minici.dev` |
| Slack callback | `https://minici.dev/oauth/slack/callback` |
| Linear callback | `https://minici.dev/oauth/linear/callback` |
| GitHub App setup callback | `https://minici.dev/oauth/github/callback` |
| MiniCI Edge | `https://edge.minici.dev` |

The Edge hostname must resolve through Cloudflare Tunnel to the Edge service before OAuth can complete. Edge must have `EDGE_ENCRYPTION_KEY` and the same `PROVISION_SECRET` as the Worker; Slack also requires the app's `SLACK_SIGNING_SECRET`. Do not expose Edge's internal provisioning endpoint except through the intended HTTPS tunnel.

## Configure Worker bindings

Set these in the `minici-cost-action` Worker environment without committing values. Use Worker Variables for the public URLs and identifiers; use encrypted Worker Secrets for credentials.

| Binding | Use |
|---|---|
| `MINICI_PUBLIC_URL` | Public Worker origin; defaults to `https://minici.dev` |
| `EDGE_PROVISION_URL` | Public Edge origin; defaults to `https://edge.minici.dev` |
| `PROVISION_SECRET` | Shared HMAC secret, at least 32 bytes, identical to Edge's provisioning secret |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` | Slack OAuth app credentials |
| `LINEAR_CLIENT_ID`, `LINEAR_CLIENT_SECRET` | Linear OAuth app credentials |
| `GITHUB_APP_SLUG`, `GITHUB_APP_ID`, `GITHUB_APP_PRIVATE_KEY` | GitHub App installation credentials |

Store secret values as Worker secrets (for example, `npx wrangler secret put PROVISION_SECRET`). Configure the two URL bindings as Worker variables if overriding their defaults. Use separate credentials and secrets for development and production.

## Bring the integration online

### 1. Configure Edge's public Tunnel

1. Confirm Edge is healthy locally: `curl -fsS http://127.0.0.1:8788/health`. Keep it bound to loopback.
2. Install Cloudflare's `cloudflared` CLI if needed, authenticate with `cloudflared tunnel login`, then create a named tunnel and DNS route for `edge.minici.dev`.
3. Configure ingress with the tunnel's UUID and credentials file. The only service route should be `edge.minici.dev` to `http://127.0.0.1:8788`; end the ingress list with `service: http_status:404`. Set `protocol: quic`. Do not route Switch, Ollaya, or Ollama ports.
4. Run the tunnel in the foreground first and verify `curl -fsS https://edge.minici.dev/health`. Only after that succeeds should you install the tunnel as a persistent macOS service.

The current machine has no tunnel login certificate/config and `edge.minici.dev` has no DNS answer, so these steps require Cloudflare account access. Do not expose port `8788` directly to the network.

### 2. Configure and deploy the Worker

1. Install/use Wrangler from Cloudflare's official instructions and authenticate the correct account (`wrangler login`).
2. Set `MINICI_PUBLIC_URL=https://minici.dev` and `EDGE_PROVISION_URL=https://edge.minici.dev` as Worker Variables.
3. Set the required provider IDs/slugs as Worker Variables. Set `PROVISION_SECRET`, `SLACK_CLIENT_SECRET`, `LINEAR_CLIENT_SECRET`, and `GITHUB_APP_PRIVATE_KEY` as encrypted Worker Secrets. Set the identical `PROVISION_SECRET` in Edge's environment. Never pass secret values as command-line arguments or commit them.
4. Configure Edge's `EDGE_ENCRYPTION_KEY` and Slack's `SLACK_SIGNING_SECRET` through the Edge service's protected environment. Use the existing runbook for a safe Edge service restart if these values need to be added; do not restart Switch, Ollaya, or Ollama.
5. From this repository root, run `npx wrangler deploy`. Confirm the deployment targets the `minici-cost-action` Worker and the `minici.dev` custom domain.

### 3. Finish provider setup and smoke test

Complete the provider steps below. Then check each start route returns `302` (not `404` or `503`):

```sh
for provider in slack linear github; do
  printf '%s: ' "$provider"
  curl -sS -o /dev/null -w '%{http_code}\n' \
    "https://minici.dev/oauth/$provider/start"
done
curl -fsS https://edge.minici.dev/health
```

Authorize one test workspace at a time. Verify the confirmation page, the matching tenant's encrypted credentials in Edge, and an actual provider event/reply. For Linear, verify webhook delivery; for Slack, verify event delivery and a sanitized reply; for GitHub, verify the installation is available to Edge. Do not log callback query strings, tokens, private keys, or signed provisioning bodies.

For the PQC gate, set the Cloudflare zone's minimum TLS version to 1.3 and enable the zone's post-quantum key agreement setting. A successful `curl --tlsv1.3` proves TLS 1.3 only; it does **not** prove that `X25519MLKEM768` was negotiated. Record that key-share verification separately before claiming the spec's PQC requirement is met.

## Provider setup

### Slack

1. Add `https://minici.dev/oauth/slack/callback` to the Slack app's OAuth redirect URLs.
2. Apply [`integrations/slack-app-manifest.json`](../integrations/slack-app-manifest.json), substituting `{{MINICI_API_URL}}` with `https://minici.dev` and `{{MINICI_EDGE_URL}}` with `https://edge.minici.dev`.
3. Confirm the manifest's event request URL is reachable and configure `SLACK_SIGNING_SECRET` on Edge.
4. Visit `https://minici.dev/oauth/slack/start`, authorize the workspace, then invite MiniCI into the channel where it should answer.

The requested bot scopes support mentions, channel lookup, replies, slash commands, and the existing incoming-webhook feature. The app subscribes to `app_mention` and `member_joined_channel`.

### Linear

1. Register `https://minici.dev/oauth/linear/callback` as the Linear OAuth redirect URI.
2. Visit `https://minici.dev/oauth/linear/start` and authorize the workspace.
3. The callback creates an Issue webhook at `https://edge.minici.dev/webhooks/linear`, provisions the workspace token and a unique webhook signing secret, and removes the newly-created webhook if Edge provisioning fails.

Keep the Edge hostname and TLS route available before connecting. The Edge webhook validates each event with the per-workspace signing secret.

### GitHub

1. Configure the GitHub App ID, slug, private key, and installation permissions.
2. Set the GitHub App's Setup URL to `https://minici.dev/oauth/github/callback`.
3. Visit `https://minici.dev/oauth/github/start` and install the app on the intended account or repositories.

The callback provisions the installation ID and App credentials to Edge; the private key is not returned to the browser. Confirm that GitHub preserves the `state` query parameter through installation and setup.

## Verify before production

From the repository root, run:

```sh
node tests/test_worker_oauth.mjs
node tests/test_worker_omnichannel.mjs
git diff --check
```

These local tests mock provider exchanges and Edge provisioning. They do not prove that provider applications, production secrets, DNS, Cloudflare Tunnel, or the live Edge service are configured. Complete a real install and verify the corresponding provider webhook reaches Edge before announcing production readiness.
