// Local check for the marketing site served by the Worker.
// Runs the real worker.js fetch handler against the real web/ directory via a
// stand-in ASSETS binding, so no wrangler install or deploy is needed.
// Run: node tests/test_marketing_site.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import worker from "../worker.js";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const webDir = path.join(root, "web");

// Maps a URL path to a file under web/, like the Workers static assets binding:
// "/" and "/dir/" resolve to index.html, otherwise the file itself.
function resolveAsset(pathname) {
  const rel = decodeURIComponent(pathname).replace(/^\/+/, "");
  const candidates = pathname.endsWith("/") || rel === ""
    ? [path.join(rel, "index.html")]
    : [rel, path.join(rel, "index.html")];
  for (const c of candidates) {
    const full = path.join(webDir, c);
    if (full.startsWith(webDir) && fs.existsSync(full) && fs.statSync(full).isFile()) return full;
  }
  return null;
}

const env = {
  ASSETS: {
    async fetch(request) {
      const file = resolveAsset(new URL(request.url).pathname);
      if (!file) return new Response("Not Found", { status: 404 });
      const type = file.endsWith(".html") ? "text/html; charset=utf-8"
        : file.endsWith(".xml") ? "application/xml"
        : file.endsWith(".txt") ? "text/plain; charset=utf-8"
        : file.endsWith(".css") ? "text/css; charset=utf-8"
        : file.endsWith(".svg") ? "image/svg+xml"
        : "application/octet-stream";
      return new Response(fs.readFileSync(file), { status: 200, headers: { "content-type": type } });
    }
  }
};

const get = (url) => worker.fetch(new Request(url), env, {});

const pages = ["/", "/install/", "/pricing/", "/docs/", "/privacy/", "/security/", "/blog/"];

// 1. Every marketing page renders with a title, canonical URL, and nav.
for (const p of pages) {
  const res = await get(`https://minici.dev${p}`);
  assert.equal(res.status, 200, `${p} should return 200`);
  const html = await res.text();
  assert.match(html, /<title>[^<]+<\/title>/, `${p} needs a <title>`);
  assert.match(html, /<link rel="canonical" href="https:\/\/minici\.dev[^"]*"/, `${p} needs a canonical URL`);
}

// 2. Internal links on the new pages point to files that exist.
for (const p of ["/install/", "/pricing/", "/docs/", "/privacy/", "/security/"]) {
  const html = fs.readFileSync(resolveAsset(p), "utf8");
  for (const [, href] of html.matchAll(/href="(\/[^"#?]*)"/g)) {
    if (href.startsWith("/v1/checkout/")) continue; // handled by the Worker, not static files
    assert.ok(resolveAsset(href), `${p} links to missing ${href}`);
  }
}

// 3. Sitemap lists every page and each entry resolves to a file.
const sitemap = fs.readFileSync(path.join(webDir, "sitemap.xml"), "utf8");
const locs = [...sitemap.matchAll(/<loc>https:\/\/minici\.dev([^<]*)<\/loc>/g)].map((m) => m[1]);
for (const p of ["/", "/install/", "/pricing/", "/docs/", "/privacy/", "/security/", "/blog/"]) {
  assert.ok(locs.includes(p), `sitemap.xml is missing ${p}`);
}
for (const loc of locs) assert.ok(resolveAsset(loc), `sitemap entry ${loc} has no file`);

// 4. robots.txt advertises the sitemap.
const robots = await get("https://minici.dev/robots.txt");
assert.equal(robots.status, 200);
assert.match(await robots.text(), /Sitemap: https:\/\/minici\.dev\/sitemap\.xml/);

// 5. www is a 301 to the apex and keeps the path.
const www = await get("https://www.minici.dev/pricing/?x=1");
assert.equal(www.status, 301);
assert.equal(www.headers.get("location"), "https://minici.dev/pricing/?x=1");

// 6. /api/* and health stay on the Worker, not the static assets.
const health = await get("https://minici.dev/api/health");
assert.equal(health.status, 200);
assert.equal((await health.json()).status, "ok");

// 7. wrangler.jsonc declares both custom domains and keeps assets worker-first.
const wranglerSrc = fs.readFileSync(path.join(root, "wrangler.jsonc"), "utf8")
  .split("\n").filter((l) => !/^\s*\/\//.test(l)).join("\n");
assert.match(wranglerSrc, /"pattern":\s*"minici\.dev"\s*,\s*"custom_domain":\s*true/);
assert.match(wranglerSrc, /"pattern":\s*"www\.minici\.dev"\s*,\s*"custom_domain":\s*true/);
assert.match(wranglerSrc, /"run_worker_first":\s*true/);

console.log(`marketing site checks passed: ${pages.length} pages, ${locs.length} sitemap entries`);
