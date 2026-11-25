// GitHub App + Slack "Add to Slack" checks. Outbound GitHub and Slack calls are mocked; D1 and KV are in-memory fakes.
// Run: node tests/test_app_installs.mjs
import { describe, it, beforeEach } from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import worker from "../worker.js";
import { createAppJwt, getInstallationToken, installTokenCacheKey } from "../lib/github-app.mjs";

// ---------- fixtures (generated at runtime; nothing is written to disk) ----------
const { privateKey: pkcs1Pem, publicKey: publicPem } = crypto.generateKeyPairSync("rsa", {
  modulusLength: 2048,
  privateKeyEncoding: { type: "pkcs1", format: "pem" },
  publicKeyEncoding: { type: "spki", format: "pem" }
});
const { privateKey: pkcs8Pem } = crypto.generateKeyPairSync("rsa", {
  modulusLength: 2048,
  privateKeyEncoding: { type: "pkcs8", format: "pem" },
  publicKeyEncoding: { type: "spki", format: "pem" }
});
const GH_SECRET = "test-github-webhook-secret";
const SLACK_SECRET = "test-slack-signing-secret";
const CLIENT_SECRET = "test-slack-client-secret";
const INSTALL_TOKEN = "test-install-token-42";
const TEAM_TOKEN = "test-slack-bot-token";
const TEAM_ID = "T0TEST";
const ctx = { waitUntil: () => {} };

// ---------- in-memory D1 and KV ----------
const PRIMARY_KEYS = {
  github_installations: ["installation_id"],
  github_installation_repos: ["installation_id", "repo_full_name"],
  slack_installations: ["team_id"]
};

function makeD1() {
  const tables = new Map(Object.keys(PRIMARY_KEYS).map((t) => [t, []]));
  const statements = [];

  function run(sql, params) {
    statements.push({ sql, params });
    if (/^CREATE TABLE/.test(sql)) return { changes: 0 };
    const ins = sql.match(/^INSERT INTO (\w+) \(([^)]*)\)/);
    if (ins) {
      const cols = ins[2].split(",").map((c) => c.trim());
      const row = Object.fromEntries(cols.map((c, i) => [c, params[i]]));
      const rows = tables.get(ins[1]);
      const pk = PRIMARY_KEYS[ins[1]];
      const idx = rows.findIndex((r) => pk.every((k) => r[k] === row[k]));
      if (idx >= 0) {
        if (/DO NOTHING/.test(sql)) return { changes: 0 };
        rows[idx] = { ...rows[idx], ...row };
        return { changes: 1 };
      }
      rows.push(row);
      return { changes: 1 };
    }
    const del = sql.match(/^DELETE FROM (\w+) WHERE (.+)$/);
    if (del) {
      const cols = [...del[2].matchAll(/(\w+) = \?/g)].map((m) => m[1]);
      const rows = tables.get(del[1]);
      const keep = rows.filter((r) => !cols.every((c, i) => r[c] === params[i]));
      const changes = rows.length - keep.length;
      tables.set(del[1], keep);
      return { changes };
    }
    throw new Error(`fake D1 does not support: ${sql.slice(0, 60)}`);
  }

  function selectFirst(sql, params) {
    const sel = sql.match(/^SELECT (\w+) FROM (\w+) WHERE (\w+) = \?$/);
    if (!sel) throw new Error(`fake D1 does not support: ${sql.slice(0, 60)}`);
    const row = tables.get(sel[2]).find((r) => r[sel[3]] === params[0]);
    return row ? { [sel[1]]: row[sel[1]] } : null;
  }

  return {
    tables,
    statements,
    prepare(sql) {
      return {
        sql,
        params: [],
        bind(...p) {
          this.params = p;
          return this;
        },
        run: async function () {
          return run(sql, this.params);
        },
        first: async function () {
          statements.push({ sql, params: this.params });
          return selectFirst(sql, this.params);
        }
      };
    },
    async batch(stmts) {
      const out = [];
      for (const s of stmts) out.push(await s.run());
      return out;
    }
  };
}

