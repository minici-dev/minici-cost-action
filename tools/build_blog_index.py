#!/usr/bin/env python3
"""
Rebuilds the paginated blog hub from the post folders under web/blog/.

  web/blog/index.html            page 1
  web/blog/page/<n>/index.html   pages 2..N
  web/sitemap.xml                blog entries replaced, other URLs kept

Each post is read from its own index.html (title, meta description, the pill
inside <article>, and datePublished from JSON-LD). Posts are sorted newest first.
"""
from __future__ import annotations

import html
import json
import re
import sys
from datetime import date
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
WEB = REPO_ROOT / "web"
BLOG = WEB / "blog"
PAGE_SIZE = 10
ORIGIN = "https://minici.dev"
TODAY = date.today().isoformat()

INTRO = (
    "Practical guides and measured benchmarks for cutting CI/CD spend: GitHub Actions cost "
    "breakdowns, pull request cost diffs, runner comparisons, live run telemetry, and "
    "integrations with GitHub, Slack and Linear."
)

CSS = """
:root { --bg: #07090e; --card: #0d121b; --card-alt: #121926; --border: #1e293b; --text: #f8fafc; --muted: #94a3b8; --emerald: #10b981; --sky: #38bdf8; --mono: "JetBrains Mono", Menlo, Consolas, monospace; --sans: -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", Roboto, sans-serif; }
* { box-sizing: border-box; margin: 0; padding: 0; }
body { background: var(--bg); color: var(--text); font-family: var(--sans); line-height: 1.68; -webkit-font-smoothing: antialiased; }
.container { max-width: 920px; margin: 0 auto; padding: 0 24px; }
header { position: sticky; top: 0; z-index: 50; background: rgba(7,9,14,0.9); backdrop-filter: blur(12px); border-bottom: 1px solid var(--border); }
.nav { display: flex; justify-content: space-between; align-items: center; height: 60px; max-width: 1080px; margin: 0 auto; padding: 0 24px; }
.brand { display: flex; align-items: center; gap: 10px; font-weight: 700; color: var(--text); text-decoration: none; }
.pill { display: inline-block; font-size: 0.75rem; font-family: var(--mono); color: var(--emerald); background: rgba(16,185,129,0.12); border: 1px solid rgba(16,185,129,0.3); padding: 3px 10px; border-radius: 999px; }
.links a { color: var(--muted); text-decoration: none; margin-left: 18px; font-size: 0.9rem; }
.links a:hover { color: var(--text); }
article { padding: 48px 0 32px; }
h1 { font-size: 2.1rem; line-height: 1.22; letter-spacing: -0.025em; margin: 14px 0 18px; }
p { margin-bottom: 16px; color: #cbd5e1; }
a { color: var(--sky); text-decoration: none; }
a:hover { text-decoration: underline; }
.card-post { background: var(--card); border: 1px solid var(--border); border-radius: 12px; padding: 24px; margin-bottom: 20px; display: block; text-decoration: none; transition: border-color 0.15s; }
.card-post:hover { border-color: var(--emerald); text-decoration: none; }
.card-post h2 { margin: 10px 0 8px; font-size: 1.32rem; color: var(--text); line-height: 1.3; }
.card-post p { margin: 0; color: var(--muted); font-size: 0.94rem; }
.pager { display: flex; justify-content: center; align-items: center; gap: 8px; flex-wrap: wrap; margin: 28px 0 8px; }
.pager a, .pager span { font-family: var(--mono); font-size: 0.86rem; padding: 6px 12px; border: 1px solid var(--border); border-radius: 8px; color: var(--muted); }
.pager a:hover { border-color: var(--emerald); color: var(--text); text-decoration: none; }
.pager .current { background: var(--card-alt); color: var(--text); border-color: var(--emerald); }
.pager .disabled { opacity: 0.4; }
footer { border-top: 1px solid var(--border); padding: 32px 0; font-size: 0.84rem; color: var(--muted); display: flex; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
footer a { color: var(--muted); }
"""


def text_of(fragment: str) -> str:
    return html.unescape(re.sub(r"<[^>]+>", "", fragment)).strip()


def read_post(folder: Path) -> dict | None:
    index = folder / "index.html"
    if not index.exists():
        return None
    src = index.read_text(encoding="utf-8")
    slug = folder.name

    h1 = re.search(r"<h1[^>]*>(.*?)</h1>", src, re.S)
    title = text_of(h1.group(1)) if h1 else slug.replace("-", " ").title()

    desc_m = re.search(r'<meta name="description" content="([^"]*)"', src)
    desc = html.unescape(desc_m.group(1)).strip() if desc_m else ""

    article_start = src.find("<article")
    pill_m = re.search(r'<span class="pill">(.*?)</span>', src[article_start:], re.S) if article_start >= 0 else None
    tag = text_of(pill_m.group(1)) if pill_m else ""

    published = ""
    ld_m = re.search(r'"datePublished":\s*"(\d{4}-\d{2}-\d{2})"', src)
    if ld_m:
        published = ld_m.group(1)
    else:
        published = date.fromtimestamp(index.stat().st_mtime).isoformat()

    return {"slug": slug, "title": title, "desc": desc, "tag": tag, "published": published}


def card(p: dict) -> str:
    tag = f'<span class="pill">{html.escape(p["tag"])}</span>' if p["tag"] else ""
    return (
        f'<a class="card-post" href="/blog/{p["slug"]}/">\n'
        f"  {tag}\n"
        f"  <h2>{html.escape(p['title'])}</h2>\n"
        f"  <p>{html.escape(p['desc'])}</p>\n"
        f"</a>"
    )


