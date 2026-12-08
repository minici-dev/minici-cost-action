# Workspace OAuth Setup

This Worker implements OAuth/install callbacks for Slack, Linear, and GitHub. It exchanges provider authorization on the server, then sends credentials to MiniCI Edge over HTTPS using the signed provisioning contract. The browser never receives provider tokens.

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

Set these in the Cloudflare Worker environment without committing values:

| Binding | Use |
|---|---|
| `MINICI_PUBLIC_URL` | Public Worker origin; defaults to `https://minici.dev` |
| `EDGE_PROVISION_URL` | Public Edge origin; defaults to `https://edge.minici.dev` |
| `PROVISION_SECRET` | Shared HMAC secret, at least 32 bytes, identical to Edge's provisioning secret |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` | Slack OAuth app credentials |
| `LINEAR_CLIENT_ID`, `LINEAR_CLIENT_SECRET` | Linear OAuth app credentials |
| `GITHUB_APP_SLUG`, `GITHUB_APP_ID`, `GITHUB_APP_PRIVATE_KEY` | GitHub App installation credentials |

Store secret values as Worker secrets (for example, `npx wrangler secret put PROVISION_SECRET`). Configure the two URL bindings as Worker variables if overriding their defaults. Use separate credentials and secrets for development and production.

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
