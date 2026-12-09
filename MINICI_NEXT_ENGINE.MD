You are acting as my Principal Systems, Rust & Post-Quantum Security Engineer on my MacBook Pro (`arazas-MacBook-Pro`).

My goal: Auto-stitch and auto-wire my entire existing local stack—**Switch (`:3000`, `:8000`)**, **Ollaya (`:11435`)**, **Ollama (`:11434`)**, **OpenCode**, my **Rust `minici` binary/repo**, and my **live Cloudflare website (`minici.dev`)**—into a **100% automated, white-labeled, quantum-resistant, multi-tenant FinOps SaaS** (`@minici`).

External customers must be able to click **Add to Slack**, **Connect Linear**, or **Connect GitHub** on `minici.dev` and immediately interact with `@minici` in Slack, Linear, or Google Workspace without any manual copy-paste by me and **without ever knowing Switch, OpenCode, Ollama, Ollaya, or my local MacBook Pro exist**.

---

### MANDATORY ENGINEERING & SECURITY RULES (APPLY TO EVERY PHASE)

1. **Strict Phase-Gate Discipline (`Test -> Commit -> Tag -> Next Phase`):**
   - At the end of **every phase**, you MUST:
     1. Run all unit, security, and regression tests for that phase and confirm **100% pass**.
     2. Create a clean, descriptive `git commit` in every modified repository (`minici-cost-action`, `minici-edge`, `minici.dev`).
     3. Create an annotated Git tag (`git tag -a phase-1-audit -m "..."`, `phase-2-rust-core`, `phase-3-edge-pqc`, `phase-4-cloudflare`, `phase-5-e2e-verified`).
     4. Print a concise phase completion summary with test results and commit/tag hashes before proceeding to the next phase.
