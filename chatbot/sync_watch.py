#!/usr/bin/env python3
"""Watch minici.dev for new or changed blog posts and docs, and rebuild the chatbot knowledge base.

Runs every 30 minutes under launchd (see autostart/). It fingerprints the fetched site
text and rebuilds only when the fingerprint changes.

  python3 sync_watch.py              # check, rebuild if something changed
  python3 sync_watch.py --dry-run    # report changes only, never touch Dify
  python3 sync_watch.py --force      # rebuild even if nothing changed

Safety checks before any rebuild:
  - Free disk must be at least KB_MIN_FREE_GB (default 3). Weaviate goes read-only when full.
  - The file count must not drop by more than half versus the last successful build,
    which protects against a broken site serving a short page list.
  - Only one run at a time (lock file).
"""
import argparse
import fcntl
import hashlib
import json
import logging
import os
import shutil
import sys
import time
from pathlib import Path

import kb_sync

HERE = Path(__file__).resolve().parent
STATE_DIR = HERE / "state"
LOG_DIR = HERE / "logs"
STATE_FILE = STATE_DIR / "last_sync.json"
LOCK_FILE = STATE_DIR / "sync_watch.lock"
MIN_FREE_GB = float(os.environ.get("KB_MIN_FREE_GB", "3"))
MAX_DROP_RATIO = 0.5

log = logging.getLogger("sync_watch")


def fingerprint(files):
    h = hashlib.sha256()
    for name in sorted(files):
        h.update(name.encode() + b"\0" + files[name].encode() + b"\0")
    return h.hexdigest()


def load_state(path):
    if path.exists():
        return json.loads(path.read_text())
    return {}


def save_state(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, indent=2))
    tmp.replace(path)  # atomic on the same filesystem


def run_once(collect, rebuild, state_path, min_free_bytes, free_fn,
             dry_run=False, force=False):
    """Return one of: unchanged, dry-run, rebuilt, low-disk, suspicious, failed."""
    files = collect()
    fp = fingerprint(files)
    state = load_state(state_path)
    previous = set(state.get("files", []))

    if state.get("fingerprint") == fp and not force:
        log.info("No change: %d files (fingerprint %s).", len(files), fp[:12])
        return "unchanged"

    added = sorted(set(files) - previous)
    removed = sorted(previous - set(files))
    log.info("Change detected: %d new, %d removed, %d total.", len(added), len(removed), len(files))
    for name in added:
        log.info("  new: %s", name)
    for name in removed:
        log.info("  removed: %s", name)

    if dry_run:
        return "dry-run"

    if previous and len(files) < len(previous) * MAX_DROP_RATIO:
        log.error("Refusing to rebuild: file count fell from %d to %d. The site may be broken. "
                  "Check minici.dev, then run again with --force.", len(previous), len(files))
        return "suspicious"

    free = free_fn(state_path.parent)
    if free < min_free_bytes:
        log.error("Skipping rebuild: %.1f GB free, need %.1f GB. Will retry on the next run.",
                  free / 1e9, min_free_bytes / 1e9)
        return "low-disk"

    try:
        rebuild(files)
    except Exception as exc:  # keep the previous state so the next run retries
        log.error("Rebuild failed, the previous knowledge base is still live: %s", exc)
        return "failed"

    save_state(state_path, {
        "fingerprint": fp,
        "files": sorted(files),
        "synced_at": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
    })
    log.info("Knowledge base rebuilt with %d files.", len(files))
    return "rebuilt"


def configure_logging():
    LOG_DIR.mkdir(exist_ok=True)
    fmt = "%(asctime)s %(levelname)s %(message)s"
    logging.basicConfig(level=logging.INFO, format=fmt,
                        handlers=[logging.FileHandler(LOG_DIR / "sync_watch.log"),
                                  logging.StreamHandler(sys.stdout)])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()

    configure_logging()
    kb_sync.load_env_file()
    STATE_DIR.mkdir(exist_ok=True)

    lock = open(LOCK_FILE, "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        log.info("Another sync is running. Exiting.")
        return 0

    try:
        def rebuild(files):
            email = os.environ.get("DIFY_ADMIN_EMAIL")
            password = os.environ.get("DIFY_ADMIN_PASSWORD")
            if not email or not password:
                raise RuntimeError("DIFY_ADMIN_EMAIL / DIFY_ADMIN_PASSWORD are not set in chatbot/.env.local")
            dify = kb_sync.Dify(os.environ.get("DIFY_URL", "http://localhost"), email, password)
            kb_sync.apply(dify, files, os.environ.get("DIFY_APP_ID"))

        try:
            result = run_once(kb_sync.collect_site_files, rebuild, STATE_FILE,
                              min_free_bytes=MIN_FREE_GB * 1e9,
                              free_fn=lambda p: shutil.disk_usage(p).free,
                              dry_run=args.dry_run, force=args.force)
        except Exception as exc:
            log.error("Sync run failed: %s", exc)
            return 1
        log.info("Result: %s", result)
        return 1 if result in ("failed", "low-disk", "suspicious") else 0
    finally:
        fcntl.flock(lock, fcntl.LOCK_UN)
        lock.close()


if __name__ == "__main__":
    sys.exit(main())
