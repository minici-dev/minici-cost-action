# MiniCI cloud-price: Look Up AWS, GCP and Azure VM Rates Offline

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-cloud-price-vm-lookup-aws-gcp-azure/`
> - **Meta Title:** `MiniCI cloud-price: AWS, GCP, Azure VM price lookup`
> - **Meta Description:** `Look up on-demand and spot prices for AWS EC2, GCP and Azure VM types with MiniCI cloud-price. Offline by default, with the source of each rate shown.`
> - **Target Keywords:** `AWS EC2 price lookup CLI`, `GCP Compute Engine price`, `Azure VM spot price`, `cloud VM hourly price`

---

**Quick answer:** `minici cloud-price` returns the on-demand and spot hourly rate for an AWS, GCP or Azure VM type in a region, along with the per-minute rate MiniCI uses. Without `--live` it makes no network requests: it uses a cached quote if one exists, or the rate built into the binary, and it prints which one. Pass `--live` only when you need a current number and have credentials or a consented CLI set up.

## The fleet size question nobody can answer from memory

Illustrative scenario: a capacity plan says the build fleet needs eight 4-vCPU ARM64 hosts in one European region. Someone asks what that costs per hour. The answer is in a cloud console, a spreadsheet from last quarter or a colleague's head, and each source disagrees a little.

The hourly rate is the input that moves the answer. Multiply it by hours and hosts, and a small difference in the rate becomes a visible difference in the monthly figure.

## What cloud-price does

The help text says the command resolves AWS EC2, GCP Compute Engine, or Azure VM on-demand and spot pricing. Without `--live`, it checks a local cache of earlier quotes at `~/.minici/cloud_prices.json` first, then the rate table built into the binary, adjusted by a regional multiplier. With `--live`, it skips the cache and tries a live lookup first. That lookup uses configured API credentials, or a local Infracost CLI if you have consented to it. It also reads `~/.config/infracost/credentials.yml` and `~/.minici/test-secrets.env` (providers.rs:695-760). The files are read before the consent check. Credentials are used only after consent. If live pricing is unavailable, the command says so and falls back to the built-in rate.

## Run it

```bash
minici cloud-price --help
minici cloud-price c7g.xlarge --region us-east-1
minici cloud-price c7g.xlarge --region eu-west-1 -v
minici cloud-price n2-standard-4 --region us-central1
minici cloud-price Standard_D4s_v5 --region eastus
minici cloud-price c7g.xlarge --region us-east-1 --format json
```

The `-v` run shows the decision path. The live flag is false, so the command stops at the cache:

```
[minici cloud-price] Starting quote: provider=aws, instance=c7g.xlarge, region=eu-west-1, live=false.
[minici cloud-price] Using the local hot-cache quote; live lookup was not requested.
[minici cloud-price] Final result: provider=aws, instance=c7g.xlarge, region=eu-west-1, source=hot_cache.
Cloud VM Quote: `c7g.xlarge` (aws • eu-west-1) | On-Demand: $0.1554/hr ($0.00259/min) | Spot: $0.0513/hr | Source: hot_cache
```

The JSON form carries the same values for a script:

```
{"cloud":"aws","instance_type":"c7g.xlarge","region":"us-east-1","on_demand_hourly_usd":0.1450,"spot_hourly_usd":0.0479,"rate_per_min_usd":0.00242,"source":"hot_cache"}
```

On a machine with no cached quote, the built-in rates for `c7g.xlarge` are:

| Region | On-demand per hour | Spot per hour | Source |
| --- | --- | --- | --- |
| us-east-1 | $0.1452 | $0.0480 | embedded_seed |
| eu-west-1 | $0.1557 | $0.0515 | embedded_seed |
| ap-south-1 | $0.1372 | $0.0454 | embedded_seed |

These figures are calculated from source, not copied from a run. The us-east-1 base rate is $0.1452 an hour (catalog.rs:1257). eu-west-1 applies the compute multiplier 1.072 and ap-south-1 applies 0.945, both from `pricing/cloud_instances_seed.json`. The cache on the machine where this post was written held other values for these regions, so this table is not a re-run.

The per-minute figure is the hourly rate divided by 60, which is why $0.1452 an hour appears as $0.00242 a minute.

## How to read the output

- **On-Demand** is the hourly price, with the per-minute figure in parentheses. This is the number to use for steady capacity.
- **Spot** is the hourly spot price from the same source. Spot prices move, so treat it as a snapshot.
- **Source** tells you where the number came from. `hot_cache` is a cached quote on this machine. `embedded_seed` is the built-in table times the regional multiplier. `live_cloud_graphql` or `live_cloud_iac` appears only with `--live`.
- **An unknown type stops the command.** `m9.nonexistent` exited with code 2 and the message "no catalog price. Check the type name."

## When not to use it

- **Built-in rates are not live prices.** `embedded_seed` comes from the table compiled into this MiniCI version. For a current number, use `--live` and check the source label.
- **The region is not checked.** `--region xx-fake-9` returned a quote, using the default multiplier, with no error. Check region names yourself.
- **Keep flags out of the instance argument.** Passing `"c7g.xlarge --region eu-west-1"` as one quoted argument returned a us-east-1 quote, with no warning. The region was dropped silently.
- **A cached quote is a snapshot.** `hot_cache` means the value came from `~/.minici/cloud_prices.json`, which can hold live quotes or built-in rates. The label does not say which.

## Questions people ask

### What does embedded_seed mean?

The rate comes from the catalog compiled into this MiniCI version, adjusted by a regional multiplier. It is not a quote from a live price feed. Check the version with `minici --version`, and run with `--live` when you need the current figure.

### Can I use cloud-price to size runners?

It gives you a price, not a sizing recommendation. Pair the hourly rate with the minutes your jobs actually use, which `minici breakdown --path . --all` shows, and with the size of runner each job needs.

### Why does the quote print a per-minute number?

Because MiniCI bills minutes. The per-minute figure is the hourly rate divided by 60. For `c7g.xlarge` in us-east-1, that is $0.1452 divided by 60, which rounds to $0.00242.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [MiniCI catalog: inspect and override the pricing rates](/blog/minici-catalog-pricing-data-inspect-and-override/)
- [Safe CI architecture migration to ARM64](/blog/safe-ci-architecture-migration-arm64/)
