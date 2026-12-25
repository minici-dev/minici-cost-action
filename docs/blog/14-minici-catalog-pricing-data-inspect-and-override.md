# MiniCI catalog: Inspect and Override the Pricing Rates

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-catalog-pricing-data-inspect-and-override/`
> - **Meta Title:** `MiniCI catalog: inspect and override CI pricing`
> - **Meta Description:** `List the per-minute CI runner and cloud VM rates MiniCI uses, filter them, and override or reset one rate. Covers the read-only list and sync.`
> - **Target Keywords:** `CI runner pricing per minute`, `GitHub Actions runner rates`, `CI pricing catalog`, `override CI rate`

---

**Quick answer:** `minici catalog list` prints the per-minute runner and cloud VM rates MiniCI uses as JSON, and `--filter` narrows them by text. `minici catalog set` changes one SKU's rate and pins every SKU's current rate in `~/.minici/pricing_overrides.json` until `minici catalog reset` deletes it. Listing is read-only, and `sync` is the subcommand that can reach the network.

## The bill is only as right as its rates

Illustrative scenario: a platform team negotiates a lower rate for its self-hosted runners. The cost model still prices those runners at the list rate, so every report overstates the spend by the difference. Nobody notices until someone asks why the numbers do not match the contract.

Before anyone can correct a rate, they need to see which rate the tool uses and where it came from. The catalog is the place to look.

## What the catalog holds

The help text describes the catalog as the Multi-Vendor & Cloud Compute Pricing SKU Catalog, which you can inspect, filter, sync or override. The default rates are compiled into the binary from the pricing tables in the repository. For cloud VM SKUs, `catalog list` shows a cached quote from `~/.minici/cloud_prices.json` when one exists (catalog.rs:1377-1378). An override file in your home directory changes them on your machine only.

## Run it

Read the help, then list the rates for one family of instances:

```bash
minici catalog --help
minici catalog list --filter c7g
```

The filter returns 8 entries. The first two, trimmed, look like this:

```
[
  {"provider":"self-hosted-aws","sku_label":"aws-c7g.xlarge-on-demand","os":"Linux","arch":"arm64","vcpus":4,"ram_gb":8.0,"rate_per_min_usd":0.002420,"ceil_to_whole_minute":false,"free_tier_mins_per_month":0.0,...},
  {"provider":"self-hosted-aws","sku_label":"c7g.large","os":"Linux","arch":"arm64","vcpus":2,"ram_gb":4.0,"rate_per_min_usd":0.001210,...},
  ...
]
```

Cross-check: the `c7g.xlarge` row is $0.002420 a minute, which is $0.1452 an hour. That matches the built-in rate that `minici cloud-price` printed for us-east-1 on a machine with no cached quote.

The override commands change files, so I did not run them here. They look like this:

```bash
minici catalog set c7g.xlarge 0.0025
minici catalog reset
```

## How to read the output

| Field | What it means |
| --- | --- |
| `provider` | The vendor table the SKU belongs to |
| `sku_label` | The name `catalog set` takes |
| `vcpus`, `ram_gb` | The size the model uses |
| `rate_per_min_usd` | USD per billed minute, which the model multiplies by minutes |
| `ceil_to_whole_minute` | Whether billed minutes round up to the next whole minute |
| `free_tier_mins_per_month`, `paid_team_included_mins` | Included minutes before cost starts |

The list goes through the same resolver the model uses, so an override shows up in it.

## When not to use it

- **Overrides are local.** The file lives at `~/.minici/pricing_overrides.json` on the machine that sets it. A CI runner or a colleague's laptop does not see it, so the rates in CI stay at the built-in values unless you change them there too.
- **The range is 0.0 to 25.0 USD a minute.** `set` accepts a leading `$`, and it rejects anything outside that range or not a number.
- **`set` does not check the name.** If the SKU matches no runner entry, the command still saves the value and reports success. Run `catalog list` afterward to confirm the rate changed.
- **`reset` removes every override.** It deletes the whole file, not one entry.
- **`sync` reaches the network.** It can fetch a rates feed from a URL set in `MINICI_RATES_URL` or `--rates-url`, and `--cloud` or `--live` look up cloud VM prices. I did not run it for this post.

## Questions people ask

### Does an override change my CI bill?

No. It changes the rate MiniCI uses on the machine where the file lives, so that machine's reports move. Your vendor invoice does not change. Use an override to match a negotiated rate in your estimates, and keep the invoice as the record.

### Where do the default rates come from?

They are compiled into the binary from the pricing tables in the repository. Run `minici catalog list` to see them for the version you have, and run `minici --version` to check that version before you compare against a published table.

### How do I confirm an override took effect?

Run the same `catalog list --filter` command again. Because the list goes through the resolver the model uses, the rate it shows is the rate the model will use.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [MiniCI cloud-price: AWS, GCP and Azure VM rates](/blog/minici-cloud-price-vm-lookup-aws-gcp-azure/)
- [MiniCI migrate: runner move payback verdict](/blog/minici-migrate-runner-payback-verdict/)
