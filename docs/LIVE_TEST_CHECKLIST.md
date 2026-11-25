# Live test checklist: Slack app and GitHub App

Run these by hand after deploying the Worker. Local checks are in `tests/test_worker_live_readiness.mjs` and `tests/test_worker_omnichannel.mjs`.

**Rules for this checklist**

- Slack: use a private test channel only (`#minici-test`). Do not run these in a channel with real stakeholders.
- Never paste secret values into chat, tickets, or shell history. Use the env var names below. Export them from your password manager into the current shell only.
- Every `curl` below sends a request to the production Worker (`https://minici.dev`). Nothing is posted to Slack or GitHub unless you run the step that says so.
- Placeholders: `<TEST_CHANNEL_ID>`, `<TEST_OWNER>/<TEST_REPO>` (a repo you own and can install the app on).

## 0. Preconditions

| Env var (names only) | Where it lives | Required for |
|---|---|---|
| `SLACK_SIGNING_SECRET` | Slack app → Basic Information → App Credentials → Signing Secret | Steps 1–3 |
| `SLACK_CLIENT_ID` | Slack app → Basic Information → App Credentials → Client ID | "Add to Slack" (`/slack/install`) |
| `SLACK_CLIENT_SECRET` | Slack app → Basic Information → App Credentials → Client Secret | "Add to Slack" code exchange |
| `SLACK_WEBHOOK_URL` | Slack app → Incoming Webhooks → Webhook URL for `#minici-test` (optional) | Step 7 threshold alerts |
| `GITHUB_WEBHOOK_SECRET` | GitHub App settings → Webhook → Secret | Steps 5–9 |
| `GITHUB_APP_ID` | GitHub App settings → About → App ID | Installation tokens (JWT `iss`) |
| `GITHUB_APP_PRIVATE_KEY` | GitHub App settings → Private keys → Generate (the `.pem` contents) | Installation tokens (RS256 JWT) |
| `GITHUB_TOKEN` | Optional fallback PAT; used only for report reads, and as a comment token only for deliveries with no `installation.id` | Fallback only |
| `GITHUB_APP_TOKEN` | Legacy static token. Used only for webhook deliveries that carry no `installation.id`. Not needed once `GITHUB_APP_ID` and `GITHUB_APP_PRIVATE_KEY` are set | Legacy fallback only |
| `SLACK_BOT_TOKEN` | Not read by the Worker any more. Each workspace's bot token is stored in D1 by "Add to Slack" | Not needed |
| `LINEAR_WEBHOOK_SECRET` | Linear → Settings → API → Webhooks → signing secret (not on the Slack or GitHub pages) | `/webhooks/linear` |
| `LINEAR_API_KEY` | Linear → Settings → API (personal or OAuth token) | Linear comment replies |
| `POLAR_WEBHOOK_SECRET` | Polar dashboard → Webhooks (not on the Slack or GitHub pages) | `/v1/webhook/polar` |
| `MINICI_DEV_TEST_KEY` | Chosen by you; any random string; test-only | Local API tests |
| `TYPESAFE_API_KEY` | Upstream JEV/Typesafe service (only if `JEV_UPSTREAM_URL` is bound) | `/v1/systemone` upstream |
| `JEV_UPSTREAM_URL` | Your upstream server URL (not a credential; set with `wrangler secret put` only if you want it hidden) | `/v1/systemone` upstream |

Set a secret (run from the repo root; `wrangler` prompts for the value, so it stays out of shell history):

```sh
npx wrangler secret put SLACK_SIGNING_SECRET
npx wrangler secret put SLACK_CLIENT_ID
npx wrangler secret put SLACK_CLIENT_SECRET
npx wrangler secret put SLACK_WEBHOOK_URL
npx wrangler secret put GITHUB_WEBHOOK_SECRET
npx wrangler secret put GITHUB_APP_ID
npx wrangler secret put GITHUB_APP_PRIVATE_KEY
npx wrangler secret put LINEAR_WEBHOOK_SECRET
npx wrangler secret put LINEAR_API_KEY
npx wrangler secret put POLAR_WEBHOOK_SECRET
```

Only set the optional ones (`GITHUB_TOKEN`, `MINICI_DEV_TEST_KEY`, `TYPESAFE_API_KEY`, `JEV_UPSTREAM_URL`) if you use the feature they belong to. Dev bypass flags (`ALLOW_UNSIGNED_*_DEV`) must stay unset in production.

Check the Worker has the secrets set. This prints names only:

```sh
npx wrangler secret list
```

