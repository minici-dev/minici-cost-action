import assert from "node:assert/strict";
import crypto from "node:crypto";
import worker from "../worker.js";

const calls = [];
let failLinearProvision = false;
globalThis.fetch = async (input, init = {}) => {
  const url = String(input);
  calls.push({ url, init });
  if (url === "https://slack.com/api/oauth.v2.access") {
    return Response.json({
      ok: true,
      access_token: "xoxb-test-token-123",
      team: { id: "T01234567", name: "Example <Workspace>" }
    });
  }
  if (url === "https://api.linear.app/oauth/token") {
    return Response.json({
      access_token: "linear-access-token",
      organizationId: "linear-workspace-123",
      organizationName: "Linear Workspace"
    });
  }
  if (url === "https://api.linear.app/graphql") {
    const body = JSON.parse(init.body);
    if (body.query.includes("WebhookCreate")) {
      assert.equal(body.variables.input.url, "https://edge.minici.dev/webhooks/linear");
      assert.deepEqual(body.variables.input.resourceTypes, ["Issue"]);
      assert.match(body.variables.input.secret, /^[a-f0-9]{64}$/);
      return Response.json({
        data: { webhookCreate: { success: true, webhook: { id: "linear-webhook-123" } } }
      });
    }
    if (body.query.includes("webhookDelete")) {
      return Response.json({ data: { webhookDelete: { success: true } } });
    }
    throw new Error("Unexpected Linear GraphQL operation");
  }
  if (url === "https://edge.minici.dev/internal/provision/slack") {
    return new Response("{}", { status: 200 });
  }
  if (url === "https://edge.minici.dev/internal/provision/linear") {
    if (failLinearProvision) return new Response("failed", { status: 503 });
    return new Response("{}", { status: 200 });
  }
  if (url === "https://edge.minici.dev/internal/provision/github") {
    return new Response("{}", { status: 200 });
  }
  throw new Error(`Unexpected outbound URL: ${url}`);
};

const env = {
  MINICI_PUBLIC_URL: "https://minici.dev",
  EDGE_PROVISION_URL: "https://edge.minici.dev",
  PROVISION_SECRET: "test-provision-secret-which-is-long-enough",
  SLACK_CLIENT_ID: "slack-client-id",
  SLACK_CLIENT_SECRET: "slack-client-secret",
  LINEAR_CLIENT_ID: "linear-client-id",
  LINEAR_CLIENT_SECRET: "linear-client-secret",
  GITHUB_APP_SLUG: "minici-cost",
  GITHUB_APP_ID: "12345",
  GITHUB_APP_PRIVATE_KEY: "-----BEGIN PRIVATE KEY-----\ntest-only\n-----END PRIVATE KEY-----"
};
const ctx = { waitUntil: () => {} };

