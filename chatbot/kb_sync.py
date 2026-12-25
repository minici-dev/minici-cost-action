#!/usr/bin/env python3
"""Rebuild the MiniCI website knowledge base in Dify from the live site.

Fetches llms.txt, every blog post listed in the sitemap or on the blog index, and
builds a new knowledge base. The chat app is switched to the new knowledge base only
after indexing finishes and a retrieval check passes. Old knowledge bases are deleted
last. If any step fails, the old knowledge base keeps serving and the new one is removed.

Usage:
  python3 kb_sync.py            # dry run: fetch and list what would be uploaded
  python3 kb_sync.py --apply    # build the knowledge base in Dify

Reads DIFY_URL (default http://localhost), DIFY_ADMIN_EMAIL, DIFY_ADMIN_PASSWORD and
DIFY_APP_ID from the environment or from chatbot/.env.local. Only the site fetches
leave this machine.
"""
import argparse
import base64
import html
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

SITE = "https://minici.dev"
DATASET_PREFIX = "minici-site"
HERE = Path(__file__).resolve().parent
INDEX_TIMEOUT_S = 1800
POLL_S = 10
VERIFY_QUERIES = ["how do I install minici", "MiniCI pricing plans"]
BLOG_SLUG = re.compile(r"^/blog/[a-z0-9][a-z0-9-]*/?$")


def load_env_file():
    env_file = HERE / ".env.local"
    if env_file.exists():
        for line in env_file.read_text().splitlines():
            if "=" in line and not line.lstrip().startswith("#"):
                k, v = line.split("=", 1)
                os.environ.setdefault(k.strip(), v.strip())


def fetch(url):
    # curl, not urllib: urllib stalls for ~30 s per request on hosts where the IPv6 route is
    # blackholed. curl falls back to IPv4 at once. --fail turns HTTP errors into failures,
    # so a 404 or 403 never lands in the knowledge base as page text.
    out = subprocess.run(["curl", "-sS", "--fail", "-m", "30", "--retry", "2", "--retry-delay", "2",
                          "-A", "minici-kb-sync/1.0", url], capture_output=True)
    if out.returncode != 0:
        raise OSError(f"fetch failed for {url}: {out.stderr.decode(errors='replace').strip()}")
    return out.stdout.decode("utf-8", errors="replace")


def html_to_text(page):
    page = re.sub(r"(?is)<(script|style|nav|footer)[^>]*>.*?</\1>", "", page)
    text = html.unescape(re.sub(r"(?s)<[^>]+>", "\n", page))
    return "\n".join(l.strip() for l in text.splitlines() if len(l.strip()) > 25)


def blog_urls():
    """Union of sitemap and blog-index links, so a post missing from either list is still picked up."""
    urls = set()
    for loc in re.findall(r"<loc>(https://minici\.dev/blog/[^<]+)</loc>", fetch(f"{SITE}/sitemap.xml")):
        urls.add(loc.rstrip("/") + "/")
    for href in re.findall(r'href="([^"#?]+)"', fetch(f"{SITE}/blog/")):
        if BLOG_SLUG.match(href):
            urls.add(f"{SITE}{href.rstrip('/')}/")
    return sorted(urls)


def collect_site_files():
    # Any fetch error raises, so a partial download never replaces a full knowledge base.
    files = {"00-llms.md": fetch(f"{SITE}/llms.txt")}
    for url in blog_urls():
        slug = url.rstrip("/").split("/blog/")[-1]
        files[f"blog-{slug}.txt"] = html_to_text(fetch(url))
    return files


class Dify:
    def __init__(self, base, email, password):
        self.base = base.rstrip("/")
        state = HERE / "state"
        state.mkdir(exist_ok=True)
        self.jar = state / "dify.cookies"
        pw = base64.b64encode(password.encode()).decode()
        self._curl(["-X", "POST", f"{self.base}/console/api/login",
                    "-H", "Content-Type: application/json",
                    "--data-binary", json.dumps({"email": email, "password": pw, "remember_me": True})])
        self.csrf = self._csrf()

    def _csrf(self):
        for line in self.jar.read_text().splitlines():
            if "csrf_token" in line:
                return line.split()[-1]
        # RuntimeError, not SystemExit: the watcher catches it, logs it, and keeps the old knowledge base.
        raise RuntimeError("Dify login failed. Check DIFY_ADMIN_EMAIL / DIFY_ADMIN_PASSWORD, and that Dify is up.")

    def _curl(self, args, data=None, csrf=None):
        cmd = ["curl", "-s", "-c", str(self.jar), "-b", str(self.jar)] + args
        if csrf:
            cmd += ["-H", f"X-CSRF-Token: {csrf}"]
        out = subprocess.run(cmd, input=data, capture_output=True).stdout.decode()
        return json.loads(out) if out.strip().startswith(("{", "[")) else out

    def call(self, method, path, body=None):
        args = ["-X", method, f"{self.base}{path}"]
        if body is not None:
            args += ["-H", "Content-Type: application/json", "--data-binary", "@-"]
            return self._curl(args, data=json.dumps(body).encode(), csrf=self.csrf)
        return self._curl(args, csrf=self.csrf)

    def upload(self, path):
        return self._curl(["-X", "POST", f"{self.base}/console/api/files/upload",
                           "-F", f"file=@{path}"], csrf=self.csrf)["id"]


