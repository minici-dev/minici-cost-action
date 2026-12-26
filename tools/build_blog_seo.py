#!/usr/bin/env python3
"""
Adds search and agent metadata to every blog page under web/blog/ and writes
web/llms.txt (index) and web/llms-full.txt (full article text) for AI agents.

Idempotent: strips the SEO tags it manages and writes them again, so it can run
after every change. Run tools/build_blog_index.py first, then this script.

Per page it writes: meta description and keywords, robots, canonical, Open Graph,
Twitter card, article dates, and JSON-LD (TechArticle or Blog, plus breadcrumbs).
"""
from __future__ import annotations

import html
import json
import re
import sys
from datetime import date
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
WEB = REPO / "web"
BLOG = WEB / "blog"
ORIGIN = "https://minici.dev"
SOCIAL_IMAGE = "https://raw.githubusercontent.com/minici-dev/minici-cost-action/main/web/social-preview-1280x640.png"
MARK_START = "<!-- seo:start -->"
MARK_END = "<!-- seo:end -->"

# Terms every page targets: the head terms people search for when they feel the CI bill.
CORE_KEYWORDS = [
    "GitHub Actions cost",
    "CI/CD cost",
    "reduce GitHub Actions bill",
    "GitHub Actions pricing",
    "CI cost optimization",
    "CI/CD FinOps",
    "MiniCI",
]

# Topic rules: (regex on title + description + tag, keywords to add).
TOPIC_RULES: list[tuple[str, list[str]]] = [
    (r"shrink|timeout|concurren|waste", ["timeout-minutes", "concurrency cancel-in-progress", "GitHub Actions workflow optimization"]),
    (r"matrix", ["GitHub Actions matrix builds", "matrix cost"]),
    (r"cach", ["GitHub Actions caching", "dependency cache"]),
    (r"arm64|arm\b|graviton", ["ARM64 GitHub Actions", "ARM64 runners", "runner right-sizing"]),
    (r"runner|blacksmith|depot|namespace|warpbuild|buildjet", ["GitHub Actions runners", "self-hosted runners", "Blacksmith", "Depot", "WarpBuild", "Namespace runners"]),
    (r"gitlab", ["GitLab CI cost", "GitLab CI pipelines"]),
    (r"bitbucket", ["Bitbucket Pipelines cost"]),
    (r"circleci", ["CircleCI cost"]),
    (r"codebuild|aws|azure|gcp|cloud build", ["AWS CodeBuild cost", "Azure Pipelines cost", "Google Cloud Build cost"]),
    (r"infracost|iac|terraform", ["Infracost", "Terraform cost", "infrastructure as code FinOps"]),
    (r"flak", ["flaky tests", "flaky test detection"]),
    (r"test impact|\btia\b|affected tests", ["test impact analysis", "run only affected tests"]),
    (r"assertion|cheat|skip", ["AI test cheating", "assertion guard", "skipped tests"]),
    (r"bisect|regression", ["git bisect automation", "regression commit"]),
    (r"triage|root cause|log", ["CI log triage", "root cause analysis", "failed CI logs"]),
    (r"slack|linear|integration", ["Slack CI bot", "Linear integration", "GitHub App for CI cost"]),
    (r"mcp|agent|claude|cursor|ai ", ["AI coding agents", "MCP server", "AI-generated pull requests"]),
    (r"plugin", ["MiniCI plugins"]),
    (r"sync|telemetry|run history", ["GitHub Actions telemetry", "CI run history analysis"]),
    (r"offline|network|egress", ["offline CI cost analysis", "zero-egress CI"]),
    (r"security|token|permission|consent|license", ["CI security", "token permissions", "least privilege CI"]),
    (r"pull request|\bpr\b|diff", ["pull request cost", "PR cost diff", "CI cost per pull request"]),
    (r"rust", ["Rust CLI", "Rust CI tooling"]),
    (r"migrat", ["CI migration", "runner migration payback"]),
    (r"benchmark", ["CI cost benchmark"]),
    (r"anomal|spend", ["CI spend anomaly detection"]),
    (r"receipt|report|share", ["CI cost report"]),
    (r"catalog|pricing|price", ["CI pricing catalog", "GitHub Actions rates"]),
    (r"doctor|health", ["CI environment health check"]),
]

MAX_KEYWORDS = 16