function makeKV() {
  const data = new Map();
  const ttl = new Map();
  return {
    data,
    ttl,
    async get(k) {
      return data.has(k) ? data.get(k) : null;
    },
    async put(k, v, opts = {}) {
      data.set(k, String(v));
      ttl.set(k, opts.expirationTtl ?? null);
    },
    async delete(k) {
      data.delete(k);
      ttl.delete(k);
    }
  };
}

function makeEnv(extra = {}) {
  return {
    GITHUB_WEBHOOK_SECRET: GH_SECRET,
    GITHUB_APP_ID: "123456",
    GITHUB_APP_PRIVATE_KEY: pkcs1Pem,
    SLACK_SIGNING_SECRET: SLACK_SECRET,
    SLACK_CLIENT_ID: "111.222",
    SLACK_CLIENT_SECRET: CLIENT_SECRET,
    MINICI_KV: makeKV(),
    MINICI_D1: makeD1(),
    ...extra
  };
}

// ---------- outbound fetch mock ----------
let outbound = [];
let mintCount = 0;
let oauthExchangeCount = 0;

function json(obj, status = 200) {
  return new Response(JSON.stringify(obj), { status, headers: { "content-type": "application/json" } });
}

globalThis.fetch = async (url, init = {}) => {
  const u = String(url);
  outbound.push({ url: u, method: init.method || "GET", headers: init.headers || {}, body: init.body || null });
  if (u === "https://api.github.com/app/installations/42/access_tokens") {
    mintCount++;
    return json({ token: INSTALL_TOKEN, expires_at: "2099-01-01T00:00:00Z" }, 201);
  }
  if (u === "https://slack.com/api/oauth.v2.access") {
    oauthExchangeCount++;
    const params = new URLSearchParams(String(init.body));
    if (params.get("code") !== "good-code") return json({ ok: false, error: "invalid_code" });
    return json({
      ok: true,
      access_token: TEAM_TOKEN,
      bot_user_id: "UBOT",
      team: { id: TEAM_ID, name: "Test Team" },
      authed_user: { id: "U1" },
      scope: "chat:write,commands"
    });
  }
  if (u === "https://slack.com/api/chat.postMessage") {
    return json({ ok: true });
  }
  if (u.startsWith("https://api.github.com/repos/demo/app/issues/1/comments") && (init.method || "GET") === "POST") {
    return json({ id: 9001 }, 201);
  }
  if (u.startsWith("https://api.github.com/")) {
    return json({ message: "Not Found" }, 404);
  }
  throw new Error(`unmocked outbound fetch in app install test: ${new URL(u).host}`);
};

function reset() {
  outbound = [];
  mintCount = 0;
  oauthExchangeCount = 0;
}

const call = (req, env) => worker.fetch(req, env, ctx);

// ---------- request builders ----------
function githubRequest(event, body, { secret = GH_SECRET } = {}) {
  const raw = JSON.stringify(body);
  const sig = `sha256=${crypto.createHmac("sha256", secret).update(raw).digest("hex")}`;
  return new Request("https://minici.dev/webhooks/github", {
    method: "POST",
    headers: { "content-type": "application/json", "x-github-event": event, "x-hub-signature-256": sig },
    body: raw
  });
}

function slackRequest(path, raw, { secret = SLACK_SECRET, sig } = {}) {
  const ts = String(Math.floor(Date.now() / 1000));
  const signature = sig ?? `v0=${crypto.createHmac("sha256", secret).update(`v0:${ts}:${raw}`).digest("hex")}`;
  return new Request(`https://minici.dev${path}`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      "x-slack-request-timestamp": ts,
      "x-slack-signature": signature
    },
    body: raw
  });
}

function oauthCallback(params) {
  return new Request(`https://minici.dev/slack/oauth/callback?${new URLSearchParams(params)}`, { method: "GET" });
}

