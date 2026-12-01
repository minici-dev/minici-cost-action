# MiniCI Cloud setup (D1 + KV) — supervisor runbook

Paid routes (`/v1/cloud/*`, `/r/<id>`, `/v1/badge/*`, `/v1/webhook/polar`) **require** both D1 (`MINICI_D1`) and
KV (`MINICI_KV`). If either binding is missing they return `503 cloud storage not configured`; they never fall back
to in-memory state. (`MINICI_ALLOW_MEMORY_STORE=1` exists for tests only — never set it in production.)

Do not sell Starter/Pro/Custom until step 6 passes.

## 1. Login
```bash
npx wrangler login
npx wrangler whoami
```

## 2. Create D1 and KV
```bash
npx wrangler d1 create minici-telemetry          # prints database_id
npx wrangler kv namespace create MINICI_KV       # prints id
```

## 3. Bind the ids in `wrangler.jsonc`
The `kv_namespaces` and `d1_databases` blocks are already active in `wrangler.jsonc` (production ids). Only edit them when
the namespace or database is recreated. Do not add a second copy of either key: duplicate JSON keys silently override each other.
```jsonc
"kv_namespaces": [{ "binding": "MINICI_KV", "id": "<KV id>" }],
"d1_databases": [{ "binding": "MINICI_D1", "database_name": "minici-telemetry",
                   "database_id": "<D1 id>", "migrations_dir": "migrations" }]
```

## 4. Apply all migrations (0001 telemetry, 0002 cloud tiers/sharing/ledger, 0003 waitlist, 0004 app installations, 0005 price catalog)
```bash
npx wrangler d1 migrations apply minici-telemetry --remote
npx wrangler d1 execute minici-telemetry --remote --command "SELECT name FROM sqlite_master WHERE type='table'"
# expect: cloud_entitlements, shared_reports, cloud_run_ledger, repo_telemetry, waitlist,
#         github_installations, github_installation_repos, slack_installations, ci_skus, price_review, ...
```

## 5. Secrets
```bash
npx wrangler secret put POLAR_WEBHOOK_SECRET     # from Polar > Settings > Webhooks (whsec_...); unset => webhook returns 503
npx wrangler secret put GITHUB_TOKEN             # optional, raises GitHub API limits for /v1/report
npx wrangler secret put POLAR_ORGANIZATION_ID    # optional override of the default org id
```
Point the Polar webhook at `https://minici.dev/v1/webhook/polar` (events: `benefit_grant.*`, `order.*`/`subscription.*`).
Unsigned requests are always rejected (the old `ALLOW_UNSIGNED_POLAR_DEV` bypass was removed).

## 6. Deploy and smoke test
```bash
npx wrangler deploy
curl -s -o /dev/null -w "%{http_code}\n" https://minici.dev/v1/cloud/me                       # 401 (storage ok, no key)
curl -s -X POST https://minici.dev/v1/webhook/polar -d '{}' -w "\n%{http_code}\n"             # 401 (unsigned rejected)
curl -s https://minici.dev/v1/badge/facebook/react.svg | grep -o "not synced"                 # not synced
```
A `503 cloud storage not configured` on `/v1/cloud/me` means a binding is missing from the deployed config.
Then send a Polar test webhook / buy a $1 Starter key and run `minici login <KEY>`, `minici share`.

## Local verification (no remote calls)
```bash
bash results/T45.verify.sh     # real SQLite + migrations, fake Polar license, mock Slack
```