def text_of(fragment: str) -> str:
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", "", fragment))).strip()


def trim(text: str, limit: int = 158) -> str:
    text = re.sub(r"\s+", " ", text).strip()
    if len(text) <= limit:
        return text
    cut = text[: limit - 1].rsplit(" ", 1)[0].rstrip(" ,;:")
    return cut + "…"


def keywords_for(title: str, desc: str, tag: str) -> list[str]:
    haystack = f"{title} {desc} {tag}".lower()
    picked = list(CORE_KEYWORDS)
    for pattern, extra in TOPIC_RULES:
        if re.search(pattern, haystack):
            picked.extend(extra)
    seen, out = set(), []
    for k in picked:
        if k.lower() not in seen:
            seen.add(k.lower())
            out.append(k)
    return out[:MAX_KEYWORDS]


def read_page(path: Path, slug: str) -> dict:
    src = path.read_text(encoding="utf-8")
    h1 = re.search(r"<h1[^>]*>(.*?)</h1>", src, re.S)
    title_tag = re.search(r"<title>(.*?)</title>", src, re.S)
    desc_m = re.search(r'<meta name="description" content="([^"]*)"', src)
    article_at = src.find("<article")
    pill_m = re.search(r'<span class="pill">(.*?)</span>', src[article_at:], re.S) if article_at >= 0 else None
    ld_m = re.search(r'"datePublished":\s*"(\d{4}-\d{2}-\d{2})"', src)
    title = text_of(h1.group(1)) if h1 else (text_of(title_tag.group(1)) if title_tag else slug)
    tag = text_of(pill_m.group(1)) if pill_m else ""
    desc = html.unescape(desc_m.group(1)).strip() if desc_m else title
    published = ld_m.group(1) if ld_m else date.fromtimestamp(path.stat().st_mtime).isoformat()
    body = src[article_at:] if article_at >= 0 else src
    return {"slug": slug, "path": path, "src": src, "title": title, "tag": tag, "desc": desc,
            "published": published, "body": body}


def strip_managed(src: str) -> str:
    src = re.sub(re.escape(MARK_START) + r".*?" + re.escape(MARK_END) + r"\n?", "", src, flags=re.S)
    patterns = [
        r'<meta name="(keywords|description|robots|author)"[^>]*/?>\s*',
        r'<link rel="canonical"[^>]*/?>\s*',
        r'<meta (property|name)="(og|twitter|article):[^"]*"[^>]*/?>\s*',
        r'<script type="application/ld\+json">.*?</script>\s*',
    ]
    for p in patterns:
        src = re.sub(p, "", src, flags=re.S)
    return src


def extract_faq(body: str) -> list[tuple[str, str]]:
    """Question headings (h3 ending in '?') and the paragraph right after each."""
    pairs = []
    for q, a in re.findall(r"<h3[^>]*>(.*?\?)\s*</h3>\s*<p[^>]*>(.*?)</p>", body, re.S):
        question, answer = text_of(q), text_of(a)
        if question and answer:
            pairs.append((question, answer))
    return pairs