const sender = { login: "demo-admin", type: "User" };

// ---------- tests ----------
describe("GitHub App JWT", () => {
  beforeEach(reset);

  it("is RS256 with iss, iat and exp in the GitHub-allowed window, and verifies against the public key", async () => {
    const now = 1_800_000_000;
    const jwt = await createAppJwt("123456", pkcs1Pem, now);
    const parts = jwt.split(".");
    assert.equal(parts.length, 3, "JWT has three segments");
    const header = JSON.parse(Buffer.from(parts[0], "base64url").toString("utf8"));
    const payload = JSON.parse(Buffer.from(parts[1], "base64url").toString("utf8"));
    assert.deepEqual(header, { alg: "RS256", typ: "JWT" });
    assert.equal(payload.iss, "123456");
    assert.equal(payload.iat, now - 60, "iat is 60 s in the past for clock skew");
    assert.equal(payload.exp, now + 540, "exp is 9 minutes out");
    assert.ok(payload.exp - payload.iat <= 600, "lifetime within GitHub's 10-minute maximum");
    const ok = crypto.verify("RSA-SHA256", Buffer.from(`${parts[0]}.${parts[1]}`), publicPem, Buffer.from(parts[2], "base64url"));
    assert.equal(ok, true, "RS256 signature verifies");
  });

  it("accepts PKCS#8 keys and PKCS#1 keys with escaped newlines (env var form)", async () => {
    const escapedPkcs1 = await createAppJwt("123456", pkcs1Pem.replace(/\n/g, "\\n"), 1_800_000_000);
    const [h1, p1, s1] = escapedPkcs1.split(".");
    assert.equal(crypto.verify("RSA-SHA256", Buffer.from(`${h1}.${p1}`), publicPem, Buffer.from(s1, "base64url")), true);

    const pair = crypto.generateKeyPairSync("rsa", {
      modulusLength: 2048,
      privateKeyEncoding: { type: "pkcs8", format: "pem" },
      publicKeyEncoding: { type: "spki", format: "pem" }
    });
    const jwt8 = await createAppJwt("9", pair.privateKey, 1_800_000_000);
    const [h8, p8, s8] = jwt8.split(".");
    assert.equal(crypto.verify("RSA-SHA256", Buffer.from(`${h8}.${p8}`), pair.publicKey, Buffer.from(s8, "base64url")), true);
  });

  it("returns no installation token when the key is malformed, and makes no GitHub call", async () => {
    const env = makeEnv({ GITHUB_APP_PRIVATE_KEY: "-----BEGIN RSA PRIVATE KEY-----\nnot-base64!!\n-----END RSA PRIVATE KEY-----" });
    const token = await getInstallationToken(env, 42);
    assert.equal(token, null);
    assert.equal(mintCount, 0);
    assert.equal(outbound.length, 0);
  });
});

describe("installation token cache", () => {
  beforeEach(reset);

  it("mints once with least-privilege permissions, caches in KV for 50 minutes, then serves from cache", async () => {
    const env = makeEnv();
    const first = await getInstallationToken(env, 42);
    assert.equal(first, INSTALL_TOKEN);
    assert.equal(mintCount, 1);
    const mint = outbound[0];
    assert.equal(mint.method, "POST");
    assert.deepEqual(JSON.parse(mint.body).permissions, { actions: "read", metadata: "read", pull_requests: "write" });
    assert.match(mint.headers.authorization, /^Bearer [^.]+\.[^.]+\.[^.]+$/, "mint call is authenticated with an app JWT");

    assert.equal(env.MINICI_KV.data.get(installTokenCacheKey(42)), INSTALL_TOKEN);
    const ttl = env.MINICI_KV.ttl.get(installTokenCacheKey(42));
    assert.ok(ttl > 0 && ttl < 55 * 60, `KV TTL ${ttl}s is under 55 minutes`);

    const second = await getInstallationToken(env, 42);
    assert.equal(second, INSTALL_TOKEN);
    assert.equal(mintCount, 1, "second call served from KV, no new mint");
  });

  it("refuses a non-numeric installation id without calling GitHub", async () => {
    assert.equal(await getInstallationToken(makeEnv(), "42/../x"), null);
    assert.equal(outbound.length, 0);
  });

  it("uses the minted token for an @minici reply on a delivery with installation.id", async () => {
    const env = makeEnv();
    const body = {
      action: "created",
      installation: { id: 42 },
      repository: { full_name: "demo/app" },
      issue: { number: 1 },
      sender,
      comment: { body: "@minici breakdown demo/app" }
    };
    const res = await call(githubRequest("issue_comment", body), env);
    assert.equal(res.status, 200);
    const post = outbound.find((c) => c.method === "POST" && c.url.endsWith("/repos/demo/app/issues/1/comments"));
    assert.ok(post, "comment POST sent");
    assert.equal(post.headers.authorization, `Bearer ${INSTALL_TOKEN}`, "comment uses the installation token");
  });
});

