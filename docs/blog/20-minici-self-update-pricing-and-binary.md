# minici self-update: What It Writes and What It Skips

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-self-update-pricing-and-binary/`
> - **Meta Title:** `minici self-update: What It Writes and Skips`
> - **Meta Description:** `minici self-update rewrites the local pricing overrides file and copies the binary. It fetches no new release. Written from the source, not run.`
> - **Target Keywords:** `minici self-update`, `CI cost pricing overrides`, `MiniCI binary update`, `GitHub Actions rate per minute`

---

**Quick answer:** `minici self-update` rewrites the local pricing overrides file, runs a price check if the current folder contains the sync script, and copies the running binary into an install folder. It does not download a newer MiniCI release or touch CI workflow files. This article was written from the source and the help text, and the command was not run while writing it.

## An estimate that disagreed with the invoice

Illustrative scenario: a team's pull request comments show a monthly figure for a Linux runner that does not match the cloud invoice. One laptop has an older binary, another has a newer one, and nobody knows which rate each copy uses.

That is why the update command deserves a close read. It writes to your home folder and replaces the installed binary, so check what it touches before a team runs it.

## What the command does

`minici self-update` also works as `upgrade`. The help text (`crates/minici/src/main.rs`, near line 2586) says the command refreshes local pricing overrides from the compiled catalog and cached cloud quotes, checks catalog drift, and copies the binary into the install directory. It also says the command does not download a newer release or request live cloud pricing.

The handler (main.rs, lines 4730 to 4829) runs four steps in order:

1. It rewrites `~/.minici/pricing_overrides.json` with one rate per catalog SKU.
2. If the current folder contains `tools/sync_rust_sku_catalog.py`, it runs that script with `--check` under python3. The script compares the vendor price files with the catalog. The same happens for `tools/pricing_watch.py --self-test` when that file exists.
3. It prints the cloud VM catalog version. That is a fixed string in the source.
4. It copies the running binary to `minici` in the install folder. The default is `~/.local/bin`, and `--install-dir` changes it. The copy is skipped when the running binary is already the destination.

The command does not touch CI workflow files. I found no network calls in the handler. The sync script is absent from this repo, so I could not check its network use.

## Run it

This article shows no output from the command. It was not run while writing, because it reinstalls the binary and rewrites the pricing file. These are the commands a reader would type:

```bash
minici self-update
minici self-update --quiet
```

To see the catalog entry for one runner label, use the read-only listing. This is the output on the machine used for this article:

```bash
minici catalog list --filter ubuntu-latest
```

```text
[
  {"provider":"github-actions","sku_label":"ubuntu-latest","os":"Linux","arch":"x86_64","vcpus":2,"rate_per_min_usd":0.006000, ...}
]
```

## How to read the output

The banner has four steps. Read them like this:

- **[2/4] Verifying 0.00% parser drift** prints before the check runs.
- **Vendor Price Watch Check : PASSED (0 Parser Drift)** is the banner for a passing check, and it also prints when the check cannot start. A missing python3 counts as a pass (main.rs, lines 4780 to 4781). FALLBACK ACTIVE means the script exited non-zero, and its report is not shown.
- **Cloud Compute Catalog** shows a fixed version prefix (`embedded-cloud-catalog-v0.9.1`) and a SKU count, not a verification (`crates/minici/src/main.rs`, line 4798).
- **Exit Code 0 Always** means write and copy errors are ignored. Exit 0 shows the command finished, not that files were written.

Rates already in the overrides file are read back before the file is rewritten. For CI runner SKUs, a value already in the file beats the one compiled into the new binary (`crates/minici/src/catalog.rs`, lines 706 to 726, and main.rs, lines 4756 to 4770). From reading the code, not from a test run, a rerun after an upgrade keeps the old values. Deleting `~/.minici/pricing_overrides.json` removes those overrides.

## When not to use it

- It replaces whatever sits at the install path, then reports success. Run `command -v minici` afterwards to see which binary your PATH finds.
- It copies the binary that is running. A newer release must reach the machine through your normal install path first, because the command does not fetch one.
- It runs `tools/sync_rust_sku_catalog.py` from the current folder. Inside a cloned repository, that means running the repository's own Python. Run it from a folder you trust.
- The file stores per-minute rates only. Contract terms and discounts are not in it.

## Questions people ask

### Does self-update download a new MiniCI release?
No. The help text says so, and the handler contains no download. It copies the binary that is already running, so a newer binary has to arrive through your normal install path first.

### Does self-update change my CI workflows?
No. The handler writes the pricing overrides file and the installed binary. It does not open workflow files. The sync script is absent from this repo, so its `--check` mode could not be checked here.

### Does it need network access?
The handler makes no network request in the code path I read. The price check runs a sync script when one is present, and that script is absent from this repo, so its network use was not checked here. The printed guarantee says the command falls back to the embedded catalog when it is offline.

## Where to go next
- Repo: https://github.com/minici-dev/minici-cost-action
- Check the install first: [doctor guide](/blog/minici-doctor-environment-and-plugin-health/)
- Plugin commands: [plugin guide](/blog/minici-plugin-install-list-remove/)
