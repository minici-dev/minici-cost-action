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
| `SLACK_BOT_TOKEN` | Slack app → OAuth & Permissions → Bot User OAuth Token (`xoxb-…`) | Step 4 (`@minici` threaded reply) |
| `SLACK_WEBHOOK_URL` | Slack app → Incoming Webhooks → Webhook URL for `#minici-test` (optional) | Step 7 threshold alerts |
| `GITHUB_WEBHOOK_SECRET` | GitHub App settings → Webhook → Secret | Steps 5–9 |
| `GITHUB_APP_TOKEN` | Installation access token minted from the App's private key (short-lived, about 1 hour) | Step 7 (PR comments) |
| `GITHUB_TOKEN` | Optional fallback PAT; only used if `GITHUB_APP_TOKEN` is unset | Fallback only |
| `LINEAR_WEBHOOK_SECRET` | Linear → Settings → API → Webhooks → signing secret (not on the Slack or GitHub pages) | `/webhooks/linear` |
| `LINEAR_API_KEY` | Linear → Settings → API (personal or OAuth token) | Linear comment replies |
| `POLAR_WEBHOOK_SECRET` | Polar dashboard → Webhooks (not on the Slack or GitHub pages) | `/v1/webhook/polar` |
| `MINICI_DEV_TEST_KEY` | Chosen by you; any random string; test-only | Local API tests |
| `TYPESAFE_API_KEY` | Upstream JEV/Typesafe service (only if `JEV_UPSTREAM_URL` is bound) | `/v1/systemone` upstream |
| `JEV_UPSTREAM_URL` | Your upstream server URL (not a credential; set with `wrangler secret put` only if you want it hidden) | `/v1/systemone` upstream |

Set a secret (run from the repo root; `wrangler` prompts for the value, so it stays out of shell history):

```sh
npx wrangler secret put SLACK_SIGNING_SECRET
npx wrangler secret put SLACK_BOT_TOKEN
npx wrangler secret put SLACK_WEBHOOK_URL
npx wrangler secret put GITHUB_WEBHOOK_SECRET
npx wrangler secret put GITHUB_APP_TOKEN
npx wrangler secret put LINEAR_WEBHOOK_SECRET
npx wrangler secret put LINEAR_API_KEY
npx wrangler secret put POLAR_WEBHOOK_SECRET
```

Only set the optional ones (`GITHUB_TOKEN`, `MINICI_DEV_TEST_KEY`, `TYPESAFE_API_KEY`, `JEV_UPSTREAM_URL`) if you use the feature they belong to. Dev bypass flags (`ALLOW_UNSIGNED_*_DEV`) must stay unset in production.

Check the Worker has the secrets set. This prints names only:

```sh
npx wrangler secret list
```

Expected: a JSON array that contains `SLACK_SIGNING_SECRET`, `GITHUB_WEBHOOK_SECRET`, and `GITHUB_APP_TOKEN` (and `SLACK_BOT_TOKEN` if you run step 4). Missing `GITHUB_WEBHOOK_SECRET` now returns HTTP 401 for every GitHub delivery (fail-closed), so set it before step 5.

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

Requires `SLACK_BOT_TOKEN` in the Worker. In `#minici-test`, post:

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

Expected: `HTTP 200`, JSON with `"ok":true,"channel":"github","handled":"issue_comment"`, and `"posted_comment_id"` (a number) when `GITHUB_APP_TOKEN` is set. This step posts a comment on issue `#1` of the test repo.

## 6. GitHub App: `@minici` comment on a real issue

On an issue in `<TEST_OWNER>/<TEST_REPO>`, comment:

```
@minici shrink
```

Expected: the MiniCI bot posts a markdown reply on the issue within a few seconds. Its author login ends in `[bot]`. The delivery shows `handled: issue_comment` and a non-null `posted_comment_id`.

Also comment `` `@minici shrink` `` (inside backticks). Expected: no reply, and the delivery shows `"reason":"no_direct_at_minici_mention"`.

## 7. GitHub App: installation events

1. Uninstall the app from `<TEST_OWNER>/<TEST_REPO>`, then reinstall it.
2. Recent deliveries → `installation` (created / deleted) → Redeliver.

Expected: `HTTP 200`, body `{"ok":true,"ignored":true}`. No GitHub API calls and no comment posted.

## 8. GitHub App: pull request and check run payloads

1. Open a pull request in `<TEST_OWNER>/<TEST_REPO>` (any small change).
   Expected in the `pull_request` delivery: `HTTP 200`, `"handled":"pull_request"`, `"refreshed_repo":"<TEST_OWNER>/<TEST_REPO>"`, `"slack_threshold_alert_sent":false` unless `SLACK_WEBHOOK_URL` is set and the repo's gross monthly cost is at least $50.
2. `check_run` events are delivered because the manifest now subscribes to them. Expected: `HTTP 200`, `"ok":true`, `"refreshed_repo":"<TEST_OWNER>/<TEST_REPO>"`.

## 9. URL check

Every URL the app uses should be `https://minici.dev`:

```sh
grep -RhoE 'https?://[^" ]+' integrations/ web/setup-github-app.html | sort -u
```

Expected: only `https://minici.dev...` lines, plus unrelated documentation links. Any `http://` or `www.minici.dev` hit in `integrations/` is a failure.

## 10. Clean up

- Remove any test secret you added for this run (for example `SLACK_BOT_TOKEN`).
- Delete the test comments and the `#minici-test` messages.
- Leave `GITHUB_WEBHOOK_SECRET` in place. Removing it means every webhook delivery is rejected with HTTP 401.

## Open questions

- Existing GitHub Apps must enable the `check_run` event in their settings (manifest changes do not apply to apps already registered).
- Slack interactive buttons (`/slack/interactions`) have local signature and response tests. Clicking a real button in Slack is still a manual check.
- The Linear webhook handler (`/webhooks/linear`) now fails closed like GitHub: set `LINEAR_WEBHOOK_SECRET` before enabling the Linear webhook, or every delivery returns HTTP 401.