def page_url(n: int) -> str:
    return "/blog/" if n == 1 else f"/blog/page/{n}/"


def pager(n: int, pages: int) -> str:
    parts = []
    if n > 1:
        parts.append(f'<a href="{page_url(n - 1)}" rel="prev">← Newer</a>')
    else:
        parts.append('<span class="disabled">← Newer</span>')
    for i in range(1, pages + 1):
        if i == n:
            parts.append(f'<span class="current">{i}</span>')
        else:
            parts.append(f'<a href="{page_url(i)}">{i}</a>')
    if n < pages:
        parts.append(f'<a href="{page_url(n + 1)}" rel="next">Older →</a>')
    else:
        parts.append('<span class="disabled">Older →</span>')
    return '<nav class="pager" aria-label="Blog pages">' + "".join(parts) + "</nav>"


def page_html(n: int, pages: int, posts: list[dict]) -> str:
    url = f"{ORIGIN}{page_url(n)}"
    title = "CI/CD FinOps Engineering Guides & Benchmarks" + ("" if n == 1 else f" (page {n})")
    desc = INTRO
    prev_link = f'<link rel="prev" href="{ORIGIN}{page_url(n - 1)}" />' if n > 1 else ""
    next_link = f'<link rel="next" href="{ORIGIN}{page_url(n + 1)}" />' if n < pages else ""
    cards = "\n".join(card(p) for p in posts)
    return f"""<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{html.escape(title)} | MiniCI Engineering</title>
  <meta name="description" content="{html.escape(desc)}" />
  <link rel="canonical" href="{url}" />
  {prev_link}
  {next_link}
  <link rel="icon" type="image/svg+xml" href="/minici-icon.svg" />
  <meta property="og:type" content="website" />
  <meta property="og:title" content="{html.escape(title)}" />
  <meta property="og:description" content="{html.escape(desc)}" />
  <meta property="og:url" content="{url}" />
  <style>{CSS}</style>
</head>
<body>
  <header>
    <div class="nav">
      <a href="/" class="brand">
        <img src="/minici-icon.svg" width="28" height="28" alt="MiniCI" />
        <span>MiniCI</span>
        <span class="pill">Engineering &amp; FinOps Benchmarks</span>
      </a>
      <nav class="links">
        <a href="/">Calculator</a>
        <a href="/blog/">Blog</a>
        <a href="https://github.com/marketplace/actions/minici-ci-cd-cost-breakdown-pr-diff-quota-receipt">Marketplace</a>
        <a href="/#pricing" style="color:var(--emerald);font-weight:600;">Plans</a>
        <a href="https://github.com/minici-dev/minici-cost-action">GitHub</a>
      </nav>
    </div>
  </header>
  <main class="container">
    <article>
      <span class="pill">Engineering &amp; CI/CD FinOps • {len(posts)} posts on this page</span>
      <h1>MiniCI Engineering &amp; CI/CD FinOps Guides</h1>
      <p style="font-size:1.05rem;">{html.escape(INTRO)}</p>
      <div style="margin-top:32px;">
{cards}
      </div>
      {pager(n, pages)}
    </article>
  </main>
  <footer class="container">
    <span>Built in pure Rust by the <a href="https://github.com/minici-dev">MiniCI maintainers</a> • Apache-2.0</span>
    <span><a href="/">Home</a> • <a href="/blog/">Blog</a> • <a href="https://github.com/minici-dev/minici-cost-action">GitHub</a></span>
  </footer>
</body>
</html>
"""


def write_sitemap(posts: list[dict], pages: int) -> None:
    path = WEB / "sitemap.xml"
    keep: list[str] = []
    if path.exists():
        for block in re.findall(r"<url>.*?</url>", path.read_text(encoding="utf-8"), re.S):
            loc = re.search(r"<loc>(.*?)</loc>", block).group(1)
            if "/blog/" not in loc and not loc.endswith("/blog/"):
                keep.append(block)
    entries = [f"  <url><loc>{ORIGIN}/blog/</loc><lastmod>{TODAY}</lastmod></url>"]
    entries += [f"  <url><loc>{ORIGIN}{page_url(n)}</loc><lastmod>{TODAY}</lastmod></url>" for n in range(2, pages + 1)]
    entries += [f"  <url><loc>{ORIGIN}/blog/{p['slug']}/</loc><lastmod>{p['published']}</lastmod></url>" for p in posts]
    body = "\n".join(f"  {b}" for b in keep) + ("\n" if keep else "") + "\n".join(entries)
    path.write_text(
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
        f"{body}\n</urlset>\n",
        encoding="utf-8",
    )


def main() -> int:
    posts = [p for p in (read_post(d) for d in sorted(BLOG.iterdir()) if d.is_dir()) if p]
    if len(posts) < 1:
        print("no posts found under web/blog", file=sys.stderr)
        return 1
    posts.sort(key=lambda p: (p["published"], p["slug"]), reverse=True)
    pages = max(1, -(-len(posts) // PAGE_SIZE))

    for n in range(1, pages + 1):
        chunk = posts[(n - 1) * PAGE_SIZE : n * PAGE_SIZE]
        out = BLOG / "index.html" if n == 1 else BLOG / "page" / str(n) / "index.html"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(page_html(n, pages, chunk), encoding="utf-8")

    write_sitemap(posts, pages)
    print(f"built {len(posts)} posts on {pages} page(s); sitemap updated")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
