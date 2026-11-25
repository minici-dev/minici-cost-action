// Local end-to-end test of MiniCI Cloud (paid) routes against a REAL SQLite engine (node:sqlite) running the
// real D1 migrations, plus a Map-backed KV. Fake Polar license + mock Slack. No network, no secrets.
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import { DatabaseSync } from "node:sqlite";
import worker from "../worker.js";

const migrDir = new URL("../migrations/", import.meta.url);

function makeD1() {
  const db = new DatabaseSync(":memory:");
  for (const f of fs.readdirSync(migrDir).filter((n) => n.endsWith(".sql")).sort()) {
    db.exec(fs.readFileSync(new URL(f, migrDir), "utf8"));
  }
  const stmt = (sql, args = []) => ({
    bind: (...a) => stmt(sql, a),
    first: async () => db.prepare(sql).get(...args) ?? null,
    all: async () => ({ results: db.prepare(sql).all(...args) }),
    run: async () => {
      db.prepare(sql).run(...args);
      return { success: true };
    },
    _run: () => db.prepare(sql).run(...args)
  });
  return {
    db,
    prepare: (sql) => stmt(sql),
    batch: async (list) => list.map((s) => s._run())
  };
}
function makeKV() {
  const m = new Map();
  return {
    get: async (k) => m.get(k) ?? null,
    put: async (k, v) => void m.set(k, String(v)),
    delete: async (k) => void m.delete(k)
  };
}

const slackPosts = [];
let ghMode = "none"; // none | static | live
globalThis.fetch = async (url, init = {}) => {
  const u = String(url);
  if (u.startsWith("https://hooks.slack.test/")) {
    slackPosts.push({ url: u, body: JSON.parse(init.body) });
    return new Response("ok");
  }
  if (u.startsWith("https://api.polar.sh/v1/customer-portal/license-keys/validate")) {
    const { key } = JSON.parse(init.body);
    const plan = key.includes("PRO") ? "pro" : key.includes("CUSTOM") ? "custom" : "starter";
    return new Response(JSON.stringify({ id: "lic_" + plan, status: "granted", benefit: { description: plan }, customer: { email: "c@x.test" } }));
  }
  if (u.startsWith("https://api.github.com/repos/facebook/react")) {
    if (u.endsWith("/facebook/react"))
      return new Response(JSON.stringify({ private: false, default_branch: "main", stargazers_count: 200000 }));
    if (u.includes("contents/.github/workflows"))
      return new Response(JSON.stringify([{ name: "ci.yml", download_url: "https://raw.test/react/ci.yml" }]));
    if (u.includes("/actions/runs/1/jobs") && ghMode === "live")
      return new Response(JSON.stringify({ jobs: [{ conclusion: "success", started_at: "2026-01-01T00:00:00Z", completed_at: "2026-01-01T00:10:00Z", labels: ["ubuntu-latest"] }] }));
    if (u.includes("/actions/runs") && ghMode === "live")
      return new Response(JSON.stringify({ total_count: 40, workflow_runs: [{ id: 1, head_sha: "abc", status: "completed", conclusion: "success", created_at: new Date().toISOString(), actor: { login: "a" } }] }));
    return new Response(JSON.stringify({ workflow_runs: [], total_count: 0 }));
  }
  if (u === "https://raw.test/react/ci.yml") return new Response("on: [push]\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: yarn test\n");
  return new Response("{}", { status: 404 });
};

const ctx = { waitUntil: () => {} };
const call = (env, path, { method = "GET", key, body, headers = {} } = {}) =>
  worker.fetch(
    new Request("https://minici.dev" + path, {
      method,
      headers: { ...(key ? { authorization: "Bearer " + key } : {}), ...headers },
      body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body)
    }),
    env,
    ctx
  );
const j = async (r) => r.json();

