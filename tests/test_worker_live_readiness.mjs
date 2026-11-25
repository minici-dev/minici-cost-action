// Pre-live readiness checks for the Slack app and GitHub App routes.
// Fully local: outbound fetch is stubbed and any unmocked host throws, so no real Slack/GitHub traffic happens.
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import worker from "../worker.js";

const hmacHex = (secret, payload) => crypto.createHmac("sha256", secret).update(payload).digest("hex");

const outbound = [];
globalThis.fetch = async (url, init = {}) => {
  const u = String(url);
  outbound.push({ url: u, method: init.method || "GET", headers: init.headers || {}, body: init.body || null });
  if (u.startsWith("https://api.github.com/repos/demo/app/issues/42/comments")) {
    return new Response(JSON.stringify({ id: 555001 }), { status: 201 });
  }
  if (u.startsWith("https://api.github.com/")) {
    return new Response(JSON.stringify({ message: "Not Found" }), { status: 404 });
  }
  throw new Error(`unmocked outbound fetch in readiness test: ${new URL(u).host}`);
};

const GH_SECRET = "gh_live_check_secret";
const SLACK_SECRET = "slack_live_check_secret";
const env = {
  GITHUB_WEBHOOK_SECRET: GH_SECRET,
  GITHUB_APP_TOKEN: "ghs_readiness_placeholder",
  SLACK_SIGNING_SECRET: SLACK_SECRET
};
const ctx = { waitUntil: () => {} };
const call = (req, e = env) => worker.fetch(req, e, ctx);

// ---------- helpers ----------
function slackRequest(path, rawBody, { secret = SLACK_SECRET, tsSec = Math.floor(Date.now() / 1000), sig } = {}) {
  const ts = String(tsSec);
  const signature = sig ?? `v0=${hmacHex(secret, `v0:${ts}:${rawBody}`)}`;
  return new Request(`https://minici.dev${path}`, {
    method: "POST",
    headers: {
      "content-type": "application/x-www-form-urlencoded",
      "x-slack-request-timestamp": ts,
      "x-slack-signature": signature
    },
    body: rawBody
  });
}

function githubRequest(event, obj, { secret = GH_SECRET, sig, extra = {} } = {}) {
  const raw = JSON.stringify(obj);
  const headers = { "content-type": "application/json", "x-github-event": event, ...extra };
  if (sig !== undefined) headers["x-hub-signature-256"] = sig;
  else if (secret) headers["x-hub-signature-256"] = `sha256=${hmacHex(secret, raw)}`;
  return new Request("https://minici.dev/webhooks/github", { method: "POST", headers, body: raw });
}

const repo = { full_name: "demo/app", private: false, default_branch: "main" };
const sender = { login: "alice", type: "User" };

async function json(res) {
  return res.json();
}