describe("GitHub installation rows in D1", () => {
  beforeEach(reset);

  it("installation.created stores the account and its repos, skipping malformed names", async () => {
    const env = makeEnv();
    const body = {
      action: "created",
      installation: { id: 42, account: { login: "demo-org", type: "Organization" } },
      repositories: [{ full_name: "demo-org/app" }, { full_name: "demo-org/api" }, { full_name: "bad name" }],
      sender
    };
    const res = await call(githubRequest("installation", body), env);
    assert.equal(res.status, 200);
    const out = await res.json();
    assert.equal(out.repos, 2);
    const inst = env.MINICI_D1.tables.get("github_installations");
    assert.equal(inst.length, 1);
    assert.deepEqual({ ...inst[0] }, { installation_id: 42, account_login: "demo-org", account_type: "Organization", created_at: inst[0].created_at, updated_at: inst[0].updated_at });
    const repos = env.MINICI_D1.tables.get("github_installation_repos").map((r) => r.repo_full_name).sort();
    assert.deepEqual(repos, ["demo-org/api", "demo-org/app"]);
  });

  it("installation_repositories adds and removes repos", async () => {
    const env = makeEnv();
    await call(
      githubRequest("installation", {
        action: "created",
        installation: { id: 42, account: { login: "demo-org", type: "Organization" } },
        repositories: [{ full_name: "demo-org/app" }],
        sender
      }),
      env
    );
    const res = await call(
      githubRequest("installation_repositories", {
        action: "added",
        installation: { id: 42, account: { login: "demo-org", type: "Organization" } },
        repositories_added: [{ full_name: "demo-org/web" }],
        repositories_removed: [],
        sender
      }),
      env
    );
    assert.equal(res.status, 200);
    await call(
      githubRequest("installation_repositories", {
        action: "removed",
        installation: { id: 42, account: { login: "demo-org", type: "Organization" } },
        repositories_added: [],
        repositories_removed: [{ full_name: "demo-org/app" }],
        sender
      }),
      env
    );
    const repos = env.MINICI_D1.tables.get("github_installation_repos").map((r) => r.repo_full_name);
    assert.deepEqual(repos, ["demo-org/web"]);
  });

  it("installation.deleted removes the install, its repos, and the cached token", async () => {
    const env = makeEnv();
    await call(
      githubRequest("installation", {
        action: "created",
        installation: { id: 42, account: { login: "demo-org", type: "Organization" } },
        repositories: [{ full_name: "demo-org/app" }],
        sender
      }),
      env
    );
    await getInstallationToken(env, 42);
    assert.ok(env.MINICI_KV.data.has(installTokenCacheKey(42)));

    const res = await call(githubRequest("installation", { action: "deleted", installation: { id: 42, account: { login: "demo-org", type: "Organization" } }, sender }), env);
    assert.equal(res.status, 200);
    assert.equal(env.MINICI_D1.tables.get("github_installations").length, 0, "install row removed");
    assert.equal(env.MINICI_D1.tables.get("github_installation_repos").length, 0, "repo rows removed");
    assert.equal(env.MINICI_KV.data.has(installTokenCacheKey(42)), false, "cached token removed");
  });

  it("rejects a delivery with a bad GitHub signature before any D1 write", async () => {
    const env = makeEnv();
    const res = await call(
      githubRequest("installation", { action: "created", installation: { id: 42, account: { login: "x", type: "User" } }, repositories: [], sender }, { secret: "wrong" }),
      env
    );
    assert.equal(res.status, 401);
    assert.equal(env.MINICI_D1.statements.length, 0);
  });
});

