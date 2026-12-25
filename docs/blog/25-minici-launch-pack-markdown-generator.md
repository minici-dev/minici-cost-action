# MiniCI launch-pack: Markdown Drafts for Launch Posts

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-launch-pack-markdown-generator/`
> - **Meta Title:** `minici launch-pack: Launch Draft Generator`
> - **Meta Description:** `minici launch-pack writes six Markdown drafts for launch posts and partner profiles. See what it writes, what it does not check, and how to run it.`
> - **Target Keywords:** `minici launch-pack`, `launch post Markdown generator`, `partner profile template`, `CI cost tool launch copy`

---

**Quick answer:** `minici launch-pack` writes one Markdown file with six drafts: a YC application, a Product Hunt listing, a Reddit post, a LinkedIn post, an AI coding agent profile, and a grant profile. The text is fixed in the source, and the only inputs are a feature name and one timing number. Treat it as a drafting helper for maintainers, and check every price and claim before you publish.

## One price, two sources

Picture a maintainer who reads the CLI help and then drafts a grant application that afternoon. The generated pack quotes a $79 tier, the login help lists a $10 Pro tier, and neither was checked against the other. This is an illustrative scenario, not a real launch.

A reviewer who finds two prices in two drafts stops trusting both. The cost is not the typo. It is the time spent working out which number is current.

## What launch-pack writes

`launch-pack` needs `--out`, a folder. It writes `F3_RECEIPT_LAUNCH_PROFILES.md` into that folder (`--out-file` writes to an exact file path instead). The optional `--feature` sets the name used in the title and the YC section, and it defaults to `cost-receipt`. The arm is in `crates/minici/src/main.rs`, lines 5225 to 5269.

The six sections come from `generate_post_tool_use_launch_pack` in `crates/minici/src/renderer.rs`, lines 1929 to 1961. The generator reads no pricing data. The one measured input is a timing of the current directory, floored at 180 microseconds (`crates/minici/src/main.rs`, line 5258 to 5260).

The source does not label the command internal, and the top-level help lists it. Its output is still founder copy for applications and launch pages, so it is a helper for maintainers, not a feature for your users.

## Run it

Run it from the repository root, because the timing comes from the current directory:

```
minici launch-pack --out launch-pack-demo
```

I ran the same command with `--out` pointing at a scratch folder. The output line, with the path shortened:

```
Generated 6-Channel PostToolUse Launch & Partner Profile Pack -> launch-pack-demo/F3_RECEIPT_LAUNCH_PROFILES.md
```

The folder holds one file, `F3_RECEIPT_LAUNCH_PROFILES.md`, of 36 lines. Its six sections are the YC application, the Product Hunt listing, the Reddit post, the LinkedIn post, the AI coding agent profile, and the grant profile.

## How to read the output

Check each section before you use it.

| Section | What to check before you use it |
| :--- | :--- |
| YC application | Pricing and founder lines against the current release |
| Product Hunt listing | The speed wording and the feature claims |
| Reddit post | Each benchmark and cost figure |
| LinkedIn post | The latency number and the license line |
| AI coding agent profile | Hook names against the current plugin list |
| Grant profile | The license and telemetry claims |

Two lines in the generated file need extra care:

- The pricing line says "Team Pro ($79/mo flat per GitHub Org)". The login help lists "Pro $10" (`crates/minici/src/main.rs`, line 2609). The two disagree, and the generator cannot tell which one is current.
- The "empirically measured" line is one timing of the current directory. It is not a benchmark. Figures from a real comparison across repositories are in [the 10-repository GitHub Actions cost benchmark](/blog/github-actions-cost-benchmark-10-largest-open-source-repos/).

If the folder cannot be written, the command still prints the success line, because the write error is ignored (`crates/minici/src/main.rs`, lines 5264 to 5268).

## When not to use it

- Do not publish the output unedited. Prices and benchmark sentences are fixed text.
- Do not put it in customer docs or the CLI help. It is founder copy.
- Do not run it outside the repository you want to describe. The timing reflects whatever directory you are in.
- Without `--out` it exits 2 and writes nothing (`crates/minici/src/main.rs`, lines 5253 to 5257).

## Questions people ask

### Is minici launch-pack a feature my users can run?

It is listed in the top-level help, but its output is founder copy for applications and launch pages. Treat it as a drafting helper for maintainers, not a feature for your users.

### Why does the generated pack show a different price than the login help?

The price line is fixed text in `crates/minici/src/renderer.rs` (line 1934). The generator reads no price data, so it can drift from the plan list in `crates/minici/src/main.rs` (line 2609). Update both sources before you publish either one.

### Can I trust the benchmark number in the generated pack?

Only as a single timing. It is one analysis of the current directory, floored at 180 microseconds. It says nothing about other repositories, and it is not a comparison across runners.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [GitHub Actions cost benchmark across 10 large repositories](/blog/github-actions-cost-benchmark-10-largest-open-source-repos/)
- [Login and the license key](/blog/minici-login-license-key-for-paid-plans/)
