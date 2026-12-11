# MiniCI Cost Action Memory & Lessons Learned

## Lessons Learned

### 1. `switch` Substring Redaction Trap
- **Bug**: Global output redaction previously stripped substrings matching `switch`, turning technical phrases like `context-switching` into `context-[redacted]`.
- **Root Cause**: Word-boundary regexes treated hyphens as word delimiters, matching `switch` inside compound phrases.
- **Fix & Guardrail**: Guard redaction with strict negative lookbehind/lookahead `(?<![A-Za-z0-9_-])(?:switch|opencode|ollaya)(?![A-Za-z0-9_-])` and verify in test suites that `context-switching` passes through untampered.

### 2. Duplicate Slack Bridge & Retry Replies
- **Bug**: Slack Webhooks resending requests with `X-Slack-Retry-Num` caused multiple responses for a single `@minici` mention.
- **Root Cause**: Slow upstream telemetry sync exceeding Slack's initial 3-second acknowledgement window.
- **Fix & Guardrail**: Short-circuit `X-Slack-Retry-Num` requests immediately at ingress and maintain unique `event_id` deduplication in edge datastores.

### 3. Wide ASCII Table Wrapping
- **Bug**: Wide multi-column ASCII tables wrap unpredictably and break formatting in chat apps.
- **Root Cause**: Omitting `--format slack` when delegating commands to Switch Core or CLI runners.
- **Fix & Guardrail**: Enforce `--format slack` (compact 12-line mrkdwn card) across all chat webhook integrations.

### 4. `127.0.0.1` vs `localhost` Switch Host Rules
- **Bug**: Switch Core on `:65228` rejects direct numerical IP access (`127.0.0.1`) requiring `localhost`.
- **Root Cause**: Switch Host header validation.
- **Fix & Guardrail**: Connect to Switch Core via `http://localhost:65228` while binding Edge daemon to `127.0.0.1:8788`, and sanitize both `127.0.0.1` and `localhost` from outbound responses.

### 5. Multi-Provider Router & Deterministic CLI Fallback
- **Architecture**: `ProviderRouter` handles provider schema normalization (`ollama`/`opencode`/`qwen` -> local OpenCode agent, `antigravity`/`agy`/`gemini` -> Antigravity agent, `claude` -> Claude FinOps agent).
- **Fallback Invariant**: Always implement automatic CLI fallback (`minici breakdown --repo <repo> --format slack --quiet`) on LLM timeout or Switch network error to guarantee zero-downtime Slack chat responses.
- **Dual-Provider Verification**: Confirmed identical 12-line compact output structure across both local Ollama and Antigravity agents with strict `context-switching` preservation.

### 6. Joint Embedding Valuation (JEV) `/v1/systemone` Payload Contract & Offline Resilience
- **Payload Contract**: Ollaya / Laya on `:11435` exposes `/v1/systemone` expecting structured state context and constrained question discriminators (`choice`, `score`, `noul`) with criteria lists (e.g. `{"model": "laya:en", "state": {"context": "..."}, "questions": {"decision": {"type": "choice", "criteria": [...]}}}`).
- **Confidence Calibration**: Multi-class intent and bottleneck routing evaluates calibrated confidence scores (`confidence >= 0.35` / `0.50`) and falls back cleanly to legacy flat schema and deterministic heuristics on network disconnect, `MINICI_JEV_URL=""`, or `MINICI_JEV_ENABLED="0"`.
- **A/B Impact**: Grounded telemetry reasoning on `expressjs/express` dynamically prioritizes `developer_wait_and_flake_drag` (`100% conf`, dev wait $43.38/mo vs compute $12.34/mo) and provides concrete YAML advice while preserving exact 10-line compact Slack card constraints (<12 lines).
