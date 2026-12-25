# MiniCI share: Send an Unlisted FinOps Report Link

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-share-unlisted-finops-report-links/`
> - **Meta Title:** `minici share: Unlisted FinOps Report Links`
> - **Meta Description:** `minici share uploads a CI cost report and returns an unlisted link. See exactly what is sent, what it needs, and when to keep the report local.`
> - **Target Keywords:** `minici share`, `unlisted CI cost report`, `FinOps report link`, `GitHub Actions cost report`

---

**Quick answer:** `minici share` runs the local cost analysis of a repository, uploads the report to MiniCI Cloud, and prints a link to the unlisted result. It needs a license key from a paid plan. The key comes from `--key`, the `MINICI_KEY` or `MINICI_CLOUD_KEY` variable, or the saved file. Without a key it prints a message and uploads nothing, and the upload includes the path you pass, so run it from the repository root.

## A cost review that turns into five copies

Picture a FinOps lead who needs to send the CI cost review of three repositories to finance by Friday. The numbers sit in a terminal, so someone takes a screenshot, someone else emails an HTML file, and two weeks later the file on the shared drive came from a branch that no longer exists. This is an illustrative scenario, not a real customer.

Every copy drifts from the repository the moment it is saved. Nobody can tell which copy the CFO read. A single link to a report the team can regenerate is easier to keep current.

## What share does

`share` calls the same analysis function as `breakdown` on the path you give it. It renders the report as HTML and as compact JSON, then posts both to `/v1/cloud/share` with your key as a bearer token. The text output then prints the link and a Markdown badge. The logic is in `crates/minici/src/main.rs`, lines 4964 to 5086.

The upload carries these fields (lines 5029 to 5038):

- the repository name and the first detected provider
- three monthly figures: gross compute, net billed compute, and developer wait
- the compact JSON report, which includes the path string you passed
- the full HTML report, which prints that same path

The payload is written to the system temp directory while the upload runs, then deleted. The source sends no repository files. The report carries the rows that `breakdown` prints: workflow file names, job IDs, runner labels, and costs.

I did not run `share`, because it uploads. The claims above come from the source and the help text. The server side, including who can open a link and for how long, is not in this repository, so this post makes no claim about it.

## Run it

Help runs without touching the network. The placeholders are removed from these lines:

```
minici share --help
--path, --repo    Repository to report on [default: .]
--format          Output format for the result [default: text]
--quiet, -q       Suppress banners
```

Run from the repository root:

```
minici share --path . --quiet
minici share --path . --format json
```

A relative path keeps your local directory layout out of the upload. The repository name is still sent. It is the GitHub slug when the repository has a GitHub remote.

## How to read the output

I did not run the upload, so these are the strings the code prints.

| Output | What it means |
| :--- | :--- |
| "Unlisted Cloud FinOps Report" followed by the `share_url` the server returns | The upload was accepted. This is the link you share. |
| "Live Trend SVG Badge" followed by a Markdown image | A badge that points at the badge URL the server returns. |
| `--quiet` prints only the link | Useful in scripts and chat messages. |
| `--format json` prints the raw API response | Use it when you need the fields. |
| "Could not upload shared report" on stderr (not printed with `--quiet`) | The upload failed, and the exit code is still 0. |
| "does not exist; nothing uploaded" with exit code 2 | The path is wrong. Nothing was sent. |
| The no-key message with exit code 0 | No key is saved, and nothing was uploaded. |

## When not to use it

- It needs the network and a saved key. For a local result, run `minici breakdown` and keep the output in your own storage.
- A failed upload exits 0, so a CI step cannot detect it from the exit code. Check that the output contains the link.
- The help says the command requires a paid plan. The CLI only checks that a key exists. The plan check happens on the server.
- Review the report before you share it outside the company. It names workflows and runners.

## Questions people ask

### Is a link from minici share private?

The CLI calls the report unlisted, and the help says the same. Who can open the link and for how long is decided on the server, which is not in this repository. Check the sharing rules before you send a link outside your company.

### What does minici share upload?

It uploads the repository name, the provider, three monthly cost figures, a compact JSON report, and a full HTML report. The reports hold the same rows as `breakdown`, along with the path string you passed. The source sends no repository files.

### Can I share a report without a paid plan?

No upload happens without a saved key. The CLI prints a message and sends nothing. For a free local result, run `minici breakdown` and keep its output.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Login and the license key](/blog/minici-login-license-key-for-paid-plans/)
- [Cut GitHub Actions compute waste with surgical shrink](/blog/cut-github-actions-compute-waste-with-surgical-shrink/)