const WH_SECRET = "whsec_" + Buffer.from("local-test-webhook-secret").toString("base64");
function signed(body) {
  const id = "msg_" + crypto.randomUUID();
  const ts = String(Math.floor(Date.now() / 1000));
  const sig = crypto.createHmac("sha256", Buffer.from("local-test-webhook-secret")).update(`${id}.${ts}.${body}`).digest("base64");
  return { "webhook-id": id, "webhook-timestamp": ts, "webhook-signature": "v1," + sig };
}
const log = (m) => console.log(m);

// ---- A. Missing bindings => 503, no silent memory fallback ----
{
  const bare = { POLAR_WEBHOOK_SECRET: WH_SECRET, MINICI_DEV_TEST_KEY: "MINICI-DEV-KEY-1" };
  for (const [name, path, opt] of [
    ["ingest", "/v1/cloud/ingest", { method: "POST", key: "MINICI-DEV-KEY-1", body: { repo: "a/b" } }],
    ["share", "/v1/cloud/share", { method: "POST", key: "MINICI-DEV-KEY-1", body: {} }],
    ["trends", "/v1/cloud/trends/a/b", { key: "MINICI-DEV-KEY-1" }],
    ["dashboard", "/v1/cloud/dashboard", { key: "MINICI-DEV-KEY-1" }],
    ["policy", "/v1/cloud/policy", { key: "MINICI-DEV-KEY-1" }],
    ["me/entitlements", "/v1/cloud/me", { key: "MINICI-DEV-KEY-1" }],
    ["badge", "/v1/badge/a/b.svg", {}],
    ["share-viewer", "/r/abc123", {}]
  ]) {
    const r = await call(bare, path, opt);
    assert.equal(r.status, 503, name);
    assert.match(await r.text(), /cloud storage not configured/);
  }
  const body = JSON.stringify({ type: "benefit_grant.created", data: { properties: { key: "MINICI-X-STARTER" } } });
  assert.equal((await call(bare, "/v1/webhook/polar", { method: "POST", body, headers: signed(body) })).status, 503);
  log("PASS A: all paid routes return 503 'cloud storage not configured' without D1+KV");
}

// ---- B. Webhook signature, fail closed ----
{
  const env = { MINICI_D1: makeD1(), MINICI_KV: makeKV() };
  const body = JSON.stringify({ type: "benefit_grant.created", data: { properties: { key: "MINICI-X-STARTER" } } });
  assert.equal((await call(env, "/v1/webhook/polar", { method: "POST", body })).status, 503, "no secret => closed");
  assert.equal((await call({ ...env, ALLOW_UNSIGNED_POLAR_DEV: "true" }, "/v1/webhook/polar", { method: "POST", body })).status, 503, "legacy unsigned flag ignored");
  const env2 = { ...env, POLAR_WEBHOOK_SECRET: WH_SECRET };
  assert.equal((await call(env2, "/v1/webhook/polar", { method: "POST", body })).status, 401, "unsigned");
  const h = signed(body);
  assert.equal((await call(env2, "/v1/webhook/polar", { method: "POST", body: body + " ", headers: h })).status, 401, "tampered");
  assert.equal((await call(env2, "/v1/webhook/polar", { method: "POST", body, headers: h })).status, 200, "valid");
  log("PASS B: polar webhook fail-closed (no secret 503, unsigned/tampered 401, valid 200)");
}