describe("Slack Add to Slack (OAuth v2)", () => {
  beforeEach(reset);

  it("/slack/install redirects to Slack with a 10-minute single-use state", async () => {
    const env = makeEnv();
    const res = await call(new Request("https://minici.dev/slack/install", { method: "GET" }), env);
    assert.equal(res.status, 302);
    const loc = new URL(res.headers.get("location"));
    assert.equal(loc.origin + loc.pathname, "https://slack.com/oauth/v2/authorize");
    assert.equal(loc.searchParams.get("client_id"), "111.222");
    assert.equal(loc.searchParams.get("scope"), "chat:write,commands");
    assert.equal(loc.searchParams.get("redirect_uri"), "https://minici.dev/slack/oauth/callback");
    const state = loc.searchParams.get("state");
    assert.match(state, /^[0-9a-f]{64}$/);
    assert.ok(env.MINICI_KV.data.has(`slack-oauth-state:${state}`), "state stored in KV");
    assert.equal(env.MINICI_KV.ttl.get(`slack-oauth-state:${state}`), 600);
  });

  it("/slack/install fails closed without SLACK_CLIENT_ID", async () => {
    const res = await call(new Request("https://minici.dev/slack/install"), makeEnv({ SLACK_CLIENT_ID: "" }));
    assert.equal(res.status, 503);
  });

  it("callback with the issued state exchanges the code, stores the team token, and consumes the state", async () => {
    const env = makeEnv();
    const install = await call(new Request("https://minici.dev/slack/install"), env);
    const state = new URL(install.headers.get("location")).searchParams.get("state");

    const res = await call(oauthCallback({ code: "good-code", state }), env);
    assert.equal(res.status, 302);
    assert.equal(res.headers.get("location"), "/?slack=installed");
    assert.equal(oauthExchangeCount, 1);

    const rows = env.MINICI_D1.tables.get("slack_installations");
    assert.equal(rows.length, 1);
    assert.equal(rows[0].team_id, TEAM_ID);
    assert.equal(rows[0].bot_token, TEAM_TOKEN);
    assert.equal(rows[0].installer_user_id, "U1");
    assert.equal(env.MINICI_KV.data.has(`slack-oauth-state:${state}`), false, "state consumed");

    // Replaying the same callback is rejected and does not exchange the code again.
    const replay = await call(oauthCallback({ code: "good-code", state }), env);
    assert.equal(replay.status, 400);
    assert.equal((await replay.json()).error, "invalid_oauth_state");
    assert.equal(oauthExchangeCount, 1);
  });

  it("rejects a state mismatch, a missing state, and an expired state without calling Slack", async () => {
    const env = makeEnv();
    const forged = "a".repeat(64);
    const cases = [
      { code: "good-code", state: forged },
      { code: "good-code" },
      { code: "good-code", state: "not-hex" }
    ];
    for (const params of cases) {
      const res = await call(oauthCallback(params), env);
      assert.equal(res.status, 400, `rejected ${JSON.stringify(Object.keys(params))}`);
      assert.equal((await res.json()).error, "invalid_oauth_state");
    }

    const install = await call(new Request("https://minici.dev/slack/install"), env);
    const state = new URL(install.headers.get("location")).searchParams.get("state");
    env.MINICI_KV.data.delete(`slack-oauth-state:${state}`); // simulate TTL expiry
    const expired = await call(oauthCallback({ code: "good-code", state }), env);
    assert.equal(expired.status, 400);
    assert.equal(oauthExchangeCount, 0, "Slack never asked to exchange a code");
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 0);
  });

  it("does not store a team when Slack rejects the code", async () => {
    const env = makeEnv();
    const install = await call(new Request("https://minici.dev/slack/install"), env);
    const state = new URL(install.headers.get("location")).searchParams.get("state");
    const res = await call(oauthCallback({ code: "bad-code", state }), env);
    assert.equal(res.status, 502);
    assert.equal((await res.json()).error, "slack_oauth_exchange_failed");
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 0);
  });
});