async function runTests() {
  // ---------- A. Slack request-signature verification ----------
  {
    const body = new URLSearchParams({ command: "/minici", text: "breakdown demo/app", user_name: "alice" }).toString();
    const ok = await call(slackRequest("/slack/command", body));
    assert.equal(ok.status, 200, "A1 valid Slack signature must pass");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "breakdown demo/app" }).toString();
    const res = await call(slackRequest("/slack/command", body, { secret: "wrong_secret" }));
    assert.equal(res.status, 401, "A2 wrong signing secret must be rejected");
    assert.equal((await json(res)).error, "invalid_slack_signature");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "breakdown demo/app" }).toString();
    const stale = Math.floor(Date.now() / 1000) - 400;
    const res = await call(slackRequest("/slack/command", body, { tsSec: stale }));
    assert.equal(res.status, 401, "A3 replayed timestamp older than 5 min must be rejected");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "breakdown demo/app" }).toString();
    const future = Math.floor(Date.now() / 1000) + 400;
    const res = await call(slackRequest("/slack/command", body, { tsSec: future }));
    assert.equal(res.status, 401, "A4 timestamp more than 5 min in the future must be rejected");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "breakdown demo/app" }).toString();
    const edge = Math.floor(Date.now() / 1000) - 240;
    const res = await call(slackRequest("/slack/command", body, { tsSec: edge }));
    assert.equal(res.status, 200, "A5 timestamp inside the 5 min window must pass");
  }
  {
    const body = "text=breakdown+demo%2Fapp";
    const req = new Request("https://minici.dev/slack/command", {
      method: "POST",
      headers: { "content-type": "application/x-www-form-urlencoded" },
      body
    });
    const res = await call(req);
    assert.equal(res.status, 401, "A6 missing signature headers must be rejected");
  }
  {
    const body = "text=breakdown+demo%2Fapp";
    const tampered = slackRequest("/slack/command", body);
    const res = await call(slackRequest("/slack/command", body + "&extra=1", { sig: tampered.headers.get("x-slack-signature") }));
    assert.equal(res.status, 401, "A7 body changed after signing must be rejected");
  }
  {
    const body = "text=breakdown+demo%2Fapp";
    const noSecretEnv = { ...env, SLACK_SIGNING_SECRET: undefined };
    const res = await call(slackRequest("/slack/command", body), noSecretEnv);
    assert.equal(res.status, 401, "A8 no signing secret configured must fail closed");
  }

  // ---------- B. Slash command parsing and response blocks ----------
  {
    const body = new URLSearchParams({ command: "/minici", text: "shrink demo/app" }).toString();
    const res = await call(slackRequest("/slack/command", body));
    const payload = await json(res);
    assert.equal(payload.response_type, "in_channel");
    assert.ok(Array.isArray(payload.blocks) && payload.blocks.length >= 2, "B1 blocks present");
    assert.equal(payload.blocks[0].type, "header");
    assert.ok(payload.blocks[0].text.text.length <= 150, "B1 header within Slack 150-char limit");
    const actions = payload.blocks.find((b) => b.type === "actions");
    assert.ok(actions, "B1 interactive actions row present");
    assert.deepEqual(
      actions.elements.map((e) => e.action_id),
      ["minici_action_shrink", "minici_action_accelerate", "minici_action_arm64"]
    );
    assert.ok(actions.elements.every((e) => e.value === "demo/app"), "B1 buttons carry the target repo");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "" }).toString();
    const payload = await json(await call(slackRequest("/slack/command", body)));
    assert.equal(payload.response_type, "in_channel");
    assert.match(payload.blocks[0].text.text, /breakdown/i, "B2 empty text defaults to breakdown");
  }
  {
    const body = new URLSearchParams({ command: "/minici", text: "permissions" }).toString();
    const payload = await json(await call(slackRequest("/slack/command", body)));
    assert.match(payload.text, /Least-Privilege/, "B3 permissions receipt");
    assert.equal(payload.blocks.length, 2, "B3 static receipt has header + fields only");
  }
  {
    // Slack app_mention on /slack/events: mention token stripped, reply preview returned, no bot token => no chat.postMessage
    const event = { type: "app_mention", text: "<@U0BOT> shrink demo/app", channel: "C0TEST", ts: "1.2" };
    const raw = JSON.stringify({ type: "event_callback", event });
    const payload = await json(await call(slackRequest("/slack/events", raw)));
    assert.equal(payload.ok, true);
    assert.match(payload.preview.blocks[0].text.text, /SHRINK/);
    assert.ok(!outbound.some((c) => c.url.startsWith("https://slack.com/")), "B4 no Slack API call without SLACK_BOT_TOKEN");
  }
  {
    const raw = JSON.stringify({ type: "url_verification", challenge: "abc123" });
    const res = await call(slackRequest("/slack/events", raw));
    assert.equal((await json(res)).challenge, "abc123", "B5 url_verification echoes challenge after signature check");
  }

  // ---------- C. GitHub App webhook signature (X-Hub-Signature-256) ----------
  const prose = { action: "created", sender, repository: repo, issue: { number: 42 }, comment: { body: "@minici shrink demo/app" } };
  {
    const res = await call(githubRequest("issue_comment", prose));
    assert.equal(res.status, 200, "C1 valid signature accepted");
    const payload = await json(res);
    assert.equal(payload.handled, "issue_comment");
    assert.equal(payload.posted_comment_id, 555001, "C1 PR comment id returned from mocked GitHub API");
  }
  {
    const res = await call(githubRequest("issue_comment", prose, { secret: "not_the_secret" }));
    assert.equal(res.status, 401, "C2 wrong secret rejected");
    assert.equal((await json(res)).error, "invalid_github_webhook_signature");
  }
  {
    const res = await call(githubRequest("issue_comment", prose, { sig: "" }));
    assert.equal(res.status, 401, "C3 empty signature rejected");
  }
  {
    const raw = JSON.stringify(prose);
    const res = await call(githubRequest("issue_comment", prose, { sig: `sha1=${hmacHex(GH_SECRET, raw)}` }));
    assert.equal(res.status, 401, "C4 legacy sha1 signature header is not accepted");
  }
  {
    // Fail-closed: no secret configured => unsigned deliveries are refused
    const res = await call(githubRequest("issue_comment", prose, { sig: "" }), { ...env, GITHUB_WEBHOOK_SECRET: undefined });
    assert.equal(res.status, 401, "C5 missing GITHUB_WEBHOOK_SECRET must fail closed");
  }
  {
    const res = await call(
      githubRequest("issue_comment", prose, { sig: "" }),
      { ...env, GITHUB_WEBHOOK_SECRET: undefined, ALLOW_UNSIGNED_GITHUB_DEV: "true" }
    );
    assert.equal(res.status, 200, "C6 explicit local dev flag allows unsigned delivery");
  }

  // ---------- D. Bot loop guard and mention parsing ----------
  {
    const bot = { ...prose, sender: { login: "minici-bot[bot]", type: "Bot" } };
    const payload = await json(await call(githubRequest("issue_comment", bot)));
    assert.equal(payload.reason, "bot_author_loop_guard", "D1 bot-authored comment ignored");
  }
  {
    const quoted = { ...prose, comment: { body: "`@minici shrink demo/app`" } };
    const payload = await json(await call(githubRequest("issue_comment", quoted)));
    assert.equal(payload.reason, "no_direct_at_minici_mention", "D2 backtick-quoted mention ignored");
  }
  {
    const quoted = { ...prose, comment: { body: "> @minici shrink demo/app" } };
    const payload = await json(await call(githubRequest("issue_comment", quoted)));
    assert.equal(payload.reason, "no_direct_at_minici_mention", "D3 blockquoted mention ignored");
  }

  // ---------- E. Installation events ----------
  {
    const inst = {
      action: "created",
      installation: { id: 1, account: { login: "demo" } },
      repositories: [{ full_name: "demo/app" }],
      sender
    };
    const before = outbound.length;
    const res = await call(githubRequest("installation", inst));
    // Installs are stored in D1; without the binding the delivery fails closed (503) and nothing is written.
    assert.equal(res.status, 503, "E1 installation.created needs D1 (fail closed without it)");
    assert.equal((await json(res)).error, "cloud_storage_not_configured", "E1 storage error reported");
    assert.equal(outbound.length, before, "E1 no GitHub API calls on installation event");
  }
  {
    const inst = { action: "deleted", installation: { id: 1 }, sender };
    const res = await call(githubRequest("installation", inst));
    assert.equal(res.status, 503, "E2 installation.deleted needs D1 (fail closed without it)");
  }
  {
    const res = await call(githubRequest("installation", { action: "created", installation: { id: 1 } }, { secret: "bad" }));
    assert.equal(res.status, 401, "E3 unsigned/bad installation delivery rejected");
  }

  // ---------- F. check_run and pull_request payloads ----------
  {
    const cr = { action: "completed", sender, repository: repo, check_run: { id: 9, name: "ci", conclusion: "success", head_sha: "abc" } };
    const payload = await json(await call(githubRequest("check_run", cr)));
    assert.equal(payload.ok, true);
    assert.equal(payload.refreshed_repo, "demo/app", "F1 check_run refreshes report cache for its repo");
  }
  {
    const pr = { action: "opened", sender, repository: repo, number: 7, pull_request: { number: 7, head: { sha: "abc" } } };
    const payload = await json(await call(githubRequest("pull_request", pr)));
    assert.equal(payload.handled, "pull_request", "F2 pull_request opened handled");
    assert.equal(payload.refreshed_repo, "demo/app");
    assert.equal(payload.slack_threshold_alert_sent, false, "F2 no Slack alert without SLACK_WEBHOOK_URL");
    assert.ok(!outbound.some((c) => c.url.includes("hooks.slack.com")), "F2 no Slack webhook call");
  }

  // ---------- G. Outbound authorization sanity (no secrets in URLs, bearer only on GitHub API) ----------
  {
    const commentCalls = outbound.filter((c) => c.url.includes("/issues/42/comments"));
    assert.ok(commentCalls.length >= 1, "G1 PR comment POST issued");
    for (const c of commentCalls) {
      assert.equal(c.method, "POST");
      assert.equal(c.headers.authorization, `Bearer ${env.GITHUB_APP_TOKEN}`, "G1 bearer uses GITHUB_APP_TOKEN");
      assert.ok(!c.url.includes(env.GITHUB_APP_TOKEN), "G1 token never in URL");
    }
  }

  // ---------- G2. Linear webhook fail-closed ----------
  {
    const linBody = JSON.stringify({ type: "Comment", data: { body: "no invocation here" } });
    const linEnv = { LINEAR_WEBHOOK_SECRET: "linear_check_secret" };
    const linReq = (headers = {}, raw = linBody) =>
      new Request("https://minici.dev/webhooks/linear", { method: "POST", headers: { "content-type": "application/json", ...headers }, body: raw });
    const sigOf = (secret, raw = linBody) => crypto.createHmac("sha256", secret).update(raw).digest("hex");

    const unsignedNoSecret = await call(linReq(), {});
    assert.equal(unsignedNoSecret.status, 401, "L1 unsigned Linear request with no secret must fail closed");
    assert.equal((await json(unsignedNoSecret)).error, "invalid_linear_webhook_signature");

    const unsignedWithSecret = await call(linReq(), linEnv);
    assert.equal(unsignedWithSecret.status, 401, "L2 unsigned Linear request with secret must be 401");

    const wrongSig = await call(linReq({ "linear-signature": sigOf("wrong") }), linEnv);
    assert.equal(wrongSig.status, 401, "L3 wrong Linear signature must be 401");

    const devOpen = await call(linReq(), { ...linEnv, LINEAR_WEBHOOK_SECRET: "", ALLOW_UNSIGNED_LINEAR_DEV: "true" });
    assert.equal(devOpen.status, 200, "L4 explicit ALLOW_UNSIGNED_LINEAR_DEV=true allows unsigned dev calls");

    const signed = await call(linReq({ "linear-signature": sigOf(linEnv.LINEAR_WEBHOOK_SECRET) }), linEnv);
    assert.equal(signed.status, 200, "L5 valid Linear signature passes");
    assert.equal((await json(signed)).reason, "no_minici_invocation");
  }

  // ---------- G3. Slack interactive buttons (/slack/interactions) ----------
  {
    const interactionBody = (actionId, value = "demo/app") =>
      new URLSearchParams({
        payload: JSON.stringify({
          type: "block_actions",
          user: { username: "alice" },
          actions: [{ action_id: actionId, value }],
          response_url: "https://example.invalid/not-slack"
        })
      }).toString();

    const ack = await call(slackRequest("/slack/interactions", interactionBody("minici_action_ack_spike")));
    assert.equal(ack.status, 200, "I1 signed ack button must return 200");
    const ackJson = await json(ack);
    assert.equal(ackJson.ok, true);
    assert.equal(ackJson.action_id, "minici_action_ack_spike");
    assert.equal(ackJson.repo, "demo/app");
    assert.equal(ackJson.reply.response_type, "in_channel");
    assert.equal(ackJson.reply.text, "CI spend delta on demo/app acknowledged by @alice.", "I1 ack text names repo and actor");
    assert.ok(!outbound.some((c) => c.url.startsWith("https://example.invalid")), "I1 non-Slack response_url is never fetched");

    const badSig = await call(slackRequest("/slack/interactions", interactionBody("minici_action_ack_spike"), { secret: "not_the_signing_secret" }));
    assert.equal(badSig.status, 401, "I2 bad Slack signature on interactions must be 401");
    assert.equal((await json(badSig)).error, "invalid_slack_signature");

    const noSig = await call(slackRequest("/slack/interactions", interactionBody("minici_action_ack_spike"), { sig: "" }));
    assert.equal(noSig.status, 401, "I3 empty signature header must be 401");
  }

  // ---------- H. Canonical https://minici.dev URLs ----------
  {
    const readJson = (rel) => JSON.parse(fs.readFileSync(new URL(rel, import.meta.url), "utf8").replace(/\{\{MINICI_API_URL\}\}/g, "https://minici.dev"));
    const collectUrls = (node, out = []) => {
      if (typeof node === "string") {
        if (/^(https?:)?\/\//.test(node) || /^[a-z]+:\/\//i.test(node)) out.push(node);
      } else if (node && typeof node === "object") {
        for (const v of Object.values(node)) collectUrls(v, out);
      }
      return out;
    };
    const slack = readJson("../integrations/slack-app-manifest.json");
    const github = readJson("../integrations/github-app-manifest.json");
    for (const u of [...collectUrls(slack), ...collectUrls(github)]) {
      assert.ok(u === "https://minici.dev" || u.startsWith("https://minici.dev/"), `H1 manifest URL must be https://minici.dev: ${u}`);
    }
    assert.equal(slack.features.slash_commands[0].url, "https://minici.dev/slack/command", "H2 slash command hits command route");
    assert.equal(slack.settings.interactivity.request_url, "https://minici.dev/slack/interactions", "H2 interactivity hits interactions route");
    assert.equal(github.hook_attributes.url, "https://minici.dev/webhooks/github", "H3 GitHub App webhook URL");
    assert.equal(github.url, "https://minici.dev", "H3 GitHub App homepage URL");
    assert.equal(github.redirect_url, "https://minici.dev/?github_app=registered", "H3 GitHub App redirect URL");

    const setup = fs.readFileSync(new URL("../web/setup-github-app.html", import.meta.url), "utf8");
    assert.match(setup, /const MINICI_API_URL = "https:\/\/minici\.dev";/, "H4 setup page origin is https://minici.dev");
  }

  console.log("✅ ALL LIVE-READINESS CHECKS PASSED (Slack signatures & replay window, slash command blocks, GitHub HMAC fail-closed, installation, check_run/PR payloads, https://minici.dev URLs)");
}

await runTests();