// ---- C. Per-plan end-to-end ----
const D1 = makeD1();
const KV = makeKV();
const env = { MINICI_D1: D1, MINICI_KV: KV, POLAR_WEBHOOK_SECRET: WH_SECRET, POLAR_ORGANIZATION_ID: "org_test" };
const plans = [
  { plan: "starter", key: "MINICI-FAKE-STARTER-0001", max: 3, days: 30, webhook: true },
  { plan: "pro", key: "MINICI-FAKE-PRO-0002", max: 15, days: 365, webhook: true },
  { plan: "custom", key: "MINICI-FAKE-CUSTOM-0003", max: 9999, days: 365, webhook: false } // validated live via fake Polar API
];
const matrix = {};
for (const p of plans) {
  const m = (matrix[p.plan] = {});
  if (p.webhook) {
    const body = JSON.stringify({ type: "benefit_grant.created", data: { properties: { key: p.key }, product: { name: p.plan }, customer: { email: "c@x.test" } } });
    const r = await call(env, "/v1/webhook/polar", { method: "POST", body, headers: signed(body) });
    assert.equal(r.status, 200);
    assert.equal((await j(r)).plan, p.plan);
  }
  const me = await j(await call(env, "/v1/cloud/me", { key: p.key }));
  assert.equal(me.plan, p.plan);
  assert.equal(me.max_repos, p.max);
  assert.equal(me.retention_days, p.days);
  m.entitlement = true;

  // ingest
  const repo = `acme/${p.plan}-r1`;
  for (let i = 0; i < 3; i++) {
    const r = await call(env, "/v1/cloud/ingest", { method: "POST", key: p.key, body: { repo, branch: "main", gross_monthly_usd: 100 + i * 10, net_billed_monthly_usd: 50, dev_wait_monthly_usd: 20, cost_per_pr_usd: 0.4, spend_anomaly_active: false } });
    assert.equal(r.status, 200);
  }
  m.ingest = true;
  // old row beyond 30d (inside 365d) to prove retention window
  D1.db.prepare("INSERT INTO cloud_run_ledger (key_sha256,repo,gross_monthly_usd,recorded_at) VALUES (?,?,?,?)").run(
    crypto.createHash("sha256").update(p.key).digest("hex"), repo, 1, Math.floor(Date.now() / 1000) - 100 * 86400);

  // trends (persisted in D1, not memory: flag is off)
  const tr = await j(await call(env, `/v1/cloud/trends/${repo}`, { key: p.key }));
  assert.equal(tr.points_count, p.days === 30 ? 3 : 4, "retention window " + p.plan);
  m.trends = `${tr.points_count} pts / ${p.days}d window`;

  // dashboard
  const dr = await call(env, "/v1/cloud/dashboard", { key: p.key });
  if (p.plan === "starter") {
    assert.equal(dr.status, 403);
    m.dashboard = "gated (403 pro_plan_required)";
  } else {
    const d = await j(dr);
    assert.ok(d.repos.some((x) => x.repo === repo));
    m.dashboard = "works";
  }

  // share link
  const sh = await j(await call(env, "/v1/cloud/share", { method: "POST", key: p.key, body: { repo, gross_monthly_usd: 120, report_json: { hello: p.plan }, report_html: `<p>${p.plan} report</p>` } }));
  assert.ok(sh.share_url);
  const view = await call(env, new URL(sh.share_url).pathname);
  assert.equal(view.status, 200);
  assert.match(await view.text(), new RegExp(p.plan + " report"));
  assert.deepEqual(await j(await call(env, new URL(sh.json_url).pathname)), { hello: p.plan });
  m.share = "works";

  // repo limit
  const lim = Math.min(p.max, 16);
  for (let i = 2; i <= lim; i++) {
    const r = await call(env, "/v1/cloud/ingest", { method: "POST", key: p.key, body: { repo: `acme/${p.plan}-r${i}`, gross_monthly_usd: 10 } });
    assert.equal(r.status, 200, `repo ${i} within cap`);
  }
  const over = await call(env, "/v1/cloud/ingest", { method: "POST", key: p.key, body: { repo: `acme/${p.plan}-overflow`, gross_monthly_usd: 10 } });
  if (p.max <= 15) {
    assert.equal(over.status, 403);
    assert.equal((await j(over)).error, "repo_limit_reached");
    m.repo_limit = `enforced at ${p.max}`;
  } else {
    assert.equal(over.status, 200);
    m.repo_limit = "unlimited (9999 cap; tested 16 repos OK)";
  }

  // policy + Slack digest payload
  const pol = await call(env, "/v1/cloud/policy", { method: "POST", key: p.key, body: { slack_webhook_url: "https://hooks.slack.test/T/B/X", ...(p.plan === "custom" ? { max_pr_delta_monthly_usd: 5 } : {}) } });
  slackPosts.length = 0;
  const pending = [];
  await worker.scheduled({}, env, { waitUntil: (pr) => pending.push(pr) });
  await Promise.all(pending);
  const mine = slackPosts.filter((s) => s.body.text.includes(`(${p.plan.toUpperCase()})`));
  if (p.plan === "starter") {
    assert.equal(pol.status, 403);
    assert.equal(mine.length, 0);
    m.slack_digest = "not included (policy 403, no digest)";
  } else {
    assert.equal(pol.status, 200);
    assert.equal(mine.length, 1);
    const t = mine[0].body.text;
    assert.match(t, /Weekly Friday FinOps Digest/);
    assert.match(t, /repo\(s\)/);
    assert.ok(mine[0].body.blocks.length >= 2);
    m.slack_digest = "works: " + t.slice(t.indexOf("):") + 3);
  }
  if (p.plan === "custom") {
    const ing = await j(await call(env, "/v1/cloud/ingest", { method: "POST", key: p.key, body: { repo, pr_delta_monthly_usd: 9 } }));
    assert.equal(ing.policy_gate.exceeded, true);
    m.org_policy_gate = "works (exceeded flagged)";
  }
  m.share_badge = "ok";
}