describe("Slack team token use and removal", () => {
  beforeEach(reset);

  async function installTeam(env) {
    const install = await call(new Request("https://minici.dev/slack/install"), env);
    const state = new URL(install.headers.get("location")).searchParams.get("state");
    await call(oauthCallback({ code: "good-code", state }), env);
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 1);
  }

  it("app_mention replies with the team's bot token", async () => {
    const env = makeEnv();
    await installTeam(env);
    const body = JSON.stringify({
      type: "event_callback",
      team_id: TEAM_ID,
      event: { type: "app_mention", text: "<@UBOT> breakdown demo/app", channel: "C1", ts: "1.0" }
    });
    const res = await call(slackRequest("/slack/events", body), env);
    assert.equal(res.status, 200);
    const post = outbound.find((c) => c.url === "https://slack.com/api/chat.postMessage");
    assert.ok(post, "chat.postMessage called");
    assert.equal(post.headers.authorization, `Bearer ${TEAM_TOKEN}`);
  });

  it("app_mention from a team that never installed posts nothing (no cross-workspace token)", async () => {
    const env = makeEnv();
    const body = JSON.stringify({
      type: "event_callback",
      team_id: "T_OTHER",
      event: { type: "app_mention", text: "<@UBOT> breakdown demo/app", channel: "C1", ts: "1.0" }
    });
    await call(slackRequest("/slack/events", body), env);
    assert.equal(outbound.some((c) => c.url === "https://slack.com/api/chat.postMessage"), false);
  });

  it("app_uninstalled removes the team row", async () => {
    const env = makeEnv();
    await installTeam(env);
    const body = JSON.stringify({ type: "event_callback", team_id: TEAM_ID, event: { type: "app_uninstalled" } });
    const res = await call(slackRequest("/slack/events", body), env);
    assert.equal(res.status, 200);
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 0);
  });

  it("tokens_revoked with a revoked bot token removes the team row", async () => {
    const env = makeEnv();
    await installTeam(env);
    const body = JSON.stringify({
      type: "event_callback",
      team_id: TEAM_ID,
      event: { type: "tokens_revoked", tokens: { oauth: ["U1"], bot: ["UBOT"] } }
    });
    await call(slackRequest("/slack/events", body), env);
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 0);
  });

  it("rejects a bad Slack signature on events and leaves the team row in place", async () => {
    const env = makeEnv();
    await installTeam(env);
    const body = JSON.stringify({ type: "event_callback", team_id: TEAM_ID, event: { type: "app_uninstalled" } });
    const res = await call(slackRequest("/slack/events", body, { secret: "wrong" }), env);
    assert.equal(res.status, 401);
    assert.equal(env.MINICI_D1.tables.get("slack_installations").length, 1, "row kept");
  });

  it("rejects a bad Slack signature on slash commands and interactions", async () => {
    const env = makeEnv();
    const cmd = await call(slackRequest("/slack/command", "text=breakdown+demo%2Fapp", { sig: "v0=00" }), env);
    assert.equal(cmd.status, 401);
    const act = await call(slackRequest("/slack/interactions", "payload=%7B%7D", { sig: "v0=00" }), env);
    assert.equal(act.status, 401);
  });
});
