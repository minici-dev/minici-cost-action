// GitHub App auth: RS256 app JWT (WebCrypto), per-installation access tokens cached in KV,
// and installation rows in D1 from `installation` / `installation_repositories` webhooks.
// Secrets: GITHUB_APP_ID, GITHUB_APP_PRIVATE_KEY (PEM, PKCS#1 or PKCS#8). Never logged or returned.

import { ensureAppTables } from "./app-schema.mjs";

// Least privilege: the only grants the Worker needs (`@minici` comments, PR context, Actions cost data).
export const GITHUB_APP_PERMISSIONS = Object.freeze({
  actions: "read",
  metadata: "read",
  pull_requests: "write"
});

// GitHub installation tokens last 60 minutes. Cache for 50 so a cached token is never near expiry.
export const INSTALL_TOKEN_CACHE_TTL_SEC = 50 * 60;

const REPO_FULL_NAME_RE = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/;
const encoder = new TextEncoder();

export function installTokenCacheKey(installationId) {
  return `gh-app:install-token:${installationId}`;
}

function bytesToB64url(bytes) {
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function jsonToB64url(obj) {
  return bytesToB64url(encoder.encode(JSON.stringify(obj)));
}

// Minimal DER writer: only what is needed to wrap a PKCS#1 key in a PKCS#8 envelope.
function derLength(n) {
  if (n < 0x80) return [n];
  const bytes = [];
  for (let x = n; x > 0; x >>= 8) bytes.unshift(x & 0xff);
  return [0x80 | bytes.length, ...bytes];
}

function derTlv(tag, content) {
  const len = derLength(content.length);
  const out = new Uint8Array(1 + len.length + content.length);
  out[0] = tag;
  out.set(len, 1);
  out.set(content, 1 + len.length);
  return out;
}

function concatBytes(parts) {
  const total = parts.reduce((n, p) => n + p.length, 0);
  const out = new Uint8Array(total);
  let off = 0;
  for (const p of parts) {
    out.set(p, off);
    off += p.length;
  }
  return out;
}

// rsaEncryption OID (1.2.840.113549.1.1.1) + NULL parameters
const RSA_ALGORITHM_IDENTIFIER = derTlv(
  0x30,
  concatBytes([
    derTlv(0x06, Uint8Array.from([0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01])),
    derTlv(0x05, new Uint8Array(0))
  ])
);

// GitHub downloads keys as PKCS#1 ("BEGIN RSA PRIVATE KEY"); WebCrypto only imports PKCS#8.
// Env values often hold "\n" escapes, so those are normalised first.
export function pemToPkcs8Der(privateKeyPem) {
  const pem = String(privateKeyPem || "").replace(/\\n/g, "\n").trim();
  const base64 = pem.replace(/-----[^-]+-----/g, "").replace(/\s+/g, "");
  const der = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
  if (pem.includes("BEGIN RSA PRIVATE KEY")) {
    return derTlv(
      0x30,
      concatBytes([derTlv(0x02, Uint8Array.of(0)), RSA_ALGORITHM_IDENTIFIER, derTlv(0x04, der)])
    );
  }
  return der;
}

async function importAppPrivateKey(privateKeyPem) {
  return crypto.subtle.importKey(
    "pkcs8",
    pemToPkcs8Der(privateKeyPem),
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["sign"]
  );
}

// App JWT: iat 60 s in the past for clock skew, exp 9 min out (GitHub maximum is 10 min).
export async function createAppJwt(appId, privateKeyPem, nowSec = Math.floor(Date.now() / 1000)) {
  const header = jsonToB64url({ alg: "RS256", typ: "JWT" });
  const payload = jsonToB64url({ iat: nowSec - 60, exp: nowSec + 540, iss: String(appId) });
  const signingInput = `${header}.${payload}`;
  const key = await importAppPrivateKey(privateKeyPem);
  const sig = await crypto.subtle.sign("RSASSA-PKCS1-v1_5", key, encoder.encode(signingInput));
  return `${signingInput}.${bytesToB64url(new Uint8Array(sig))}`;
}

// Installation token for one webhook installation.id. KV hit first; otherwise mint with the App JWT.
// Returns null when the App is not configured or GitHub refuses, so callers skip the API call.
export async function getInstallationToken(env, installationId) {
  const id = String(installationId || "");
  if (!/^\d+$/.test(id) || !env) return null;
  const kv = env.MINICI_KV;
  if (kv) {
    const cached = await kv.get(installTokenCacheKey(id));
    if (cached) return cached;
  }
  if (!env.GITHUB_APP_ID || !env.GITHUB_APP_PRIVATE_KEY) return null;

  let jwt;
  try {
    jwt = await createAppJwt(env.GITHUB_APP_ID, env.GITHUB_APP_PRIVATE_KEY);
  } catch {
    return null;
  }
  const apiBase = String(env.GITHUB_API_URL || "https://api.github.com").replace(/\/+$/, "");
  const resp = await fetch(`${apiBase}/app/installations/${id}/access_tokens`, {
    method: "POST",
    headers: {
      accept: "application/vnd.github+json",
      authorization: `Bearer ${jwt}`,
      "x-github-api-version": "2022-11-28",
      "content-type": "application/json; charset=utf-8",
      "user-agent": "minici-worker/0.9.4"
    },
    body: JSON.stringify({ permissions: GITHUB_APP_PERMISSIONS })
  }).catch(() => null);
  if (!resp || !resp.ok) return null;
  const data = await resp.json().catch(() => null);
  const token = data && typeof data.token === "string" ? data.token : "";
  if (!token) return null;
  if (kv) await kv.put(installTokenCacheKey(id), token, { expirationTtl: INSTALL_TOKEN_CACHE_TTL_SEC });
  return token;
}

function repoFullNames(list) {
  if (!Array.isArray(list)) return [];
  return list
    .map((r) => (r && typeof r.full_name === "string" ? r.full_name : ""))
    .filter((name) => REPO_FULL_NAME_RE.test(name));
}

function upsertInstallationStmt(db, inst, now) {
  const account = inst.account || {};
  return db
    .prepare(
      `INSERT INTO github_installations (installation_id, account_login, account_type, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?)
       ON CONFLICT(installation_id) DO UPDATE SET
         account_login = excluded.account_login,
         account_type = excluded.account_type,
         updated_at = excluded.updated_at`
    )
    .bind(inst.id, String(account.login || ""), String(account.type || ""), now, now);
}

function addRepoStmt(db, installationId, fullName, now) {
  return db
    .prepare(
      `INSERT INTO github_installation_repos (installation_id, repo_full_name, added_at)
       VALUES (?, ?, ?)
       ON CONFLICT(installation_id, repo_full_name) DO NOTHING`
    )
    .bind(installationId, fullName, now);
}

function removeRepoStmt(db, installationId, fullName) {
  return db
    .prepare("DELETE FROM github_installation_repos WHERE installation_id = ? AND repo_full_name = ?")
    .bind(installationId, fullName);
}

// Handles `installation` (created / deleted) and `installation_repositories` (added / removed).
// Returns a JSON-able object; `error` marks a malformed delivery (HTTP 400 at the caller).
export async function handleGitHubInstallationEvent(event, body, env) {
  const inst = (body && body.installation) || {};
  const installationId = Number(inst.id);
  if (!Number.isSafeInteger(installationId) || installationId <= 0) {
    return { ok: false, error: "invalid_installation_id" };
  }
  const action = String(body.action || "");
  const db = env.MINICI_D1;
  await ensureAppTables(env);
  const now = Math.floor(Date.now() / 1000);

  if (event === "installation") {
    if (action === "deleted") {
      await db.batch([
        db.prepare("DELETE FROM github_installation_repos WHERE installation_id = ?").bind(installationId),
        db.prepare("DELETE FROM github_installations WHERE installation_id = ?").bind(installationId)
      ]);
      if (env.MINICI_KV) await env.MINICI_KV.delete(installTokenCacheKey(installationId));
      return { ok: true, handled: "installation", action, installation_id: installationId, removed: true };
    }
    if (action === "created") {
      const repos = repoFullNames(body.repositories);
      await db.batch([
        upsertInstallationStmt(db, { ...inst, id: installationId }, now),
        db.prepare("DELETE FROM github_installation_repos WHERE installation_id = ?").bind(installationId),
        ...repos.map((name) => addRepoStmt(db, installationId, name, now))
      ]);
      return { ok: true, handled: "installation", action, installation_id: installationId, repos: repos.length };
    }
    return { ok: true, ignored: true, reason: "installation_action_not_stored", action };
  }

  // installation_repositories
  const added = repoFullNames(body.repositories_added);
  const removed = repoFullNames(body.repositories_removed);
  await db.batch([
    upsertInstallationStmt(db, { ...inst, id: installationId }, now),
    ...added.map((name) => addRepoStmt(db, installationId, name, now)),
    ...removed.map((name) => removeRepoStmt(db, installationId, name))
  ]);
  return {
    ok: true,
    handled: "installation_repositories",
    action,
    installation_id: installationId,
    repos_added: added.length,
    repos_removed: removed.length
  };
}