// entitlements survive a cold isolate: only D1/KV hold them (memory store flag is off)
{
  const cold = { MINICI_D1: D1, MINICI_KV: makeKV(), POLAR_ORGANIZATION_ID: "org_test" };
  const me = await j(await call(cold, "/v1/cloud/me", { key: plans[1].key }));
  assert.equal(me.plan, "pro");
  log("PASS: entitlement + ledger resolved from D1 with a fresh KV/isolate state");
}

// ---- D. Badge ----
{
  const badge = async (slug) => (await (await call(env, `/v1/badge/${slug}.svg`)).text());
  ghMode = "static";
  let svg = await badge("facebook/react");
  assert.match(svg, /not synced/);
  assert.doesNotMatch(svg, /\$\d/);
  log("PASS D1: unsynced facebook/react (static-topology guess) => 'not synced', no dollar figure");
  ghMode = "live";
  // fresh env so L2 cache from the static run is not reused
  const env3 = { ...env, MINICI_KV: makeKV(), MINICI_D1: makeD1() };
  svg = await (await call(env3, "/v1/badge/facebook/react.svg")).text();
  const calls = svg.match(/\$[\d.]+\/mo est\./);
  log("badge for run-calibrated unsynced repo: " + (calls ? calls[0] : "(no estimate)"));
  assert.ok(calls, "verified estimate labelled est.");
  svg = await badge("acme/pro-r1");
  assert.match(svg, /\$1[0-9.]+\/mo/);
  assert.doesNotMatch(svg, /est\./);
  log("PASS D2: synced repo shows real ledger figure; run-calibrated unsynced repo labelled 'est.'");
}

// ---- E. Explicit test-only memory store still works behind its flag ----
{
  const memEnv = { MINICI_ALLOW_MEMORY_STORE: "1", MINICI_DEV_TEST_KEY: "MINICI-DEV-KEY-1" };
  const r = await call(memEnv, "/v1/cloud/ingest", { method: "POST", key: "MINICI-DEV-KEY-1", body: { repo: "m/m", gross_monthly_usd: 5 } });
  assert.equal(r.status, 200);
  log("PASS E: memory store only with MINICI_ALLOW_MEMORY_STORE=1");
}

console.log("\nPER-PLAN E2E MATRIX (ingest -> trends -> dashboard -> share -> repo limit -> Friday digest):");
for (const [plan, m] of Object.entries(matrix)) console.log(plan.padEnd(8), JSON.stringify(m));
console.log("\nALL CLOUD E2E CHECKS PASSED");