2. **Quantum-Resistant & Defense-in-Depth Security Baseline:**
   - **Transport Layer (PQC Key Exchange):** Enforce **TLS 1.3 minimum** with **Hybrid Post-Quantum Key Exchange (`X25519MLKEM768`)** enabled in Cloudflare Zone SSL/TLS settings and `cloudflared` tunnel (`--protocol quic` / post-quantum hybrid TLS) to defeat *"harvest now, decrypt later"* attacks.
   - **Data at Rest (Quantum-Safe 256-Bit Symmetric Crypto):** Encrypt all stored customer `xoxb-` Slack tokens, Linear tokens, and GitHub App keys using **`AES-256-GCM`** with **HKDF-SHA384** per-tenant derived keys and unique 96-bit random nonces (256-bit symmetric keys retain 128-bit post-quantum security against Grover's algorithm; never use 128-bit keys or plaintext SQLite columns).
   - **Internal Provisioning & Webhook Auth:** Authenticate internal Cloudflare-to-Edge provisioning calls using **`HMAC-SHA384`** (`X-Provision-Signature`) + timestamp replay window (`<= 60s`) + single-use `nonce` tracking in SQLite (blocking replay attacks), alongside Slack's `v0` HMAC-SHA256 and Linear's `HMAC-SHA256` verification.
   - **Zero Public Exposure & Strict Output Redaction:** Bind Switch (`:3000`, `:8000`), Ollaya (`:11435`), and Ollama (`:11434`) strictly to `127.0.0.1`. Filter every outbound message so `/Users/araza`, `switch`, `opencode`, `ollaya`, internal room IDs, or token prefixes (`xoxb-`, `ghs_`, `ghp_`) can never leave `127.0.0.1:8787`.

---

### PHASE 1: Full System, Switch, Ollaya, Rust & Website Audit (Read-Only First)
Inspect my MacBook and local repositories and summarize your findings before editing code:
1. **Running Processes & Ports:** Check active listeners and macOS LaunchAgents (`lsof -iTCP -sTCP:LISTEN -P -n`, `launchctl list`) for Switch (`:3000`, `:8000`), Ollama (`:11434`), Ollaya (`:11435`), `jev-ollaya-bridge.py` (`:8001`), OpenCode, and `cloudflared`.
2. **Switch Local API & DB Inspection:** Inspect Switch (`http://127.0.0.1:8000/openapi.json` and Switch's local data directory/DB) to discover the exact programmatic API or DB calls Switch uses to:
   - Register a Slack workspace (`team_id`, `bot_token`) or route inbound Slack HTTP events into an isolated hidden Switch Room (`tenant_<team_id>_<channel_id>`).
   - Attach the `minici` agent automatically (`addressing="anyone"`, `approval="auto"`).
   - Suppress internal Switch chatter (`"Starting a session..."`, `!help`, `!invite-agent`) from customer channels.
3. **Rust `minici` Repository (`minici-cost-action`):** Locate the local Rust repo, inspect git status, CLI flags, output formatters, `MINICI_JEV_URL` / `/v1/systemone` handling, MCP schemas, and `telemetry.lock.json` caching.
4. **Cloudflare Website Repository (`minici.dev`):** Locate the local website repo and inspect existing HTML/components, `wrangler.toml`, and `functions/`.
5. **Phase-Gate 1:** Verify read-only audit completeness, initialize git tracking if any local config repo lacks it, commit audit baseline notes, and tag **`phase-1-audit`**.

---

### PHASE 2: Rust `minici` Core Upgrades & Bug Fixes (`cargo build --release`)
Patch the local `minici` Rust repo, rebuild in `--release` mode, and install to `~/.local/bin/minici`:
1. **Native `--format slack` (`mrkdwn`) Output:** Add `OutputFormat::Slack` to `breakdown`, `diff`, `shrink`, `migrate`, and `anomalies` (and expose `format`, `live`, and `sync_first` in MCP tool schemas). Emit clean single-asterisk Slack `mrkdwn` (`*bold*`, bullet points `•`, under 12 lines, zero HTML `<details>` tags, zero pipe tables) directly in Rust in `<50 ms`.
2. **Zero-Run & Empty-Workflow Fallbacks:**
   - When `--live` finds `0 runs` in 30 days (`workflows > 0`, e.g., `dhruvyad/openroom`), emit **both** `$0.00/mo` live spend AND the static projected monthly spend (at `25 PRs/wk`) + reducible savings.
   - When `workflows == 0` (e.g., `kylemclaren/ollava`), emit an explicit `no_workflows_detected` diagnostic instead of silent `$0.00`.
3. **Third-Party Runner & Cache Hygiene:**
   - Roll non-GitHub-hosted runner SKUs (`namespace-*`, `depot-*`, `blacksmith-*`, `warpbuild-*`) into `third_party_monthly_usd` even in `public-free` tier mode.
   - Deduplicate double `Cache Hit` stderr log lines and save remote `--repo` `telemetry.lock.json` files inside `~/.minici/cache/repos/<owner>_<repo>/` instead of `./.minici/`.
4. **Native Ollaya `/v1/systemone` Client + Heuristic Fallback (Retire `:8001` Python Bridge):**
   - Implement a native Rust `SystemOneClient` pointing directly to `MINICI_JEV_URL` (`http://127.0.0.1:11435/v1/systemone`, `500 ms` timeout) with calibrated confidence thresholds (`>= 0.80` for chat intent routing, `>= 0.85` `noul` gate for Slack/Linear regression alerts) and automatic fallback to deterministic Rust rules when `MINICI_JEV_URL` is unset or unreachable.
5. **Phase-Gate 2:** Run `cargo test` + CLI regression checks on `astral-sh/uv`, `dhruvyad/openroom`, and `kylemclaren/ollava`. Commit changes and tag **`phase-2-rust-core`**.

---

### PHASE 3: Post-Quantum Hardened Local Edge Service (`minici-edge` on `127.0.0.1:8787`)
Initialize a Git-tracked repository `~/minici-edge/` (FastAPI + SQLite with `AES-256-GCM` + `HKDF-SHA384` encryption, installed as a macOS `launchd` background service) that auto-wires Switch, Ollaya, Ollama, and `minici`:
1. **Slack HTTP Request URL & Event Router (`POST /webhooks/slack/events` + `GET /health`):**
   - Immediately return `200 OK` with `{"challenge": body["challenge"]}` for Slack `url_verification` (so Slack Socket Mode can be turned OFF and Public Distribution activated).
   - Verify `X-Slack-Signature` (`v0=HMAC-SHA256`) with 300-second replay protection and `event_id` deduplication.
   - Acknowledge `200 OK` immediately and process `app_mention` / `member_joined_channel` asynchronously: decrypt the tenant's `xoxb-` token and GitHub App `installation_id` in memory only, mint a 1-hour read-only GitHub token, execute through hidden Switch (`127.0.0.1:8000`) or `minici --format slack` (`MINICI_JEV_URL=http://127.0.0.1:11435`), sanitize output, and reply via `chat.postMessage`.
2. **Quantum-Safe Signed Auto-Provisioning (`POST /internal/provision/slack`, `/linear`, `/github`):**
   - Verify `X-Provision-Signature` (`HMAC-SHA384(PROVISION_SECRET, f"{timestamp}:{nonce}:{raw_body}")`), reject timestamps `> 60s` old, and reject reused `nonce` values in SQLite.
   - Encrypt customer secrets with `AES-256-GCM` (`HKDF-SHA384` derived per-tenant key) and auto-register the workspace/room inside Switch silently.
3. **Linear & Google Workspace Webhooks (`POST /webhooks/linear`, `POST /webhooks/google-chat`):**
   - Verify `Linear-Signature` (`HMAC-SHA256`) and Google Bearer JWTs, execute `minici --format slack`, and reply natively via Linear GraphQL `commentCreate` or Google Chat HTTP JSON.
4. **Strict Anti-Leakage Output Sanitizer & Rate Limiter:**
   - Apply per-tenant token-bucket rate limiting and regex/substring redaction blocking `/Users/araza`, `switch`, `opencode`, `ollaya`, room UUIDs, or raw tokens from ever exiting `127.0.0.1:8787`.
5. **Phase-Gate 3:** Run `pytest` unit + crypto + security tests on `minici-edge`, commit to `~/minici-edge`, and tag **`phase-3-edge-pqc`**.

---

### PHASE 4: Cloudflare Website Integration (`minici.dev`) + Post-Quantum Named Tunnel
1. **Website Buttons & Cloudflare Pages OAuth Functions (`minici.dev`):**
   - Wire **"Add to Slack"**, **"Connect Linear"**, and **"Connect GitHub"** buttons on `minici.dev` to CSRF-protected OAuth start/callback routes (`functions/oauth/slack/start.js`, `functions/oauth/slack/callback.js`, `functions/oauth/linear/callback.js`, `functions/oauth/github/callback.js`) using 256-bit random `state` nonces in `HttpOnly; Secure; SameSite=Lax` cookies.
   - On callback, exchange the OAuth code on Cloudflare's edge, sign the payload with `HMAC-SHA384` (`timestamp` + `nonce` + `PROVISION_SECRET`), POST it to `https://edge.minici.dev/internal/provision/...`, and render a clean confirmation page (*"@minici is live in <Workspace>! Type `/invite @minici` in your CI channel."*).
2. **Post-Quantum Cloudflare Named Tunnel (`cloudflared`):**
   - Configure `~/.cloudflared/config.yml` as a macOS `launchd` daemon routing `edge.minici.dev` **exclusively** to `http://127.0.0.1:8787` (with catch-all `http_status:404` so Switch `:3000/:8000` is completely unreachable externally) and enable TLS 1.3 + Hybrid Post-Quantum Key Exchange (`X25519MLKEM768`) on the Cloudflare zone.
3. **Phase-Gate 4:** Test OAuth routes and tunnel TLS handshake (`curl -I --tlsv1.3 https://edge.minici.dev/health`), commit changes in `minici.dev`, and tag **`phase-4-cloudflare`**.

---

### PHASE 5: Full End-to-End Security, PQC & Regression Verification Suite
Run the complete automated verification suite (`cargo test` + `pytest`) proving:
1. **Crypto & Security Verification:**
   - Verify `X25519MLKEM768` / TLS 1.3 active on `edge.minici.dev` and `minici.dev`.
   - Verify `AES-256-GCM` ciphertext + unique nonces in SQLite (zero plaintext `xoxb-` or `ghs_` strings on disk).
   - Reject replayed `nonce` or expired timestamp (`> 60s`) on `/internal/provision/*` (`401`).
   - Reject invalid/expired `X-Slack-Signature` (`401`), invalid `Linear-Signature` (`401`), and CSRF `state` mismatch (`400`).
   - Verify cross-tenant isolation and output sanitizer redaction.
2. **End-to-End Customer Flow Smoke Test:**
   - Simulate Website "Add to Slack" + "Connect GitHub" -> Cloudflare OAuth callback -> signed provisioning into `minici-edge` + hidden Switch room -> `@minici breakdown astral-sh/uv --live` -> clean Slack `mrkdwn` response in `<3` seconds.
3. **Phase-Gate 5:** Commit final test reports across repos, tag **`phase-5-e2e-verified`**, and output the exact 4-click checklist for me to turn OFF Socket Mode and activate **Public Distribution** in Slack's dashboard.

Begin with **PHASE 1** now and show me the exact state of my running processes, Switch config, `minici` repo, and website repo before writing changes.

---

## Phase status (2026-12-08)

- [x] Phase 1 audit: tag `phase-1-audit`
- [x] Phase 2 Rust core: tag `phase-2-rust-core`
- [x] Phase 3 Edge PQC: tag `phase-3-edge-pqc` (in `minici-edge`); Edge verified healthy on `127.0.0.1:8788` (`8787` is the headroom proxy, not Edge)
- [x] Phase 4 Cloudflare (verified 2026-12-09): Worker secrets re-uploaded after rotation (`PROVISION_SECRET`, `SLACK_CLIENT_SECRET`, `LINEAR_CLIENT_SECRET`, `GITHUB_APP_PRIVATE_KEY`), `vars` set in `wrangler.jsonc`, `wrangler deploy` succeeded; `GET /oauth/{slack,linear,github}/start` return `302` (`curl -I` returns `405` because the Worker rejects `HEAD`); `https://edge.minici.dev/health` returns `{"status":"ok","ready":true}`; TLS 1.3 negotiated (`TLS_AES_256_GCM_SHA384`) on `minici.dev` and `edge.minici.dev`; TLS 1.2 rejected on `minici.dev`.
  - Not verified: `X25519MLKEM768` hybrid key exchange (the local LibreSSL client cannot confirm it).
  - Still open: tunnel persistent config, provider-side test install, Edge-side verification of the provisioned tenant.
- [ ] Phase 1 step 1 (Switch `minici` responder `astral-sh/uv` smoke test in a fresh room): run 2026-12-09, FAILED. `SwitchAdapter.report()` timed out on `tenant_T0SMOKE01_C0SMOKE15` (room left unarchived). `minici` ran Switch tools, but its model emitted tool calls as text (`<function=...>`), and the agent has no granted services or MCP servers, so it never ran `minici` or `post_message`. `switch-console.log` shows the model change to `ollama/qwen3-coder:30b` applied at revision 7. Fix the responder config in Switch, then rerun. `switch.py` is not at fault.
- [ ] Phase 5 end-to-end verification: not started

Local checks: `node tests/test_worker_oauth.mjs`, `node tests/test_worker_omnichannel.mjs`, and `git diff --check` pass.