# minici plugin: What List, Install and Remove Really Do

> **SEO & AI Search Metadata (GEO / AIO Ready)**
> - **Suggested URL Slug:** `/blog/minici-plugin-install-list-remove/`
> - **Meta Title:** `minici plugin list, install and remove, explained`
> - **Meta Description:** `What minici plugin list, install and remove do in the source: no downloads, a remove that only prints a message, and the GA and Beta tiers.`
> - **Target Keywords:** `minici plugin`, `MiniCI plugins`, `CI cost plugin tiers`, `assertion guard pre-commit`

---

**Quick answer:** `minici plugin list` shows the seven modular plugins with their tier, minimum version and whether a binary is found. `minici plugin install` downloads nothing: it checks for the binary and, if the binary is missing, tells you to build it and copy it into place. `minici plugin remove` prints a success message and leaves the binary where it is, so to turn a plugin off you must delete or move its binary.

## A pre-commit hook that says "not found"

Illustrative scenario: a team turns on the assertion guard in a pre-commit hook. A new engineer clones the repository and makes a commit, and the hook fails because the plugin is not found. The message suggests `minici plugin install`. The engineer runs it, expecting a download, and gets an error and no binary.

The message is accurate, but the word "install" sets the wrong expectation. Plugins are separate programs. Someone has to put each binary on each machine by another route, and the team needs to decide which route that is.

## What the subcommands do

`minici plugin` takes one action: `list` (the default when no action is given), `install` or `remove`. The last two take a plugin name. `uninstall` is an alias of `remove`, and `--list` is an alias of `list`. The logic lives in `crates/minici/src/plugins.rs`, in `run_plugin_command`.

- `list` prints a table of the seven known plugins. A found binary shows the version it reports, and a missing one shows "Available."
- `install` checks the name against the registry. If the binary is already found, it prints its path and exits with 0. If not, it prints an error that says nothing is downloaded, tells you to build the plugin and copy its binary to `~/.minici/plugins/bin/`, and exits with 1.
- `remove` accepts any name, prints "Removed plugin ... from active dispatch," and exits with 0. It deletes nothing and records nothing (`plugins.rs`, lines 304 to 312).

## Run it

```bash
minici plugin list
```

Output, with the status glyphs and the install footer removed:

```text
PLUGIN NAME        TIER               MIN VERSION  STATUS
yaml-fixer         GA (Free)          0.3.0        v0.3.0
assertion-guard    GA (Free)          0.3.0        v0.3.0
tia                Beta (Enterprise)  0.3.0        v0.3.0
flaky              Beta (Pro)         0.3.0        v0.3.0
triage             Beta (Community)   0.3.0        v0.3.0
bisector           Beta (Pro)         0.3.0        v0.3.0
hermit             Internal           0.3.0        v0.3.0
```

On the machine used for this article, all seven binaries were found in `~/.local/bin`, so every row shows a version.

`install` and `remove` were not run for this article. Their behavior comes from the source. These are the commands a reader would type:

```bash
minici plugin install assertion-guard
minici plugin remove assertion-guard
```

## How to read the output

| Plugin | Tier, as listed | Primary verb |
| :--- | :--- | :--- |
| yaml-fixer | GA (Free) | `shrink --with-fixer` |
| assertion-guard | GA (Free) | `guard` |
| tia | Beta (Enterprise) | `tia` |
| flaky | Beta (Pro) | `flaky` |
| triage | Beta (Community) | `triage` |
| bisector | Beta (Pro) | `bisector` |
| hermit | Internal | `hermit` |

- **TIER** is the label the registry assigns. Quote it exactly.
- **MIN VERSION** is the minimum that `minici doctor` checks against. `plugin list` shows it, and verb dispatch does not check it. The registry sets 0.3.0 for every plugin.
- **STATUS** shows a version when a binary was found and ran, and "Available" when none was found. A binary whose `--version` call fails also shows 0.3.0 (`plugins.rs`, line 264), so a v0.3.0 row proves that a binary was found, not that it runs.

## When not to use it

- Do not use `install` to set up a laptop. It downloads nothing. Build the plugin or copy its binary, and record where it came from.
- Do not use `remove` to disable a plugin. It prints success and changes nothing. Delete the binary from each folder the lookup checks: `~/.minici/plugins/bin`, `~/.local/bin`, your PATH, and any sibling checkout.
- The lookup checks sibling checkouts before PATH. A built binary at `../NAME/target/release`, relative to the current directory, is found before PATH. Run plugin commands from a trusted folder.
- Check the tier against your plan before you roll a Beta or Enterprise plugin out to the whole team.

## Questions people ask

### Why does install say the plugin is missing when I can see the tool?
The lookup checks `~/.minici/plugins/bin`, `~/.local/bin`, sibling checkouts next to the current directory, and PATH, in that order. A binary somewhere else is invisible to install, list, doctor and the verbs that dispatch to plugins. Run `minici plugin list` from the folder you are working in to see what is found.

### Does `minici plugin remove` uninstall a plugin?
No. It prints "Removed plugin ... from active dispatch," exits with 0, and leaves the binary in place. Delete or move the binary if you want the plugin gone.

### Which plugins are free?
The registry lists two plugins as GA (Free): yaml-fixer and assertion-guard. The other five entries carry Beta or Internal tiers. Quote the tier label from the list rather than paraphrasing it.

## Where to go next
- Repo: https://github.com/minici-dev/minici-cost-action
- Health check: [doctor guide](/blog/minici-doctor-environment-and-plugin-health/)
- Self-update and the binary copy: [self-update guide](/blog/minici-self-update-pricing-and-binary/)
