# TASK-025 acceptance (launch-pack requires --out)
1. `minici launch-pack` with no --out exits 2, prints the refusal, and writes nothing (checked in an empty dir: 0 files).
2. `minici launch-pack --out <scratch-dir>` writes F3_RECEIPT_LAUNCH_PROFILES.md only under that dir.
3. launch_packs/ is in .gitignore.
4. The old ~/personal/minici-cost-action/launch_packs does not exist on this Mac, so nothing was deleted.
5. cargo test passes.