function stateCookie(response, provider) {
  const setCookie = response.headers.get("set-cookie") || "";
  const match = setCookie.match(new RegExp(`__Host-minici-oauth-${provider}=([a-f0-9]{64})`));
  assert.ok(match, `${provider} state cookie must be set`);
  assert.match(setCookie, /HttpOnly/);
  assert.match(setCookie, /Secure/);
  assert.match(setCookie, /SameSite=Lax/);
  assert.match(setCookie, /Path=\//);
  return match[1];
}

async function callback(provider, state, query, activeEnv = env, cookieStateValue = state) {
  return worker.fetch(
    new Request(`https://minici.dev/oauth/${provider}/callback?state=${state}&${query}`, {
      headers: { cookie: `__Host-minici-oauth-${provider}=${cookieStateValue}` }
    }),
    activeEnv,
    ctx
  );
}

async function verifyProvisionSignature(call) {
  const { init } = call;
  const headers = new Headers(init.headers);
  const timestamp = headers.get("x-provision-timestamp");
  const nonce = headers.get("x-provision-nonce");
  const signature = headers.get("x-provision-signature");
  assert.match(nonce || "", /^[a-f0-9]{48}$/);
  assert.ok(Math.abs(Math.floor(Date.now() / 1000) - Number(timestamp)) <= 60);
  const expected = `sha384=${crypto
    .createHmac("sha384", env.PROVISION_SECRET)
    .update(`${timestamp}:${nonce}:${init.body}`)
    .digest("hex")}`;
  assert.equal(signature, expected);
}

async function runTests() {
  {
    const response = await worker.fetch(
      new Request("https://minici.dev/oauth/slack/start"),
      env,
      ctx
    );
    assert.equal(response.status, 302);
    const location = new URL(response.headers.get("location"));
    assert.equal(location.origin, "https://slack.com");
    assert.equal(location.pathname, "/oauth/v2/authorize");
    assert.equal(location.searchParams.get("redirect_uri"), "https://minici.dev/oauth/slack/callback");
    assert.match(location.searchParams.get("scope"), /chat:write/);
    const state = stateCookie(response, "slack");

    const rejected = await callback("slack", state, "code=bad", env, "0".repeat(64));
    assert.equal(rejected.status, 400);
    assert.equal(calls.length, 0, "state mismatch must not exchange credentials");

    const connected = await callback("slack", state, "code=single-use-code");
    assert.equal(connected.status, 200);
    assert.match(await connected.text(), /@minici is connected to Example &lt;Workspace&gt;/);
    assert.match(connected.headers.get("set-cookie") || "", /Max-Age=0/);

    const provision = calls.find((call) =>
      call.url.endsWith("/internal/provision/slack")
    );
    assert.ok(provision);
    await verifyProvisionSignature(provision);
    const payload = JSON.parse(provision.init.body);
    assert.equal(payload.team_id, "T01234567");
    assert.equal(payload.bot_token, "xoxb-test-token-123");
    assert.equal(new Headers(provision.init.headers).get("content-type"), "application/json");
  }

  {
    const response = await worker.fetch(
      new Request("https://minici.dev/oauth/linear/start"),
      env,
      ctx
    );
    assert.equal(response.status, 302);
    const location = new URL(response.headers.get("location"));
    assert.equal(location.origin, "https://linear.app");
    assert.equal(location.searchParams.get("scope"), "read,write");
    const state = stateCookie(response, "linear");
    const connected = await callback("linear", state, "code=linear-code");
    assert.equal(connected.status, 200);
    assert.match(await connected.text(), /Linear Workspace/);
    const provision = calls.find((call) =>
      call.url.endsWith("/internal/provision/linear")
    );
    assert.ok(provision);
    await verifyProvisionSignature(provision);
    const payload = JSON.parse(provision.init.body);
    assert.equal(payload.workspace_id, "linear-workspace-123");
    assert.equal(payload.access_token, "linear-access-token");
    assert.match(payload.webhook_secret, /^[a-f0-9]{64}$/);
  }

  {
    const start = await worker.fetch(
      new Request("https://minici.dev/oauth/linear/start"),
      env,
      ctx
    );
    const state = stateCookie(start, "linear");
    failLinearProvision = true;
    const failure = await callback("linear", state, "code=linear-code");
    failLinearProvision = false;
    assert.equal(failure.status, 502);
    assert.ok(
      calls.some(
        (call) =>
          call.url === "https://api.linear.app/graphql" &&
          JSON.parse(call.init.body).query.includes("webhookDelete")
      ),
      "failed provisioning removes the newly-created Linear webhook"
    );
  }

  {
    const response = await worker.fetch(
      new Request("https://minici.dev/oauth/github/start"),
      env,
      ctx
    );
    assert.equal(response.status, 302);
    const location = new URL(response.headers.get("location"));
    assert.equal(location.origin, "https://github.com");
    assert.equal(location.pathname, "/apps/minici-cost/installations/new");
    const state = stateCookie(response, "github");
    const connected = await callback("github", state, "installation_id=987654");
    assert.equal(connected.status, 200);
    assert.match(await connected.text(), /GitHub account/);
    const provision = calls.find((call) =>
      call.url.endsWith("/internal/provision/github")
    );
    assert.ok(provision);
    await verifyProvisionSignature(provision);
    const payload = JSON.parse(provision.init.body);
    assert.equal(payload.installation_id, "987654");
    assert.equal(payload.app_id, "12345");
    assert.match(payload.private_key, /BEGIN PRIVATE KEY/);
  }

  {
    const missingConfig = await worker.fetch(
      new Request("https://minici.dev/oauth/slack/start"),
      {},
      ctx
    );
    assert.equal(missingConfig.status, 503);
    const unsupportedMethod = await worker.fetch(
      new Request("https://minici.dev/oauth/slack/start", { method: "POST" }),
      env,
      ctx
    );
    assert.equal(unsupportedMethod.status, 405);
  }

  console.log("✅ ALL OAUTH WORKER TESTS PASSED (Slack, Linear, GitHub, state validation, signed provisioning)");
}

await runTests();
