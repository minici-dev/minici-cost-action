#!/usr/bin/env python3
"""Rebuild the MiniCI website knowledge base in Dify from the live site.

Fetches llms.txt, the sitemap and the blog posts from minici.dev, creates a new
knowledge base, uploads the files, and points the chat app at it. Re-run after
any site or blog change. Old knowledge bases with the same name are removed.

Usage:
  python3 kb_sync.py            # dry run: fetch and list what would be uploaded
  python3 kb_sync.py --apply    # build the knowledge base in Dify

Reads DIFY_URL (default http://localhost), DIFY_ADMIN_EMAIL, DIFY_ADMIN_PASSWORD,
and DIFY_APP_ID (optional, defaults to the first chat app) from the environment
or from chatbot/.env.local. Nothing is sent outside the local Dify instance except
the site fetches.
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
DATASET_NAME = "minici-site"
HERE = Path(__file__).resolve().parent


def load_env_file():
    env_file = HERE / ".env.local"
    if env_file.exists():
        for line in env_file.read_text().splitlines():
            if "=" in line and not line.lstrip().startswith("#"):
                k, v = line.split("=", 1)
                os.environ.setdefault(k.strip(), v.strip())


def fetch(url):
    # Cloudflare rejects the default Python User-Agent with 403.
    req = urllib.request.Request(url, headers={"User-Agent": "minici-kb-sync/1.0"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return r.read().decode("utf-8", errors="replace")


def html_to_text(page):
    page = re.sub(r"(?is)<(script|style|nav|footer)[^>]*>.*?</\1>", "", page)
    text = html.unescape(re.sub(r"(?s)<[^>]+>", "\n", page))
    return "\n".join(l.strip() for l in text.splitlines() if len(l.strip()) > 25)


def collect_site_files():
    files = {"00-llms.md": fetch(f"{SITE}/llms.txt")}
    sitemap = fetch(f"{SITE}/sitemap.xml")
    urls = re.findall(r"<loc>(https://minici\.dev/blog/[^<]+)</loc>", sitemap)
    for url in urls:
        slug = url.rstrip("/").split("/blog/")[-1]
        files[f"blog-{slug}.txt"] = html_to_text(fetch(url))
    return files


class Dify:
    def __init__(self, base, email, password):
        self.base = base.rstrip("/")
        self.jar = Path(tempfile.gettempdir()) / f"dify-kb-{os.getpid()}.cookies"
        pw = base64.b64encode(password.encode()).decode()
        self._curl(["-X", "POST", f"{self.base}/console/api/login",
                    "-H", "Content-Type: application/json",
                    "--data-binary", json.dumps({"email": email, "password": pw, "remember_me": True})])
        self.csrf = self._csrf()

    def _csrf(self):
        for line in self.jar.read_text().splitlines():
            if "csrf_token" in line:
                return line.split()[-1]
        raise SystemExit("Login failed: check DIFY_ADMIN_EMAIL and DIFY_ADMIN_PASSWORD.")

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


def apply(dify, files, app_id):
    # Dify rejects duplicate dataset names, so each rebuild gets a unique name.
    old = [d for d in dify.call("GET", "/console/api/datasets?page=1&limit=100").get("data", [])
           if d.get("name", "").startswith(DATASET_NAME)]
    name = f"{DATASET_NAME}-{int(time.time())}"
    ds = dify.call("POST", "/console/api/datasets", {
        "name": name, "description": "minici.dev llms.txt, sitemap and blog",
        "indexing_technique": "high_quality", "permission": "only_me"})
    if "id" not in ds:
        sys.exit(f"Could not create the knowledge base: {ds}")
    ds_id = ds["id"]

    with tempfile.TemporaryDirectory() as tmp:
        ids = []
        for name, text in files.items():
            p = Path(tmp) / name
            p.write_text(text, encoding="utf-8")
            ids.append(dify.upload(p))

    dify.call("POST", f"/console/api/datasets/{ds_id}/documents", {
        "indexing_technique": "high_quality", "doc_form": "text_model", "doc_language": "English",
        "data_source": {"type": "upload_file", "info_list": {
            "data_source_type": "upload_file", "file_info_list": {"file_ids": ids}}},
        "process_rule": {"mode": "automatic"}})

    if app_id:
        app = dify.call("GET", f"/console/api/apps/{app_id}")
        cfg = app["model_config"]
        cfg["dataset_configs"] = {"retrieval_model": "multiple", "top_k": 4,
                                  "score_threshold_enabled": False, "reranking_enable": False,
                                  "datasets": {"datasets": [{"dataset": {"id": ds_id, "enabled": True}}]}}
        dify.call("POST", f"/console/api/apps/{app_id}/model-config", cfg)

    for d in old:
        dify.call("DELETE", f"/console/api/datasets/{d['id']}")
    print(f"Knowledge base '{DATASET_NAME}' rebuilt with {len(files)} files: {ds_id}")
    print("Indexing runs in the background. Check that search returns results before going live.")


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
