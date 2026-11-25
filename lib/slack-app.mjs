// Slack "Add to Slack" (OAuth v2) and per-team bot tokens stored in D1.
// `/slack/install` and `/slack/oauth/callback` are browser redirects, so Slack does not sign them;
// the single-use `state` value (KV, 10 min) is the CSRF check. Signed Slack requests (events,
// commands, interactions) are verified in worker.js before they reach this module.
// Secrets: SLACK_CLIENT_ID, SLACK_CLIENT_SECRET. Bot tokens are never logged or returned.

import { ensureAppTables } from "./app-schema.mjs";

export const SLACK_BOT_SCOPES = ["chat:write", "commands"];
export const SLACK_STATE_TTL_SEC = 10 * 60;

const SLACK_STATE_RE = /^[0-9a-f]{64}$/;

function slackStateKey(state) {
  return `slack-oauth-state:${state}`;
}

function jsonResponse(status, body) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" }
  });
}

export function newSlackOAuthState() {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

// Consumes the state: true only if it was issued by /slack/install and has not been used yet.
async function consumeSlackOAuthState(env, state) {
  if (!SLACK_STATE_RE.test(state)) return false;
  const key = slackStateKey(state);
  const issued = await env.MINICI_KV.get(key);
  if (!issued) return false;
  await env.MINICI_KV.delete(key);
  return true;
}

export async function handleSlackInstall(url, env) {
  if (!env || !env.SLACK_CLIENT_ID || !env.MINICI_KV) {
    return jsonResponse(503, { error: "slack_install_not_configured" });
  }
  const state = newSlackOAuthState();
  await env.MINICI_KV.put(slackStateKey(state), String(Date.now()), { expirationTtl: SLACK_STATE_TTL_SEC });
  const authorize = new URL("https://slack.com/oauth/v2/authorize");
  authorize.searchParams.set("client_id", env.SLACK_CLIENT_ID);
  authorize.searchParams.set("scope", SLACK_BOT_SCOPES.join(","));
  authorize.searchParams.set("redirect_uri", `${url.origin}/slack/oauth/callback`);
  authorize.searchParams.set("state", state);
  return new Response(null, {
    status: 302,
    headers: { location: authorize.toString(), "cache-control": "no-store" }
  });
}

async function saveSlackInstallation(env, row, now) {
  await ensureAppTables(env);
  await env.MINICI_D1.prepare(
    `INSERT INTO slack_installations (team_id, team_name, bot_token, bot_user_id, installer_user_id, scopes, installed_at, updated_at)
     VALUES (?, ?, ?, ?, ?, ?, ?, ?)
     ON CONFLICT(team_id) DO UPDATE SET
       team_name = excluded.team_name,
       bot_token = excluded.bot_token,
       bot_user_id = excluded.bot_user_id,
       installer_user_id = excluded.installer_user_id,
       scopes = excluded.scopes,
       updated_at = excluded.updated_at`
  )
    .bind(row.team_id, row.team_name, row.bot_token, row.bot_user_id, row.installer_user_id, row.scopes, now, now)
    .run();
}

export async function handleSlackOAuthCallback(url, env) {
  if (!env || !env.MINICI_D1 || !env.MINICI_KV || !env.SLACK_CLIENT_ID || !env.SLACK_CLIENT_SECRET) {
    return jsonResponse(503, { error: "slack_install_not_configured" });
  }
  if (url.searchParams.get("error")) {
    return jsonResponse(400, { error: "slack_oauth_denied" });
  }
  const state = url.searchParams.get("state") || "";
  const code = url.searchParams.get("code") || "";
  if (!(await consumeSlackOAuthState(env, state)) || !code) {
    return jsonResponse(400, { error: "invalid_oauth_state" });
  }

  const form = new URLSearchParams({
    client_id: env.SLACK_CLIENT_ID,
    client_secret: env.SLACK_CLIENT_SECRET,
    code,
    redirect_uri: `${url.origin}/slack/oauth/callback`
  });
  const resp = await fetch("https://slack.com/api/oauth.v2.access", {
    method: "POST",
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: form
  }).catch(() => null);
  const data = resp ? await resp.json().catch(() => null) : null;
  if (!data || !data.ok || !data.access_token || !data.team || !data.team.id) {
    return jsonResponse(502, {
      error: "slack_oauth_exchange_failed",
      slack_error: String((data && data.error) || "")
    });
  }

  await saveSlackInstallation(
    env,
    {
      team_id: String(data.team.id),
      team_name: String(data.team.name || ""),
      bot_token: String(data.access_token),
      bot_user_id: String(data.bot_user_id || ""),
      installer_user_id: String((data.authed_user && data.authed_user.id) || ""),
      scopes: String(data.scope || "")
    },
    Math.floor(Date.now() / 1000)
  );
  return new Response(null, { status: 302, headers: { location: "/?slack=installed", "cache-control": "no-store" } });
}

export async function getSlackBotToken(env, teamId) {
  if (!env || !env.MINICI_D1 || !teamId) return null;
  await ensureAppTables(env);
  const row = await env.MINICI_D1.prepare("SELECT bot_token FROM slack_installations WHERE team_id = ?")
    .bind(String(teamId))
    .first();
  return (row && row.bot_token) || null;
}

async function deleteSlackInstallation(env, teamId) {
  await ensureAppTables(env);
  await env.MINICI_D1.prepare("DELETE FROM slack_installations WHERE team_id = ?").bind(teamId).run();
}

// `app_uninstalled` and `tokens_revoked` (bot) remove the team's token. Signature is checked by the caller.
export async function handleSlackLifecycleEvent(body, env) {
  const type = body && body.event && body.event.type;
  const teamId = String((body && body.team_id) || "");
  if (!teamId) return null;
  if (type === "app_uninstalled") {
    await deleteSlackInstallation(env, teamId);
    return { ok: true, handled: "app_uninstalled", team_id: teamId, removed: true };
  }
  if (type === "tokens_revoked") {
    const bot = body.event.tokens && body.event.tokens.bot;
    const botRevoked = Array.isArray(bot) && bot.length > 0;
    if (botRevoked) await deleteSlackInstallation(env, teamId);
    return { ok: true, handled: "tokens_revoked", team_id: teamId, removed: botRevoked };
  }
  return null;
}
