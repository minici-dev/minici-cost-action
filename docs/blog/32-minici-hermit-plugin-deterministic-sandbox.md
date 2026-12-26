# hermit Plugin: Deterministic Sandbox

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-hermit-plugin-deterministic-sandbox/`
> - **Meta Title:** `hermit plugin: deterministic sandbox draft`
> - **Meta Description:** `Draft for the MiniCI hermit plugin, Internal tier. Covers the plugin name, tier, and one-line description only.`
> - **Target Keywords:** `deterministic CI sandbox`, `repeatable CI test runs`, `minici hermit`, `hermetic test runs`

---

Draft, internal tier: do not publish until the owner approves.

**Quick answer:** The hermit plugin is a MiniCI plugin in the Internal tier. Its one-line description is "Deterministic sandbox & multi-arch eBPF syscall interposer," and `minici plugin list` shows it as `hermit` in the Internal tier. This draft says only that much.

## Why repeatable runs matter

A deterministic run gives the same result every time for the same inputs. When a CI run is not deterministic, the same commit can pass one time and fail the next. Engineers then rerun the job, pay for the rerun, and learn little about the code. The flaky-test post in this series covers that pattern in more depth.

A plugin that claims determinism has to earn the claim. Readers should ask what it controls, what it cannot control, and how they would check. This draft does not answer those questions, because the plugin's internals are out of scope here.

## What the plugin is

The name in the plugin registry is `hermit`, and its binary name is `minici-hermit`. Its tier is Internal. The registry gives one description, and this draft uses that description word for word:

> Deterministic sandbox & multi-arch eBPF syscall interposer

The description names a sandbox, a multi-architecture build, and an eBPF syscall interposer. This draft does not explain those terms, and it makes no claim about how the plugin works or how well it works.

## What this draft leaves out

- How the plugin's commands behave, and what their output looks like.
- How it interacts with the kernel, eBPF, or the test runner.
- Measurements of any kind, including speed, memory, or repeatability.
- Comparisons with other sandboxes or CI runners.
- Installation steps and supported platforms.

Each of these needs a separate review and the owner's approval before it goes into a public post.

## Questions people ask

### What is the hermit plugin?

It is a MiniCI plugin in the Internal tier, listed as `hermit`. Its one-line description comes from the plugin registry: a deterministic sandbox and a multi-arch eBPF syscall interposer.

### Can customers use it?

This draft does not say. The tier is Internal, and this post is held until the owner approves publication. Check the tier in `minici plugin list` before you make any claim about availability.

### Does this post show that the plugin reduces flaky tests?

No. The draft makes no claim about flaky tests or any other outcome. The flaky-test post in this series covers the causes of flakes, separately from this plugin.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- /blog/minici-flaky-plugin-flaky-test-detection/ covers flaky tests and how to find them.
