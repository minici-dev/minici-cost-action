Unblock Phase 3 and run a complete **end-to-end integration test** against my running **Switch** (Docker + Desktop app), **Ollaya (`:11435`)**, and **`minici`** binary using generated sample/dev secrets so nothing is blocked:

1. **Inspect Running Switch (Docker + Local Path):**
   - Run `docker ps --format "table {{.ID}}\t{{.Names}}\t{{.Image}}\t{{.Ports}}"` and `docker inspect` on the Switch container(s) to locate the local API port, mounted volumes, and local auth mechanism/token.
   - Check `~/.switch/` and `/Applications/Switch.app` (if needed) to confirm the exact endpoints for creating/looking up an isolated Room (`tenant_<team_id>_<channel_id>`), attaching the `minici` agent (`addressing="anyone"`, `approval="auto"`), and sending/receiving messages.

2. **Wire the Real Switch Adapter in `minici-edge` (`127.0.0.1:8788`):**
   - Implement the Switch integration boundary documented in `README.md` using the real local Switch API contract discovered in Step 1.
   - Route incoming Slack/Linear/Google Chat `@minici` events through the tenant's isolated Switch room (which invokes `minici --format slack` + Ollaya `:11435`) and apply the strict output sanitizer before returning.

3. **Populate Sample/Dev Secrets in Gitignored `.env` & Start `:8788`:**
   - Generate and write a gitignored `.env` (confirm `.env` is in `.gitignore` and never committed) containing:
     - Fresh 256-bit random `EDGE_ENCRYPTION_KEY` and `PROVISION_SECRET`
     - Sample dev values for `SLACK_SIGNING_SECRET`, `LINEAR_WEBHOOK_SECRET`, and `GOOGLE_CHAT_AUDIENCE` (clearly marked `# DEV_SAMPLE_REPLACE_BEFORE_PROD`)
     - The real local Switch URL and local Switch auth token discovered in Step 1
   - Start `minici-edge` on `127.0.0.1:8788` and verify `curl -s http://127.0.0.1:8788/health` returns `200 OK`.

4. **Run Full End-to-End Integration Verification (Real Local Stack):**
   - Execute an automated E2E test script against the live `127.0.0.1:8788` server that:
     1. Calls `POST /webhooks/slack/events` with `url_verification` -> confirms `200 OK` + matching challenge.
     2. Calls `POST /internal/provision/slack` signed with `HMAC-SHA384` using the `.env` `PROVISION_SECRET` and a sample `team_id` (`T_TEST_E2E`) + sample `xoxb-test-token` -> confirms encrypted storage in SQLite (no plaintext `xoxb-` on disk) and real hidden Switch room provisioning.
     3. Sends a validly signed `app_mention` event (`@minici breakdown astral-sh/uv --live`) using the `.env` `SLACK_SIGNING_SECRET` -> verifies end-to-end execution through Switch + `minici` + Ollaya and confirms clean, sanitized Slack `mrkdwn` output (no `/Users/araza`, `switch`, or `ollaya` leakage).
     4. Verifies forged signatures and replayed nonces return `401`.
   - Clean up the temporary `T_TEST_E2E` test room/record after verification.

5. **Close Phase 3 Gate & Prepare Phase 4:**
   - Run `uv run pytest` and `uvx ruff check src tests` (100% pass).
   - Commit the Switch adapter + E2E tests (verifying `.env` is NOT staged), create annotated tag `phase-3-edge-pqc`, and print the exact list of `# DEV_SAMPLE_REPLACE_BEFORE_PROD` keys I need to swap before Phase 4 (Cloudflare Tunnel + `minici.dev`).