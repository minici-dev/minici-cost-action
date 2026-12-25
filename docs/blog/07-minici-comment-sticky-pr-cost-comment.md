# minici comment: One Sticky Cost Comment per Pull Request

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-comment-sticky-pr-cost-comment/`
> - **Meta Title:** `minici comment: Sticky PR Cost Comment and @minici`
> - **Meta Description:** `Render or post one sticky CI cost comment per pull request with minici comment, then answer @minici commands in the same thread. Real local output.`
> - **Target Keywords:** `sticky pull request comment`, `CI cost comment GitHub`, `minici comment`, `@minici bot reply`

---

**Quick answer:** `minici comment` renders the CI cost report as Markdown for a GitHub pull request or GitLab merge request, or as a Slack payload. With `--post`, it updates one existing comment on the pull request instead of adding a new one on every push. The same command answers `@minici` commands in a comment thread, such as `@minici breakdown` or `@minici why`, and it posts only when you pass `--post` or set a Slack webhook in the environment.

## One comment per push is too many comments

Picture a pull request with a cost bot that adds a new comment on every push. By the end of the week there are a dozen near-identical reports, and the one the reviewer needs is buried in the middle of the thread.

The fix is a single comment that gets rewritten on each push, plus a way to ask a question in the same thread without losing that comment.

## What `comment` does

`minici comment` takes a platform (`github`, `gitlab`, or `slack`) and renders the same analysis as the other verbs, with a diff section when you pass `--compare-to`. Each rendered GitHub comment starts with two hidden HTML markers: `<!-- minici-behavior:update platform:github -->` and `<!-- minici-cost-comment -->`. The sticky update searches the existing comments for the marker and rewrites the first match. `--behavior new` posts a fresh comment instead.

Replies come in through the same command. When the event JSON from a GitHub webhook contains a comment with `@minici`, the body is routed by `route_at_minici_comment_command_with_base` in `crates/minici/src/main.rs`. Commands map to the other verbs: `breakdown`, `why` or `anomalies`, `diff`, `shrink`, `accelerate`, `migrate`, `permissions`, and `ask`. Anything else is treated as a plain-language question. Comments from bots and comments that already carry a minici marker are skipped.

## Run it

Render locally to a file. Use `--quiet` to keep stdout clean:

```
minici comment github --path . --compare-to origin/main --out-file minici-comment.md --quiet
minici comment slack --path . --out-file slack.json --quiet
```

In CI, the action's reply step adds `--pr`, `--event-path`, `--behavior new`, and `--post`. Its pull request step adds `--event-path`, `--behavior update`, and `--post`. Do not run those locally, because they write to the pull request. The post needs `GITHUB_TOKEN` or `GH_TOKEN`, or `gh auth login` with `--consent`, as the error text in `crates/minici/src/main.rs` says.

To test the reply path without posting, I wrote a sample webhook payload with the body `@minici breakdown please` into the scratch folder and rendered it with `--event-path`. The output began with the markers, then the breakdown summary:

```
<!-- minici-behavior:update platform:github -->
<!-- minici-cost-comment -->
**Summary:** `8` workflow(s) • `28` expanded matrix job(s) • **`$948.27/mo`** gross compute (**`$936.43/mo`** net billed, `8010.1%` of `2000m` free quota) • **Dev Wait:** `$2139.02/mo` (`11.4m` critical path)
```

The sticky render of this repository, with no `--compare-to`, has a diff table with zero deltas. That is the same default as `diff`, covered in [the diff post](/blog/minici-diff-pull-request-cost-change/). The rest of the comment looks like this, trimmed:

```
| **Monthly CI Compute Cost** | `$948.27/mo` | **`$948.27/mo`** | **`+$0.00/mo` (`+0.0%`)** |
- *No workflow or matrix SKU changes detected between base and head.*
- **Hung-Job Guardrail:** `6` job(s) lack `timeout-minutes` (`$73.44` worst-case 6-hour default timeout exposure)
<!-- minici-agent-meta: {"schema":"1.0","platform":"github","delta_expanded_jobs":0,"delta_billed_mins_per_run":0.00,"base_monthly_usd":948.27,"head_monthly_usd":948.27,"delta_monthly_usd":0.00,"delta_dev_wait_usd":0.00,"reducible_monthly_usd":527.26, …} -->
```

## How to read the comment

- **The diff table** compares base and head. It is only meaningful when `--compare-to` names a real base.
- **Cost drivers** list the changed workflows and matrix entries. The section says so when nothing changed.
- **Unit economics and the guardrail lines** are the same numbers the breakdown and anomalies verbs print.
- **The agent-meta block** is an HTML comment, so readers do not see it. It is a small JSON object with the deltas, for tools and agents that read the thread.

## When not to use it

- **Without `--compare-to`, the diff is zero.** The base defaults to the current directory, which is also the head. Pass the base the pull request targets.
- **Replies and sticky comments share markers.** The update lookup returns the first comment that carries a minici marker, and @minici replies carry the same marker. Keep the sticky comment older than any reply. If it is missing, an update can land on a reply.
- **Posting is opt-in.** Without `--post`, nothing is written to GitHub or GitLab. Slack sends only when a webhook is given with `--webhook-url`, set in the environment, or requested with `--post`. Discovering an ambient webhook asks for consent first.
- **Failures do not fail the job.** The action runs each post with `|| true`, so a post that fails leaves the check green. Read the step log if the comment does not appear.

## Questions people ask

### Will the action add a comment on every push?

No. The pull request path uses `--behavior update`, which rewrites the sticky comment in place. Replies to `@minici` use `--behavior new`, so each answer is its own comment. In the repository's `action.yml`, those are the two GitHub post calls.

### Can I run `@minici` commands from the command line?

Yes. Pass `--event-path` with a GitHub webhook event JSON. The command routes the comment body and renders the reply. Without `--post`, the reply goes to stdout or `--out-file` and nowhere else.

### What stops the bot from answering itself?

Two checks. Comments authored by a bot are skipped, and bodies that already contain a minici marker are ignored, so a reply is never routed back into the router.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [minici diff: the CI cost a pull request adds](/blog/minici-diff-pull-request-cost-change/)
- [How to connect the AI CI teammate to Slack, Linear and GitHub](/blog/how-to-connect-ai-ci-teammate-slack-linear-github/)
