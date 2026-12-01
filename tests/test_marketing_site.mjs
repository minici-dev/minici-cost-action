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

// 8. Pricing shows only what works today: no Polar checkout buttons, and a Pro waitlist form.
const pricing = fs.readFileSync(resolveAsset("/pricing/"), "utf8");
assert.doesNotMatch(pricing, /\/v1\/checkout\//, "pricing must not link to checkout");
assert.doesNotMatch(pricing, /buy\.polar\.sh/, "pricing must not link to Polar checkout");
assert.match(pricing, /<form id="waitlist-form"/, "pricing needs the Pro waitlist form");
for (const name of ["email", "ci_provider", "team_size", "interests", "other_text", "website"]) {
  assert.match(pricing, new RegExp(`name="${name}"`), `waitlist form needs a ${name} field`);
}

// 9. /api/waitlist: validation, honeypot, rate limit, and a clear 503 when D1 is not bound.
// The fake D1 records statements and keeps rows so the test can read what was stored.
function fakeD1() {
  const rows = new Map();
  return {
    rows,
    prepare(sql) {
      const stmt = {
        bind(...args) { stmt.args = args; return stmt; },
        async run() {
          if (/^INSERT INTO waitlist/.test(sql.trim())) {
            const [email, ci, team, interests, other, ip, created] = stmt.args;
            rows.set(email, { ci, team, interests, other, ip, updated: created });
          }
          return { success: true };
        },
        async first() {
          const [ip, since] = stmt.args;
          const n = [...rows.values()].filter((r) => r.ip === ip && r.updated >= since).length;
          return { n };
        }
      };
      stmt.args = [];
      return stmt;
    }
  };
}

const ip = "203.0.113.7";
const validBody = {
  email: "  Pat@Example.com ",
  ci_provider: "github",
  team_size: "6-20",
  interests: ["budgets", "history_trends", "budgets"],
  other_text: "ignored because other is not checked",
  website: ""
};
const post = (payload, env2 = env, headers = { "cf-connecting-ip": ip }, raw) =>
  worker.fetch(
    new Request("https://minici.dev/api/waitlist", {
      method: "POST",
      headers: { "content-type": "application/json", ...headers },
      body: raw ?? JSON.stringify(payload)
    }),
    env2,
    {}
  );

// Not bound: 503 with a clear message, never a success response.
const unbound = await post(validBody);
assert.equal(unbound.status, 503);
const unboundBody = await unbound.json();
assert.equal(unboundBody.error, "waitlist_storage_not_configured");
assert.match(unboundBody.message, /not bound/);
assert.equal(unboundBody.ok, undefined);

// Bound: GET is rejected, a valid POST is stored normalised, and the raw IP is never written.
const d1 = fakeD1();
const bound = { ...env, MINICI_D1: d1 };
assert.equal((await worker.fetch(new Request("https://minici.dev/api/waitlist"), bound, {})).status, 405);

const ok = await post(validBody, bound);
assert.equal(ok.status, 200);
assert.equal((await ok.json()).ok, true);
const stored = d1.rows.get("pat@example.com");
assert.ok(stored, "email is stored lowercased and trimmed");
assert.equal(stored.ci, "github");
assert.equal(stored.team, "6-20");
assert.equal(stored.interests, JSON.stringify(["budgets", "history_trends"]));
assert.equal(stored.other, "", "other_text is dropped when 'other' is not checked");
assert.notEqual(stored.ip, ip, "raw client IP must not be stored");
assert.match(stored.ip, /^[0-9a-f]{64}$/);

// Honeypot: filled website field gets a generic 200 but writes nothing.
const bot = await post({ ...validBody, email: "bot@example.com", website: "http://spam.test" }, bound, { "cf-connecting-ip": "198.51.100.1" });
assert.equal(bot.status, 200);
assert.equal(d1.rows.has("bot@example.com"), false);

// Validation failures are 400 with a specific error code.
const badCases = [
  [{ ...validBody, email: "not-an-email" }, "invalid_email"],
  [{ ...validBody, ci_provider: "jenkins" }, "invalid_ci_provider"],
  [{ ...validBody, team_size: "1000" }, "invalid_team_size"],
  [{ ...validBody, interests: ["free_pizza"] }, "invalid_interests"],
  [{ ...validBody, interests: [] }, "no_interests"],
  [{ ...validBody, other_text: "x".repeat(501) }, "other_text_too_long"]
];
for (const [payload, code] of badCases) {
  const res = await post(payload, bound, { "cf-connecting-ip": "198.51.100.2" });
  assert.equal(res.status, 400, `${code} should be 400`);
  assert.equal((await res.json()).error, code);
}
assert.equal((await post(null, bound, {}, "[1,2]")).status, 400, "array body is rejected");
assert.equal((await post(null, bound, {}, "{not json")).status, 400, "malformed JSON is rejected");
assert.equal((await post(null, bound, {}, "x".repeat(9000))).status, 413, "oversized body is rejected");

// Rate limit: 5 signups per network per hour, the 6th gets 429 with Retry-After.
const limitedIp = { "cf-connecting-ip": "192.0.2.55" };
for (let i = 0; i < 5; i++) {
  const res = await post({ ...validBody, email: `user${i}@example.com` }, bound, limitedIp);
  assert.equal(res.status, 200, `signup ${i + 1} should pass`);
}
const limited = await post({ ...validBody, email: "user5@example.com" }, bound, limitedIp);
assert.equal(limited.status, 429);
assert.ok(Number(limited.headers.get("retry-after")) > 0);
assert.equal(d1.rows.has("user5@example.com"), false, "rate-limited signup is not stored");

console.log(`marketing site checks passed: ${pages.length} pages, ${locs.length} sitemap entries, waitlist API and pricing form`);
