# MiniCI login: How the License Key Is Saved and Checked

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-login-license-key-for-paid-plans/`
> - **Meta Title:** `minici login: License Key Storage and Checks`
> - **Meta Description:** `What minici login does with a paid plan license key: where it is saved, what gets printed, how it is verified, and how to remove it.`
> - **Target Keywords:** `minici login`, `MiniCI license key`, `MiniCI paid plan`, `CI cost tool credentials`

---

**Quick answer:** `minici login` saves an optional license key for the paid features (`share` and `cloud-sync`) and checks it against the MiniCI Cloud API. The key is stored as plain JSON in `~/.minici/credentials.json`, with file mode 0600 on Unix, and the CLI does not print it back. The local CLI and the MCP server need no login at all. The GitHub Action runs its free checks without a key, and passes one with `--key` only when its cloud-key input is set.

## Why a license key ends up in the wrong place

Picture a platform team that turns on paid cloud sync on one laptop, then a second laptop, then a self-hosted runner. Someone pastes the key into a ticket to save time. This is an illustrative scenario, not a real customer.

Two questions follow. Where does the key live on disk, and will the CLI show it on screen or in logs?

## What login does

`login` saves a key, verifies a saved key, shows the plan, or removes the key. Verification calls `/v1/cloud/me` with the key as a bearer token. On success it prints the plan, repo limit, and retention days. The logic lives in `crates/minici/src/main.rs`, lines 4868 to 4962.

A key can come from three places. A `--key` flag wins. Next comes the `MINICI_KEY` or `MINICI_CLOUD_KEY` environment variable, and last the credentials file (`crates/minici/src/main.rs`, lines 1151 to 1161).

## Where the key is stored and what gets printed

The file is `~/.minici/credentials.json`. It holds the key and the API address as plain JSON (`crates/minici/src/main.rs`, lines 1115 to 1120 and 1163 to 1179). The key is not encrypted. On Unix the CLI sets the mode to 0600 after it writes the file, so on a shared host the file exists briefly with your default umask. Set `umask 077` before you run `login` on a shared machine.

The CLI never prints the key. I did not run `login` for this post, since it sends the key to the network. That claim comes from reading every print statement in the login arm, which show only the file path, the plan, and the verification URL on failure.

The key does show up in two other places. The help text warns that a key typed on the command line may end up in shell history. Verification also passes the key to `curl` as an `Authorization` header argument, so while that request runs, another user on the same host can see it in the process list. A token that starts with a dash is echoed back in the unknown-flag warning, so a mistyped key can leak to the terminal.

## Run it

Help runs without touching the network:

```
minici login --help
```

The option lines from the real output, minus the key and URL placeholders:

```
--status                       Show the saved license status
--logout                       Remove the saved license key
--quiet, -q                    Suppress banners
```

The key goes in as `--key` or as a bare argument.

On a developer machine, load the key from your secret store into the environment, then save it once:

```
minici login --key "$MINICI_KEY"
minici login --status
minici login --logout
```

`--status` and a key passed to `login` both end in a network check. On CI, skip `login`. A `MINICI_KEY` secret is enough for `share` and `cloud-sync`, because the environment variable is read first.

## How to read the output

I did not run the save or verify steps, so these lines are the strings the code prints.

| Output | What it means |
| :--- | :--- |
| Saved MiniCI Cloud credentials, followed by the file path | The key was written before it was checked. |
| Verified MiniCI Cloud Plan, with plan, repo limit, retention days | The API answered without an HTTP error. If the body has no plan field, the CLI shows `starter`, 3 repos, and 30 days anyway. |
| Could not verify the key, then exit code 1 | The key stays on disk. Run `--logout` to remove it. |
| Text saying the local CLI, MCP, and GitHub Action are free with no login, then a checkout link | No key is saved. |
| Removed saved MiniCI Cloud key | Printed even when no file existed, because the delete error is ignored. |

## When not to use it

- Do not pass the key on the command line on a shared machine. Use the environment variable.
- A key that fails verification is still saved. The next `share` or `cloud-sync` run uses it.
- Verification needs the network. Offline, `login` fails and the key stays on disk.
- The help lists prices as "Starter $1, Pro $10, Team Flex," which may change. Check the checkout page before you budget.

## Questions people ask

### Where does minici login store the license key?

It writes the key as plain JSON to `~/.minici/credentials.json`, mode 0600 on Unix. If `MINICI_KEY` is set, it wins over the file. Treat the file like any other credential.

### Does minici login print my license key?

No. The messages show the file path, the plan, and the API address. The key can still appear in shell history and, briefly, in the process list.

### Should a CI runner run minici login?

Usually no. Store the key as a secret and expose it as `MINICI_KEY`. Running `login` on a runner writes a file and adds a network check to every job.

## Where to go next

- Repo: https://github.com/minici-dev/minici-cost-action
- [Share an unlisted FinOps report link](/blog/minici-share-unlisted-finops-report-links/)
- [Cloud sync, trend ledger, and the policy gate](/blog/minici-cloud-sync-trend-ledger-and-policy-gate/)