def head_block(p: dict, canonical_path: str, kind: str, keywords: list[str], desc: str, faq: list[tuple[str, str]] | None = None) -> str:
    url = f"{ORIGIN}{canonical_path}"
    title = p["title"]
    og_type = "article" if kind == "article" else "website"
    tags_meta = "\n".join(f'  <meta property="article:tag" content="{html.escape(k)}" />' for k in keywords[:8]) if kind == "article" else ""
    article_meta = (
        f'  <meta property="article:published_time" content="{p["published"]}" />\n'
        f'  <meta property="article:author" content="MiniCI" />\n'
        f'  <meta property="article:section" content="CI/CD FinOps" />\n'
        f"{tags_meta}\n"
        if kind == "article"
        else ""
    )
    ld_type = "TechArticle" if kind == "article" else "Blog"
    ld: dict = {
        "@context": "https://schema.org",
        "@type": ld_type,
        "headline": title,
        "name": title,
        "description": desc,
        "abstract": desc,
        "url": url,
        "mainEntityOfPage": url,
        "inLanguage": "en",
        "keywords": keywords,
        "author": {"@type": "Organization", "name": "MiniCI", "url": "https://github.com/minici-dev"},
        "publisher": {"@type": "Organization", "name": "MiniCI", "url": ORIGIN, "logo": {"@type": "ImageObject", "url": f"{ORIGIN}/minici-icon-512.png"}},
        "image": SOCIAL_IMAGE,
        "isPartOf": {"@type": "Blog", "name": "MiniCI Engineering Blog", "url": f"{ORIGIN}/blog/"},
    }
    if kind == "article":
        ld["datePublished"] = p["published"]
        ld["dateModified"] = p["published"]
        ld["about"] = [{"@type": "Thing", "name": k} for k in keywords[:8]]
    crumbs = [{"@type": "ListItem", "position": 1, "name": "MiniCI", "item": f"{ORIGIN}/"},
              {"@type": "ListItem", "position": 2, "name": "Blog", "item": f"{ORIGIN}/blog/"}]
    if kind == "article":
        crumbs.append({"@type": "ListItem", "position": 3, "name": title, "item": url})
    breadcrumb = {"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": crumbs}
    faq_script = ""
    if faq:
        faq_ld = {
            "@context": "https://schema.org",
            "@type": "FAQPage",
            "mainEntity": [
                {"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": a}}
                for q, a in faq
            ],
        }
        faq_script = f'  <script type="application/ld+json">{json.dumps(faq_ld, ensure_ascii=False)}</script>\n'
    return (
        f"{MARK_START}\n"
        f'  <meta name="description" content="{html.escape(desc, quote=True)}" />\n'
        f'  <meta name="keywords" content="{html.escape(", ".join(keywords), quote=True)}" />\n'
        f'  <meta name="author" content="MiniCI" />\n'
        '  <meta name="robots" content="index,follow,max-snippet:-1,max-image-preview:large,max-video-preview:-1" />\n'
        f'  <link rel="canonical" href="{url}" />\n'
        f'  <meta property="og:site_name" content="MiniCI Engineering Blog" />\n'
        f'  <meta property="og:locale" content="en_US" />\n'
        f'  <meta property="og:type" content="{og_type}" />\n'
        f'  <meta property="og:title" content="{html.escape(title, quote=True)}" />\n'
        f'  <meta property="og:description" content="{html.escape(desc, quote=True)}" />\n'
        f'  <meta property="og:url" content="{url}" />\n'
        f'  <meta property="og:image" content="{SOCIAL_IMAGE}" />\n'
        '  <meta name="twitter:card" content="summary_large_image" />\n'
        f'  <meta name="twitter:title" content="{html.escape(title, quote=True)}" />\n'
        f'  <meta name="twitter:description" content="{html.escape(desc, quote=True)}" />\n'
        f'  <meta name="twitter:image" content="{SOCIAL_IMAGE}" />\n'
        f"{article_meta}"
        f'  <script type="application/ld+json">{json.dumps(ld, ensure_ascii=False)}</script>\n'
        f'  <script type="application/ld+json">{json.dumps(breadcrumb, ensure_ascii=False)}</script>\n'
        f"{faq_script}"
        f"{MARK_END}\n"
    )


def inject(src: str, block: str) -> str:
    assert src.count("</head>") == 1, "expected exactly one </head>"
    return src.replace("</head>", block + "</head>", 1)


def article_text(body: str) -> str:
    """Plain markdown-ish text of the article body, for agents."""
    body = re.sub(r"<(script|style)[^>]*>.*?</\1>", "", body, flags=re.S)
    body = re.sub(r"<h1[^>]*>(.*?)</h1>", lambda m: f"\n# {text_of(m.group(1))}\n", body, flags=re.S)
    body = re.sub(r"<h2[^>]*>(.*?)</h2>", lambda m: f"\n## {text_of(m.group(1))}\n", body, flags=re.S)
    body = re.sub(r"<h3[^>]*>(.*?)</h3>", lambda m: f"\n### {text_of(m.group(1))}\n", body, flags=re.S)
    body = re.sub(r"<h4[^>]*>(.*?)</h4>", lambda m: f"\n#### {text_of(m.group(1))}\n", body, flags=re.S)
    body = re.sub(r"<pre[^>]*>(.*?)</pre>", lambda m: "\n```\n" + html.unescape(re.sub(r"<[^>]+>", "", m.group(1))).strip("\n") + "\n```\n", body, flags=re.S)
    body = re.sub(r"<li[^>]*>(.*?)</li>", lambda m: f"\n- {text_of(m.group(1))}", body, flags=re.S)
    body = re.sub(r"</(p|div|tr|blockquote)>", "\n", body)
    body = re.sub(r"<tr[^>]*>", "\n", body)
    body = re.sub(r"<t[hd][^>]*>", " | ", body)
    body = re.sub(r"<[^>]+>", "", body)
    body = html.unescape(body)
    body = re.sub(r"[ \t]+", " ", body)
    body = re.sub(r"\n{3,}", "\n\n", body)
    return body.strip()


