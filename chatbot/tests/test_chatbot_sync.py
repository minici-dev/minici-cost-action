"""Offline tests for kb_sync and sync_watch. No network, no Dify.

Run: python3 -m unittest discover -s chatbot/tests -t chatbot/tests
"""
import json
import logging
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(HERE))

import kb_sync  # noqa: E402
import sync_watch  # noqa: E402

logging.disable(logging.CRITICAL)


class FakeSite:
    def __init__(self, pages):
        self.pages = pages

    def __call__(self, url):
        if url not in self.pages:
            raise OSError(f"404 for {url}")
        return self.pages[url]


SITEMAP = ('<urlset><url><loc>https://minici.dev/blog/post-a/</loc></url>'
           '<url><loc>https://minici.dev/blog/post-b/</loc></url></urlset>')
INDEX = ('<a href="/blog/">Blog</a>'
         '<a href="/blog/post-a/">A</a>'
         '<a href="/blog/post-c/">C only on index</a>'
         '<a href="/blog/static/app.css">not a post</a>')


class BlogUrlTests(unittest.TestCase):
    def test_union_of_sitemap_and_index(self):
        site = FakeSite({"https://minici.dev/sitemap.xml": SITEMAP,
                         "https://minici.dev/blog/": INDEX})
        with mock.patch.object(kb_sync, "fetch", site):
            urls = kb_sync.blog_urls()
        self.assertEqual(urls, ["https://minici.dev/blog/post-a/",
                                "https://minici.dev/blog/post-b/",
                                "https://minici.dev/blog/post-c/"])

    def test_fetch_error_propagates(self):
        # A failed page fetch must not produce a partial knowledge base.
        site = FakeSite({"https://minici.dev/llms.txt": "x",
                         "https://minici.dev/sitemap.xml": SITEMAP,
                         "https://minici.dev/blog/": INDEX})
        with mock.patch.object(kb_sync, "fetch", site):
            with self.assertRaises(OSError):
                kb_sync.collect_site_files()


class FakeDify:
    """Records calls in order. Retrieval and indexing outcomes are configurable."""

    def __init__(self, retrieval_ok=True):
        self.calls = []
        self.retrieval_ok = retrieval_ok
        self.app_cfg = {"model_config": {"dataset_configs": {}}}

    def call(self, method, path, body=None):
        self.calls.append((method, path))
        if method == "GET" and path.startswith("/console/api/datasets?"):
            return {"data": [{"id": "old-1", "name": "minici-site-1000"}]}
        if method == "POST" and path == "/console/api/datasets":
            return {"id": "new-1"}
        if path.endswith("/documents?page=1&limit=100"):
            return {"data": [{"indexing_status": "completed"}] * self._n}
        if path.endswith("/hit-testing"):
            return {"records": [{"segment": {}}] if self.retrieval_ok else []}
        if method == "GET" and path.startswith("/console/api/apps/"):
            return self.app_cfg
        return {}

    def upload(self, path):
        self.calls.append(("UPLOAD", path.name))
        return path.name

    _n = 0


class ApplyOrderTests(unittest.TestCase):
    def _run(self, retrieval_ok):
        dify = FakeDify(retrieval_ok=retrieval_ok)
        files = {"00-llms.md": "a" * 30, "blog-post-a.txt": "b" * 30}
        dify._n = len(files)
        with mock.patch.object(kb_sync, "POLL_S", 0), mock.patch("builtins.print"):
            if retrieval_ok:
                kb_sync.apply(dify, files, app_id="app-1")
            else:
                with self.assertRaises(RuntimeError):
                    kb_sync.apply(dify, files, app_id="app-1")
        return dify.calls

    def test_old_dataset_deleted_only_after_app_switched(self):
        calls = self._run(retrieval_ok=True)
        switch = calls.index(("POST", "/console/api/apps/app-1/model-config"))
        delete_old = calls.index(("DELETE", "/console/api/datasets/old-1"))
        self.assertLess(switch, delete_old)

    def test_failed_retrieval_keeps_old_and_removes_new(self):
        calls = self._run(retrieval_ok=False)
        self.assertNotIn(("DELETE", "/console/api/datasets/old-1"), calls)
        self.assertIn(("DELETE", "/console/api/datasets/new-1"), calls)
        self.assertNotIn(("POST", "/console/api/apps/app-1/model-config"), calls)


class WatchTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp()
        self.state = Path(self.tmp) / "last_sync.json"
        self.rebuilt = []

    def rebuild(self, files):
        self.rebuilt.append(sorted(files))

    def run_watch(self, files, free=10e9, **kw):
        return sync_watch.run_once(lambda: dict(files), self.rebuild, self.state,
                                   min_free_bytes=3e9, free_fn=lambda p: free, **kw)

    def test_first_run_rebuilds_then_unchanged(self):
        f = {"00-llms.md": "llms", "blog-a.txt": "a"}
        self.assertEqual(self.run_watch(f), "rebuilt")
        self.assertEqual(self.run_watch(f), "unchanged")
        self.assertEqual(len(self.rebuilt), 1)

    def test_changed_post_triggers_rebuild(self):
        f = {"00-llms.md": "llms", "blog-a.txt": "a"}
        self.run_watch(f)
        f2 = dict(f, **{"blog-new.txt": "new post"})
        self.assertEqual(self.run_watch(f2), "rebuilt")
        self.assertEqual(len(self.rebuilt), 2)

    def test_dry_run_never_rebuilds(self):
        self.assertEqual(self.run_watch({"a": "1"}, dry_run=True), "dry-run")
        self.assertEqual(self.rebuilt, [])
        self.assertFalse(self.state.exists())

    def test_low_disk_skips_and_keeps_state(self):
        self.assertEqual(self.run_watch({"a": "1"}, free=1e9), "low-disk")
        self.assertEqual(self.rebuilt, [])
        self.assertFalse(self.state.exists())

    def test_rebuild_failure_keeps_state_so_next_run_retries(self):
        def boom(files):
            raise RuntimeError("Dify down")
        result = sync_watch.run_once(lambda: {"a": "1"}, boom, self.state,
                                     min_free_bytes=3e9, free_fn=lambda p: 10e9)
        self.assertEqual(result, "failed")
        self.assertFalse(self.state.exists())

    def test_suspicious_drop_is_refused(self):
        big = {f"blog-{i}.txt": "x" for i in range(10)}
        self.run_watch(big)
        small = {"blog-0.txt": "x", "blog-1.txt": "x"}
        self.assertEqual(self.run_watch(small), "suspicious")
        self.assertEqual(len(self.rebuilt), 1)

    def test_fingerprint_is_stable_and_sensitive(self):
        a = {"x": "1", "y": "2"}
        self.assertEqual(sync_watch.fingerprint(a), sync_watch.fingerprint(dict(reversed(list(a.items())))))
        self.assertNotEqual(sync_watch.fingerprint(a), sync_watch.fingerprint({"x": "1", "y": "3"}))


if __name__ == "__main__":
    unittest.main()