def wait_for_indexing(dify, ds_id, expected):
    deadline = time.time() + INDEX_TIMEOUT_S
    while time.time() < deadline:
        docs = dify.call("GET", f"/console/api/datasets/{ds_id}/documents?page=1&limit=100").get("data", [])
        statuses = [d.get("indexing_status") for d in docs]
        if "error" in statuses:
            raise RuntimeError(f"Indexing failed for some documents: {statuses.count('error')} error(s)")
        if len(docs) == expected and all(s == "completed" for s in statuses):
            return
        time.sleep(POLL_S)
    raise RuntimeError("Indexing did not finish within the timeout.")


def verify_retrieval(dify, ds_id):
    # 'completed' alone is not proof: a read-only vector store marks documents complete with no vectors.
    for q in VERIFY_QUERIES:
        res = dify.call("POST", f"/console/api/datasets/{ds_id}/hit-testing", {
            "query": q, "retrieval_model": {"search_method": "semantic_search", "reranking_enable": False,
                                            "top_k": 3, "score_threshold_enabled": False}})
        if not res.get("records"):
            raise RuntimeError(f"Retrieval check returned nothing for {q!r}. Old knowledge base kept.")


def apply(dify, files, app_id):
    existing = [d for d in dify.call("GET", "/console/api/datasets?page=1&limit=100").get("data", [])
                if d.get("name", "").startswith(DATASET_PREFIX)]
    name = f"{DATASET_PREFIX}-{int(time.time())}"  # Dify rejects duplicate names
    ds = dify.call("POST", "/console/api/datasets", {
        "name": name, "description": "minici.dev llms.txt and blog",
        "indexing_technique": "high_quality", "permission": "only_me"})
    if "id" not in ds:
        raise RuntimeError(f"Could not create the knowledge base: {ds}")
    ds_id = ds["id"]

    try:
        with tempfile.TemporaryDirectory() as tmp:
            ids = []
            for fname, text in files.items():
                p = Path(tmp) / fname
                p.write_text(text, encoding="utf-8")
                ids.append(dify.upload(p))
        dify.call("POST", f"/console/api/datasets/{ds_id}/documents", {
            "indexing_technique": "high_quality", "doc_form": "text_model", "doc_language": "English",
            "data_source": {"type": "upload_file", "info_list": {
                "data_source_type": "upload_file", "file_info_list": {"file_ids": ids}}},
            "process_rule": {"mode": "automatic"}})
        wait_for_indexing(dify, ds_id, expected=len(files))
        verify_retrieval(dify, ds_id)
    except Exception:
        dify.call("DELETE", f"/console/api/datasets/{ds_id}")  # remove the failed build; old one still serves
        raise

    if not app_id:
        print("No DIFY_APP_ID set: new knowledge base is ready, but the app was not switched and old ones were kept.")
        return ds_id

    app = dify.call("GET", f"/console/api/apps/{app_id}")
    cfg = app["model_config"]
    cfg["dataset_configs"] = {"retrieval_model": "multiple", "top_k": 4,
                              "score_threshold_enabled": False, "reranking_enable": False,
                              "datasets": {"datasets": [{"dataset": {"id": ds_id, "enabled": True}}]}}
    dify.call("POST", f"/console/api/apps/{app_id}/model-config", cfg)

    # Delete old knowledge bases only after the app points at the new one.
    for d in existing:
        dify.call("DELETE", f"/console/api/datasets/{d['id']}")
    print(f"Knowledge base '{name}' is live with {len(files)} files ({ds_id}); removed {len(existing)} old one(s).")
    return ds_id


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--apply", action="store_true", help="build the knowledge base in Dify")
    args = ap.parse_args()
    load_env_file()

    files = collect_site_files()
    print(f"Fetched {len(files)} files from {SITE}:")
    for name in files:
        print(f"  {name} ({len(files[name])} chars)")
    if not args.apply:
        print("Dry run. Re-run with --apply to build the knowledge base.")
        return

    email = os.environ.get("DIFY_ADMIN_EMAIL")
    password = os.environ.get("DIFY_ADMIN_PASSWORD")
    if not email or not password:
        sys.exit("Set DIFY_ADMIN_EMAIL and DIFY_ADMIN_PASSWORD (see chatbot/.env.example).")
    dify = Dify(os.environ.get("DIFY_URL", "http://localhost"), email, password)
    apply(dify, files, os.environ.get("DIFY_APP_ID"))


if __name__ == "__main__":
    main()
