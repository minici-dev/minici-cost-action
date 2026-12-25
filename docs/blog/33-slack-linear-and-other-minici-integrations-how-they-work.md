# How MiniCI's Slack, GitHub, and Linear Integrations Work

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/slack-linear-and-other-minici-integrations-how-they-work/`
> - **Meta Title:** `MiniCI Slack, GitHub and Linear Integrations Explained`
> - **Meta Description:** `Which MiniCI integrations ship in the repo, how the GitHub Action and Slack webhook post cost replies, and where Linear stands today.`
> - **Target Keywords:** `MiniCI Slack app`, `MiniCI GitHub App`, `@minici PR bot`, `CI cost bot Linear`

---

**Quick answer:** MiniCI reaches GitHub through a composite Action that runs in your own workflow and answers `@minici` comments on pull requests, and it reaches Slack through an incoming webhook that the CLI posts to. Linear is not in the `minici` CLI. The Cloudflare Worker has a Linear webhook path with tests, but its OAuth setup was not live in the December 8, 2026 readiness snapshot.

## Start with the question a reviewer asks

A pull request changes one line in a workflow file. The reviewer wants to know what that does to the bill before approving it. An hour later, someone in Slack asks the same thing. The answer should show up in the pull request thread and in the channel, not in a spreadsheet at the end of the month.

Only some of those paths exist in code today. The table below lists what the repo contains and where each piece runs.

## What ships in the repo

| Integration | What the repo contains | Where it runs | Status here |
| :--- | :--- | :--- | :--- |
| GitHub Action | `action.yml` | Your workflow, with the workflow's `GITHUB_TOKEN` | Shipped. Runs `breakdown`, `diff`, and `comment github --post` |
| Slack incoming webhook | `comment slack --webhook-url` in the CLI | Your runner posts a Block Kit message | Shipped in the CLI |
| GitHub App | `integrations/github-app-manifest.json` | Hosted webhook at the MiniCI API | Manifest, plus a Worker route at `/webhooks/github` (`worker.js:2236`). The handler was not traced |
| Slack app | `integrations/slack-app-manifest.json` | Slash command and events at the MiniCI API and Edge | Manifest, plus Worker routes at `/slack/events` (`worker.js:2520`) and `/slack/interactions` (`worker.js:2576`). The handlers were not traced |
| Linear | No Linear code in `crates/minici/src/` | Cloudflare Worker and Edge service | Webhook and OAuth path described and tested. Not live per the December 8 snapshot |

I searched `crates/minici/src` for Linear. The hits are a test fixture job named `notify-linear`, a comment about linearly interpolated percentiles, and retention-curve settings named `linear` (for example at `main.rs:6612` and `engine.rs:3390`). None of them talks to Linear.

## How the GitHub Action answers @minici

The composite step in `action.yml` handles the `issue_comment` event. It does four things before it posts anything:

1. It exits unless the comment is on a pull request.
2. It skips comments from bots and comments that already carry a MiniCI marker, so the bot cannot reply to itself.
3. It strips inline code and quoted lines before looking for `@minici`. A mention inside backticks or a `>` quote does not trigger a reply.
4. It fetches the pull request head, checks it out, and runs `minici comment github --post --behavior new`.

The posting step uses the workflow's token, so the calling workflow must grant the job permission to write comments. The Action does not set that permission for you.

You can test the reply path without posting. Save a sample `issue_comment` event and render it:

```
minici comment github --path . --event-path issue-comment-event.json --pr 42 --behavior new
```

The output starts with a marker comment and then a short receipt. The lines below are trimmed from the `@minici why` template for this repository, not from a full PR reply:

```
- **Unit Economics:** **`$8.76` / merged PR** and **`$32.70` / active developer / mo**
- **7d vs Prior Baseline Velocity:** `1.00x` (Alert active: `false`, Projected EOM: **`$948.27/mo`**)
- **Hung-Job Timeout Guardrail:** `6` job(s) missing `timeout-minutes` (`$73.44` worst-case 6-hour exposure)
- **Recommendation:** Run `@minici shrink` for committable PR suggestions.
```

Those numbers come from a static read of this repository's workflows, which is why the receipt says `static_heuristic`. They are estimates from the YAML, not from your run history.

## The Slack path

There are two Slack paths, and they do different things.

The first is the incoming webhook. `minici comment slack`, given the webhook with `--webhook-url`, renders a cost message as Block Kit JSON and posts it to a webhook you created in Slack. The Action runs this when you set its `slack-webhook-url` input. The CLI takes an explicit `--webhook-url` or the `MINICI_SLACK_WEBHOOK_URL` variable as given. It reads an ambient `SLACK_WEBHOOK_URL` only after consent (`crates/minici/src/permissions.rs`, the `discover_slack_webhook_with_consent` function).

The second is the Slack app. Its manifest declares a bot user named MiniCI, one slash command (`/minici`, with a usage hint that takes `breakdown`, `shrink`, `accelerate`, or `migrate` followed by a repository), and two bot events: `app_mention` and `member_joined_channel`. The bot scopes are `app_mentions:read`, `channels:read`, `chat:write`, `commands`, `groups:read`, and `incoming-webhook`. The manifest points the slash command at the MiniCI API and the events at the Edge URL. I did not trace the handler, so this post cannot say what a `/minici shrink` request does beyond the manifest's own description.

`groups:read` lets the app see private channels it has been invited to. Most security reviews will ask about that scope first.

## The GitHub App manifest

The App manifest asks for these repository permissions: `actions: read`, `checks: write`, `contents: read`, `issues: write`, `metadata: read`, and `pull_requests: write`. It subscribes to `issue_comment`, `pull_request`, and `pull_request_review_comment`.

Two items deserve a question before you install it. `checks: write` and `pull_requests: write` are write permissions. I also found no Checks API call in `crates/minici/src`, so the CLI has no code that uses the check permission. The hosted handler might, but this post did not trace it. Ask the vendor which code path needs `checks: write`.

## Linear: what exists and what does not

The Rust CLI has no Linear integration. Nothing in `crates/minici/src` calls the Linear API or receives a Linear webhook.

The Worker side is different. `docs/WORKSPACE_OAUTH_SETUP.md` describes a Linear OAuth flow. The callback creates an Issue webhook at the Edge URL. It generates a per-workspace signing secret (`worker.js:434`) and passes it to the Edge service (`worker.js:472`). `tests/test_worker_omnichannel.mjs`, around lines 194 to 220, sends a signed `AgentSessionEvent` to `/webhooks/linear` and expects a comment back through the Linear GraphQL API. I did not run that test in this review.

The same doc's readiness snapshot, checked on December 8, 2026, says the OAuth routes returned `404` on the live Worker and that the setup was not complete. So a Linear path exists in code and tests, but it was not live at that snapshot. This repo also has no code or docs for showing CI cost per Linear cycle. If someone tells you it exists, ask for the code path.

## What to do this week

1. Start with the GitHub Action alone. It gives you PR comments with the workflow's own token and no hosted App. Add the App only if you want a hosted bot and you have reviewed its permissions.
2. For Slack digests and alerts, create an incoming webhook and set the Action's `slack-webhook-url` input. You do not need the Slack app for that.
3. Before installing the Slack app, decide whether `groups:read` is acceptable for your workspace.
4. Ask the vendor which code path uses `checks: write`.
5. Treat Linear as unavailable. Check it yourself with `curl -I https://minici.dev/oauth/linear/start`. A `302` means the route is live. A `404` means it is not. A `503` means the route exists but the Linear client ID or secret is missing (`worker.js:523`).

## Questions people ask

### Do I need the GitHub App to get @minici replies on pull requests?

No. The composite Action in `action.yml` runs on `issue_comment` inside your own workflow and posts with the workflow's token. The App is a hosted option. This post did not trace its handler, so test its behavior on a throwaway repository before you rely on it.

### Does MiniCI integrate with Linear today?

Not in the CLI. The Cloudflare Worker has a Linear OAuth and webhook path, and `tests/test_worker_omnichannel.mjs` covers the webhook. The readiness snapshot in `docs/WORKSPACE_OAUTH_SETUP.md`, dated December 8, 2026, says the OAuth routes were not live.

### What does the MiniCI Slack app ask for?

Six bot scopes: `app_mentions:read`, `channels:read`, `chat:write`, `commands`, `groups:read`, and `incoming-webhook`. It subscribes to `app_mention` and `member_joined_channel` and registers one slash command, `/minici`. The full list is in `integrations/slack-app-manifest.json`.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [How to connect MiniCI as your AI CI teammate](/blog/how-to-connect-ai-ci-teammate-slack-linear-github/)
- [What MiniCI reads, sends, and enforces](/blog/minici-security-model-for-ci-data-and-tokens/)