Expected: a JSON array that contains `SLACK_SIGNING_SECRET`, `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET`, `GITHUB_WEBHOOK_SECRET`, `GITHUB_APP_ID`, and `GITHUB_APP_PRIVATE_KEY`. Missing `GITHUB_WEBHOOK_SECRET` returns HTTP 401 for every GitHub delivery (fail-closed), so set it before step 5.

## 0a. App settings the owner enters

Enter these exactly. Every URL is on `https://minici.dev`. Replace nothing else.

**GitHub App:** `github.com/organizations/<org>/settings/apps` → New GitHub App (or Edit an existing one)

| Field | Value |
|---|---|
| GitHub App name | `MiniCI Cost Bot`. GitHub derives the slug `minici-cost-bot`. If GitHub gives a different slug, change the "Install GitHub App" href in `web/setup-github-app.html` to match. |
| Homepage URL | `https://minici.dev` |
| Callback URL | leave empty (no user-to-server OAuth) |
| Setup URL | leave empty |
| Webhook → Active | on |
| Webhook URL | `https://minici.dev/webhooks/github` |
| Webhook secret | the value you set as `GITHUB_WEBHOOK_SECRET` |
| Repository permissions | **Actions: Read-only**, **Metadata: Read-only** (GitHub sets this), **Pull requests: Read and write**. Everything else: No access. |
| Account / organization permissions | none |
| Subscribe to events | **Installation**, **Installation repositories**, **Issue comment**, **Pull request** |
| Where can this GitHub App be installed? | **Any account** (choose "Only on this account" to keep it private to your org) |

Then generate a private key (`.pem`). Put the App ID in `GITHUB_APP_ID` and the full PEM text in `GITHUB_APP_PRIVATE_KEY`. Both PKCS#1 (`BEGIN RSA PRIVATE KEY`, which GitHub downloads) and PKCS#8 are accepted.

**Slack app:** `api.slack.com/apps` → your MiniCI app

| Page / field | Value |
|---|---|
| Basic Information → App Credentials | Signing Secret → `SLACK_SIGNING_SECRET`; Client ID → `SLACK_CLIENT_ID`; Client Secret → `SLACK_CLIENT_SECRET` |
| OAuth & Permissions → Redirect URLs | `https://minici.dev/slack/oauth/callback` |
| OAuth & Permissions → Bot Token Scopes | `chat:write`, `commands`. Add `incoming-webhook` only if you use `SLACK_WEBHOOK_URL`. The "Add to Slack" flow requests `chat:write,commands`. |
| Slash Commands → `/minici` | Request URL `https://minici.dev/slack/command` |
| Event Subscriptions | on. Request URL `https://minici.dev/slack/events`. Bot events: `app_mention`, `app_uninstalled`, `tokens_revoked` |
| Interactivity & Shortcuts | on. Request URL `https://minici.dev/slack/interactions` |
| Manage Distribution | Public distribution, so workspaces other than yours can use "Add to Slack". Slack requires its checklist before activation. |
| Token rotation | off |

The `integrations/slack-app-manifest.json` and `integrations/github-app-manifest.json` files hold the same values for "create from manifest" flows.

Confirm the Worker is up and the apex is canonical:

```sh
curl -s https://minici.dev/health
curl -sI https://www.minici.dev/ | grep -i '^location'
```

Expected:
- Health: HTTP 200, body contains `"status":"ok"` and `"service":"minici-cost-action"`.
- Redirect: `location: https://minici.dev/`

## 1. Slack: request signature, valid and invalid

Save this as a local file outside the repo, e.g. `~/minici-slack-check.sh`. It signs a request with `SLACK_SIGNING_SECRET` and sends it to `/slack/command`. The signing secret is read from the env and never printed.

```sh
#!/bin/sh
# usage: minici-slack-check.sh <ts-offset-seconds> <secret-env-var-name>
OFFSET="${1:-0}"
SECRET_VAR="${2:-SLACK_SIGNING_SECRET}"
eval "SECRET=\${$SECRET_VAR}"
TS=$(( $(date +%s) + OFFSET ))
BODY='command=/minici&text=breakdown+owner%2Frepo&channel_id=<TEST_CHANNEL_ID>'
SIG="v0=$(printf 'v0:%s:%s' "$TS" "$BODY" | openssl dgst -sha256 -hmac "$SECRET" | sed 's/^.* //')"
curl -s -o /tmp/minici-slack-body.json -w 'HTTP %{http_code}\n' -X POST https://minici.dev/slack/command \
  -H 'content-type: application/x-www-form-urlencoded' \
  -H "x-slack-request-timestamp: $TS" \
  -H "x-slack-signature: $SIG" \
  --data "$BODY"
head -c 300 /tmp/minici-slack-body.json; echo
```

Run the four cases:

```sh
sh ~/minici-slack-check.sh 0 SLACK_SIGNING_SECRET        # valid
WRONG_SLACK_SECRET=not-the-secret sh ~/minici-slack-check.sh 0 WRONG_SLACK_SECRET   # wrong secret
sh ~/minici-slack-check.sh -400 SLACK_SIGNING_SECRET     # replayed: 400 s old
sh ~/minici-slack-check.sh 400 SLACK_SIGNING_SECRET      # 400 s in the future
```

Expected:

| Case | Output |
|---|---|
| valid | `HTTP 200`, body starts with `{"response_type":"in_channel","text":"MiniCI Breakdown for owner/repo` or `MiniCI FinOps Receipt for owner/repo` |
| wrong secret | `HTTP 401`, body `{"error":"invalid_slack_signature"}` |
| replayed (-400 s) | `HTTP 401`, body `{"error":"invalid_slack_signature"}` |
| future (+400 s) | `HTTP 401`, body `{"error":"invalid_slack_signature"}` |

## 2. Slack: slash command in the test channel

Invite the app to `#minici-test`, then run each command in the channel:

1. `/minici breakdown <TEST_OWNER>/<TEST_REPO>`
   Expected: a public (`in_channel`) message with a header `MiniCI — Live FinOps Receipt (<TEST_OWNER>/<TEST_REPO>)` or `MiniCI — CI/CD FinOps (breakdown)`, followed by three buttons: `✂️ Surgical Shrink Plan`, `⚡ Rust-Everywhere Accelerate`, `🚀 ARM64 Right-Size`.
2. `/minici permissions`
   Expected: header `MiniCI — Least-Privilege Token & Coverage Receipt` with four fields. No buttons.
3. `/minici` (no arguments)
   Expected: same as step 1 with the repo `owner/repo`. This confirms the default.

The slash command URL in the Slack app must be `https://minici.dev/slack/command`, not `/slack/interactions`. The manifest in `integrations/slack-app-manifest.json` was corrected in this change; if the app was created from an older copy, edit the command URL in Slack to match.

## 3. Slack: Event Subscriptions URL verification

In Slack → Event Subscriptions → Request URL, enter `https://minici.dev/slack/events`.

Expected: Slack shows **Verified**. To reproduce by hand, sign a `url_verification` body with the same pattern as the step 1 helper (replace `BODY` with the JSON below and the path with `/slack/events`):

```sh
BODY='{"type":"url_verification","challenge":"live-check-123"}'
```

Expected body: `{"challenge":"live-check-123"}`.

## 4. Slack: `@MiniCI` mention (threaded reply)

Requires the test workspace to have completed step 7a (Add to Slack), so D1 holds its bot token. In `#minici-test`, post:

```
@MiniCI shrink <TEST_OWNER>/<TEST_REPO>
```

Expected: a threaded reply from MiniCI on your message with a `MiniCI — SHRINK (<TEST_OWNER>/<TEST_REPO>)` header. If no reply appears, check the Worker logs for `chat.postMessage` errors.

## 5. GitHub App: webhook delivery and signature

Install the MiniCI GitHub App on `<TEST_OWNER>/<TEST_REPO>`. Then:

1. GitHub → App settings → Advanced → Recent deliveries → pick the **ping** delivery → Redeliver.
   Expected: response status `200`, body `{"ok":true,...}`.
2. Send a deliberately bad signature from your shell. The GitHub secret is read from the env and not printed:

```sh
BODY='{"action":"created"}'
curl -s -o /dev/null -w 'HTTP %{http_code}\n' -X POST https://minici.dev/webhooks/github \
  -H 'content-type: application/json' -H 'x-github-event: issue_comment' \
  -H 'x-hub-signature-256: sha256=0000' --data "$BODY"
```

Expected: `HTTP 401`.

3. Send a correctly signed delivery:

```sh
BODY='{"action":"created","repository":{"full_name":"<TEST_OWNER>/<TEST_REPO>"},"sender":{"login":"<your-login>","type":"User"},"issue":{"number":1},"comment":{"body":"@minici breakdown"}}'
SIG="sha256=$(printf '%s' "$BODY" | openssl dgst -sha256 -hmac "$GITHUB_WEBHOOK_SECRET" | sed 's/^.* //')"
curl -s -X POST https://minici.dev/webhooks/github \
  -H 'content-type: application/json' -H 'x-github-event: issue_comment' \
  -H "x-hub-signature-256: $SIG" --data "$BODY"
```

Expected: `HTTP 200`, JSON with `"ok":true,"channel":"github","handled":"issue_comment"`, and `"posted_comment_id"` (a number). The comment uses a per-installation token minted from `GITHUB_APP_ID` and `GITHUB_APP_PRIVATE_KEY`, because the delivery carries `installation.id`. This step posts a comment on issue `#1` of the test repo.