def main() -> int:
    post_dirs = sorted(d for d in BLOG.iterdir() if d.is_dir() and (d / "index.html").exists())
    posts = []
    for d in post_dirs:
        p = read_page(d / "index.html", d.name)
        p["keywords"] = keywords_for(p["title"], p["desc"], p["tag"])
        p["desc"] = trim(p["desc"])
        posts.append(p)

    for p in posts:
        clean = strip_managed(p["src"])
        block = head_block(p, f"/blog/{p['slug']}/", "article", p["keywords"], p["desc"], extract_faq(p["body"]))
        p["path"].write_text(inject(clean, block), encoding="utf-8")

    # Hub pages: page 1 and page/N.
    hub_pages = [BLOG / "index.html"] + sorted((BLOG / "page").glob("*/index.html"))
    hub_desc = "Guides and measured benchmarks for cutting CI/CD spend: GitHub Actions cost breakdowns, pull request cost diffs, runner comparisons, live run telemetry, and integrations with GitHub, Slack and Linear."
    hub_keywords = CORE_KEYWORDS + ["GitHub Actions runner comparison", "CI cost benchmark", "pull request cost", "GitHub Actions telemetry", "Slack CI bot", "Linear integration"]
    for hp in hub_pages:
        if not hp.exists():
            continue
        src = hp.read_text(encoding="utf-8")
        rel = "/" + hp.parent.relative_to(WEB).as_posix().rstrip("/") + "/" if hp.parent != BLOG else "/blog/"
        rel = rel.replace("//", "/")
        page = {"title": "CI/CD FinOps Engineering Guides & Benchmarks", "published": TODAY(), "slug": ""}
        m = re.search(r"<title>(.*?)</title>", src, re.S)
        if m:
            page["title"] = html.unescape(m.group(1)).replace(" | MiniCI Engineering", "")
        clean = strip_managed(src)
        block = head_block(page, rel, "website", hub_keywords, trim(hub_desc))
        hp.write_text(inject(clean, block), encoding="utf-8")

    # llms.txt: a short index an agent can read first.
    lines = [
        "# MiniCI Engineering Blog",
        "",
        "> MiniCI is a CI/CD cost tool for GitHub Actions and other pipelines. These guides cover",
        "> measuring CI spend per pull request, cutting waste, runner pricing, test selection, and",
        "> the Slack, GitHub and Linear integrations. Each entry below is one article.",
        "",
        "## Articles",
    ]
    for p in posts:
        lines.append(f"- [{p['title']}]({ORIGIN}/blog/{p['slug']}/): {p['desc']}")
    lines += ["", "## Full text", f"- [All articles in one file]({ORIGIN}/llms-full.txt)", f"- [Sitemap]({ORIGIN}/sitemap.xml)"]
    (WEB / "llms.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")

    full = ["# MiniCI Engineering Blog: full text", "", f"Source: {ORIGIN}/blog/", ""]
    for p in posts:
        full += ["---", f"URL: {ORIGIN}/blog/{p['slug']}/", f"Published: {p['published']}", f"Keywords: {', '.join(p['keywords'])}", "", article_text(p["body"]), ""]
    (WEB / "llms-full.txt").write_text("\n".join(full) + "\n", encoding="utf-8")

    robots = WEB / "robots.txt"
    if robots.exists():
        text = robots.read_text(encoding="utf-8")
        if "llms.txt" not in text:
            text = text.rstrip("\n") + f"\n# LLM index: {ORIGIN}/llms.txt\n"
            robots.write_text(text, encoding="utf-8")

    print(f"seo applied to {len(posts)} posts and {len([h for h in hub_pages if h.exists()])} hub pages; llms.txt and llms-full.txt written")
    return 0


def TODAY() -> str:
    return date.today().isoformat()


if __name__ == "__main__":
    sys.exit(main())
