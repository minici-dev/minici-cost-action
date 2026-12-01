# Why We Built MiniCI

<!-- DRAFT for the founder to edit. Spots marked FOUNDER need your own story. -->

"Make something people want."

That is the Y Combinator motto, and it is credited to Paul Graham. ([ycombinator.com](https://www.ycombinator.com/) shows it on every page.)

I keep coming back to it. So here is the plain version of why I built MiniCI.

<!-- FOUNDER: add your own story here (the moment you first saw a surprise CI bill) -->

## What changed

AI agents write pull requests now. A lot of them.

Anthropic described this in "Redesigning source control at Anthropic" (Oct 13, 2026). They wrote:

> "The bottleneck, now, is all of the developer infrastructure built for human scale: source control, builds, and CI. In May 2026, Anthropic averaged around 2,500 code changes merged per day; as of September, we merged over 30,000 per day."

That is 2,500 a day in May and over 30,000 a day by September. They also say they do "on the order of 25 million code checkouts per day for CI." To cope, they built their own version control system, Scion, and a code review surface, Antique. And they ask:

> "What does CI even mean when hundreds or even thousands of changes can merge while tests are running?"

Source: [anthropic.com/research/redesigning-source-control](https://www.anthropic.com/research/redesigning-source-control).

Most of us are not Anthropic. But the same pressure lands on every team, just smaller.

Linear hit it too. Their post, "AI coding has made CI a bottleneck, so we reworked ours to keep up" (Mufeez Amjad, Sep 21, 2026), says:

> "Every PR still has to pass through CI, so as development accelerates, CI becomes a bottleneck, driving up infrastructure costs and leaving developers and agents waiting longer for feedback."

Source: [linear.app/now/ci-bottleneck-reworked](https://linear.app/now/ci-bottleneck-reworked). The [Hacker News thread](https://news.ycombinator.com/item?id=49792067) (317 points) has people describing the same bill from the other side. One commenter, TrueDuality, [wrote](https://news.ycombinator.com/item?id=49807214): "Internal costs are rising directly due to AI spend, we're still figuring out cost control and budgeting around this".

That comment is about AI spend in general, not CI. I include it because it is the same feeling: the bill grows and nobody planned for it.

## The gap I kept seeing

This part is my own experience, not a statistic.

When someone changes a workflow file, nobody can tell what it will cost. Add a matrix entry. Switch a runner. Drop a cache. The PR looks fine. Tests pass. It merges.

Nobody sees what that PR adds to the CI bill or to the wait time. The answer arrives weeks later, as an invoice.

<!-- FOUNDER: add your own story here (a specific PR or team where this happened) -->

Code has tests. CI config has almost nothing like that.

## What I learned from others

I did not start from zero. Two tools shaped my thinking.

**Infracost.** Its homepage says "Shift FinOps Left" and "Integrate FinOps policies and best practices into the workflows engineers use everyday." What I took from it: show the cost where the engineer already is, before the merge. Infracost does this for cloud infrastructure. I wrote more in [Infracost + MiniCI](/blog/infracost-and-minici-full-stack-finops-pull-request-costs/). They are complementary. MiniCI covers the CI side.

**cicdcost.com.** It describes itself as "an independent comparison resource" for CI/CD pricing, with "hidden taxes (flaky tests, wait time, egress)" and a calculator. It is a good place to understand pricing. I wanted the same math to run on my own workflow files, per pull request.

I am not claiming either tool lacks something. I only know what their public pages say.

## What MiniCI does

MiniCI reads your workflow files and your CI run data. It shows the cost and wait-time change of a pull request in a comment, before merge. It is a single Rust binary. It also runs as a GitHub Action.

Here is a real run of `minici breakdown` on this repo's own workflows. It is a static estimate, and the output says so.

![Terminal output of minici breakdown on this repository, listing each workflow job with billed minutes, rate per minute, cost per run and monthly cost](/blog/why-we-built-minici/minici-breakdown.png)

<!-- FOUNDER: add your own story here (what it felt like the first time the number showed up in a PR) -->

## Does it match the bill?

I do not trust a cost tool I cannot check. So I checked mine against vendor data.

- **GitHub Actions:** 30 of 30 comparisons within 1% of billed minutes. Ten public repos, three time windows each. (`results/T25`)
- **GitLab CI:** 30 of 30 comparisons within 1%, the worst at 0.97%. Ten public projects. (`results/T26`)
- **CircleCI:** not there yet. My first comparison used the same Insights data MiniCI reads, so it proved nothing. An independent check against billed minutes found MiniCI 15% to 26% low on most repos. CircleCI bills each job rounded up to whole minutes. Insights does not carry that rounding. This work is in progress. Do not rely on MiniCI for CircleCI dollars yet.

GitHub and GitLab samples are the newest runs, not every run. Caveats are in the result files.

## What it looks like on real repos

For one UTC day (2026-11-22), I compared MiniCI with GitHub's own job data, then scaled to a month at list price. Four repos are within 0.4%. microsoft/vscode is not verified: its window was partial (2 job fetches failed), and the MiniCI figure below is the static estimate from that run. It stays unverified until it is re-run.

| Repo | GitHub, $/mo | MiniCI, $/mo | Difference |
|---|---:|---:|---:|
| microsoft/vscode | 9,347.94 | 2,691.60 (not verified) | -71.21% (not verified) |
| pydantic/pydantic | 257.82 | 257.82 | 0.00% |
| supabase/supabase | 97.92 | 97.92 | 0.00% |
| langchain-ai/langchain | 55.44 | 55.62 | +0.32% |
| ollama/ollama | 35.88 | 35.88 | 0.00% |

Data: `docs/blog/data/benchmark-2026-11-25.csv`. One day, times thirty. A busier or quieter day would move these.

![Bar chart of monthly CI cost for five public repos: vscode $9,348, pydantic $258, supabase $98, langchain $55, ollama $36](/blog/why-we-built-minici/cost-by-repo.svg)

The spread is the point. One repo costs 260 times more than another, and you cannot see that from the YAML.

I also have to correct myself. An earlier post of mine listed much higher figures for some of these repos. They were projections from a model, not measurements. I wrote that up in [We Rechecked Our Own Benchmark](/blog/we-rechecked-our-own-benchmark/).

## Try it free

The free tier covers the CLI, the GitHub Action and the MCP server.

Add this to a workflow:

```yaml
- uses: minici-dev/minici-cost-action@v1
```

Or read the [install page](/install/). Open a pull request that touches a workflow. The cost change shows up as a comment.

If it is wrong for your repo, tell me. That is how I make something people want.