## 6. GitHub App: `@minici` comment on a real issue

On an issue in `<TEST_OWNER>/<TEST_REPO>`, comment:

```
@minici shrink
```

Expected: the MiniCI bot posts a markdown reply on the issue within a few seconds. Its author login ends in `[bot]`. The delivery shows `handled: issue_comment` and a non-null `posted_comment_id`.

Also comment `` `@minici shrink` `` (inside backticks). Expected: no reply, and the delivery shows `"reason":"no_direct_at_minici_mention"`.

## 7. GitHub App: installation events

1. Uninstall the app from `<TEST_OWNER>/<TEST_REPO>`, then reinstall it.
2. Recent deliveries → `installation` (created) → Redeliver. Expected: `HTTP 200`, body `{"ok":true,"handled":"installation","action":"created","installation_id":<id>,"repos":<n>}`.
3. Check the install row. This prints account and repo names only, never a token:

```sh
npx wrangler d1 execute minici-telemetry --remote --command "SELECT installation_id, account_login, account_type FROM github_installations"
npx wrangler d1 execute minici-telemetry --remote --command "SELECT repo_full_name FROM github_installation_repos"
```

4. Uninstall the app. Recent deliveries → `installation` (deleted) → Redeliver. Expected: `HTTP 200`, `"removed":true`, and the two queries above return no rows for that installation.

If `GITHUB_APP_ID` or `GITHUB_APP_PRIVATE_KEY` is missing, the step 5 comment is not posted (the Worker has no installation token to mint). Set both before retesting.

## 7a. Add to Slack

1. Open `https://minici.dev/slack/install` in a browser, and approve the test workspace on Slack's consent page.
   Expected: redirect to `https://minici.dev/?slack=installed`.
2. Check the team row. The query selects team id and name only, never the bot token:

```sh
npx wrangler d1 execute minici-telemetry --remote --command "SELECT team_id, team_name, installed_at FROM slack_installations"
```

3. Replay the same callback URL (or send a made-up `state`): `https://minici.dev/slack/oauth/callback?code=x&state=<made-up-64-hex>`.
   Expected: `HTTP 400`, `{"error":"invalid_oauth_state"}`. Nothing is exchanged with Slack.
4. In Slack, remove the app from the workspace (Settings → Manage apps → Remove App). Expected: the `app_uninstalled` event returns `{"ok":true,"handled":"app_uninstalled",...,"removed":true}`, and the query in step 2 returns no rows.

## 8. GitHub App: pull request payloads

1. Open a pull request in `<TEST_OWNER>/<TEST_REPO>` (any small change).
   Expected in the `pull_request` delivery: `HTTP 200`, `"handled":"pull_request"`, `"refreshed_repo":"<TEST_OWNER>/<TEST_REPO>"`, `"slack_threshold_alert_sent":false` unless `SLACK_WEBHOOK_URL` is set and the repo's gross monthly cost is at least $50.

## 9. URL check

Every URL the app uses should be `https://minici.dev`:

```sh
grep -RhoE 'https?://[^" ]+' integrations/ web/setup-github-app.html | sort -u
```

Expected: only `https://minici.dev...` lines, plus unrelated documentation links. Any `http://` or `www.minici.dev` hit in `integrations/` is a failure.

## 10. Clean up

- Remove any test secret you added for this run. Keep `GITHUB_WEBHOOK_SECRET`, `GITHUB_APP_ID`, and `GITHUB_APP_PRIVATE_KEY` in place.
- Delete the test comments and the `#minici-test` messages.
- Leave `GITHUB_WEBHOOK_SECRET` in place. Removing it means every webhook delivery is rejected with HTTP 401.

## Open questions

- Existing GitHub Apps still hold the old grants (`checks`, `contents`, `issues` write). Lower them in the App settings, and accept the new permission request on each installation. Manifest changes do not apply to apps already registered.
- Permission scope vs. plain issues: the ticket limits the App to `Pull requests: write`. A `@minici` comment on a plain issue (not a PR) needs `Issues: write` to post, so that reply will get HTTP 403. Confirm whether plain-issue replies should be supported.
- The `check_run` event is no longer subscribed in the manifest (the Worker does not use it).
- The GitHub App slug is assumed to be `minici-cost-bot`. Confirm it before going live.
- Slack interactive buttons (`/slack/interactions`) have local signature and response tests. Clicking a real button in Slack is still a manual check.
- The Linear webhook handler (`/webhooks/linear`) now fails closed like GitHub: set `LINEAR_WEBHOOK_SECRET` before enabling the Linear webhook, or every delivery returns HTTP 401.
