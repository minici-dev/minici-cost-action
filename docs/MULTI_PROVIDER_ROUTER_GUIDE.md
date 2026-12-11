# MiniCI Multi-Provider Architecture & Operator Guide

This document provides product architects, DevOps engineers, and executors with a comprehensive operational guide for configuring, testing, and managing MiniCI's **Multi-Provider Switch Router**.

---

## 1. System Architecture & Communication Flow

```mermaid
flowchart TD
    A["Slack Webhook Event (@minici breakdown repo)"] --> B["MiniCI Edge Daemon (:8788)"]
    B --> C["X-Slack-Retry & event_id Deduplication"]
    C --> D["ProviderRouter"]
    D --> E{"Provider Selection"}
    E -->|"Default: ollama"| F["Switch Worker: minici (OpenCode + Local Ollama :11434)"]
    E -->|"antigravity"| G["Switch Worker: agy-minici (Gemini 2.5 Pro)"]
    E -->|"claude"| H["Switch Worker: minici-finops (Claude Sonnet 3.7)"]
    E -->|"codex"| I["Switch Worker: minici-codex (OpenAI GPT-4o / o3)"]
    
    F -->|Timeout / Network Disruption| J["Deterministic CLI Fallback (~/.local/bin/minici --format slack)"]
    G -->|Timeout / Network Disruption| J
    H -->|Timeout / Network Disruption| J
    I -->|Timeout / Network Disruption| J
    
    F --> K["Sanitizer (scrub IPs/paths, preserve context-switching)"]
    G --> K
    H --> K
    I --> K
    J --> K
    K --> L["Slack Response (Clean 12-line mrkdwn card)"]
```

---

## 2. Executive & Customer Perspective

### Customer Experience (Slack / Linear / Chat)
From the end-user's perspective, MiniCI is a responsive FinOps assistant in Slack channels:
```
@minici breakdown expressjs/express
```
MiniCI immediately delivers a clean, compact mrkdwn breakdown card:
```
*MiniCI CI/CD FinOps Breakdown*
• *Repo:* github.com/expressjs/express [PUBLIC & ACCESSIBLE • CACHED (5 workflows)]
• *Monthly compute:* `$12.34/mo` gross • `$0.00/mo` net
• *Workflows/jobs:* 5 / 29 expanded
• *Unit cost:* `$12.34/merged PR` • `$0.88/dev/mo`
• *Developer wait:* `$43.38/mo` • `4.5m` critical path
• *Reducible savings:* `$5.96/mo`
• *Top cost driver:* `ci.yml • test [windows-latest]` ($5.94/mo)
• *Next Action:* `minici shrink --path .`
```

### Under the Hood (Executor & Architect View)
When an event arrives:
1. **Ingress Deduplication:** Suppresses duplicate `X-Slack-Retry-Num` and idempotently locks the `event_id`.
2. **Provider Resolution:** `ProviderRouter` checks for tenant-specific overrides or defaults to `MINICI_DEFAULT_PROVIDER` (`ollama`, `antigravity`, `claude`, `codex`, or `byok`).
3. **Switch Core Delegation:** Dispatches the task to the designated Switch worker agent in an isolated room (`tenant_{team_id}_{channel_id}`).
4. **Deterministic CLI Fallback:** If the LLM provider is cold, times out (>25s), or encounters a network disruption, `ProviderRouter` automatically executes the local binary (`~/.local/bin/minici breakdown --repo <repo> --format slack --quiet`).
5. **Output Sanitizer:** Strips all internal tokens, loopback addresses (`127.0.0.1`, `localhost`), and internal paths while strictly preserving engineering terms like `context-switching`.

---

## 3. Multi-Provider Resolution Matrix

The router recognizes natural aliases and routes them to the appropriate Switch worker agent:

| Target Provider | Canonical Aliases | Default Switch Worker | Inference Cost | Description |
| :--- | :--- | :--- | :--- | :--- |
| **Ollama / Local** | `ollama`, `opencode`, `qwen`, `qwen3.5`, `deepseek`, `llama` | `minici` (`2be4bec2-7f55-4f2c-88ff-0b208958155a`) | **$0.00 (Free)** | Local open-weights running on `http://127.0.0.1:11434` |
| **Antigravity / Gemini** | `antigravity`, `gemini`, `agy`, `google`, `gemini-2.5-pro` | `agy-minici` (`733676d9-daa5-4da8-8bba-393af3a48dfd`) | Google Cloud API | Advanced reasoning & large-scale repo analysis |
| **Anthropic Claude** | `claude`, `claude-code`, `anthropic`, `sonnet`, `opus` | `minici-finops` (`f0a045b6-3460-4a1b-8fbf-2a01b373dbc9`) | Anthropic API | Specialized FinOps agent with tool calling |
| **OpenAI Codex** | `codex`, `openai`, `gpt`, `gpt-4o`, `o1`, `o3` | `minici-codex` / registered agent | OpenAI API | OpenAI model family integration |
| **BYOK / Custom** | `byok`, `custom` | Configured worker | Custom Key | Bring-Your-Own-Key per enterprise tenant |

---

## 4. Multi-Tenant & Customer Mapping

Every customer workspace and channel is completely isolated:

- **Isolated Switch Room Naming:** `tenant_{team_id}_{channel_id}` (e.g. `tenant_T0CQDUQ1LQ0_C0CPP92RUCC`).
- **Encrypted Datastore:** `EdgeStore` (backed by SQLite WAL with AES-256-GCM encryption at `~/.minici-edge/edge.sqlite3`) stores:
  - Slack bot tokens per tenant (`store.get_secret(team_id, "slack", "bot_token")`)
  - GitHub App tokens per tenant
  - **Per-Tenant Provider Routing Overrides:**
    ```python
    # Configure Tenant A to use Antigravity while others use local $0 Ollama
    store.put_secret("T_ENTERPRISE", "provider", "name", "antigravity")
    store.put_secret("T_ENTERPRISE", "provider", "model", "gemini-2.5-pro")
    ```

---

## 5. Configuration

### Global Environment Variables (`.env`)
```bash
# Default routing provider and model
MINICI_DEFAULT_PROVIDER="ollama"
MINICI_DEFAULT_MODEL="qwen3.5:9b"

# Optional Bring-Your-Own-Key
MINICI_BYOK_KEY=""

# Switch Core Bridge connection
SWITCH_BASE_URL="http://localhost:65228"
SWITCH_AGENT_ID="14901fd2-d738-4673-9eb9-faa7bbc061f7"
SWITCH_AGENT_API_KEY="<switch_agent_api_key>"

# Specific agent bindings (optional overrides)
SWITCH_OLLAMA_AGENT_ID="2be4bec2-7f55-4f2c-88ff-0b208958155a"
SWITCH_OLLAMA_AGENT_NAME="minici"
SWITCH_AGY_AGENT_ID="733676d9-daa5-4da8-8bba-393af3a48dfd"
SWITCH_AGY_AGENT_NAME="agy-minici"
SWITCH_CLAUDE_AGENT_ID="f0a045b6-3460-4a1b-8fbf-2a01b373dbc9"
SWITCH_CLAUDE_AGENT_NAME="minici-finops"

# Timeout before triggering deterministic CLI fallback (seconds)
SWITCH_RESPONSE_TIMEOUT="25.0"
```

---

## 6. Diagnostics & Operational Commands

### A. Run Architecture Health Doctor
Inspect the entire system status, local Ollama models, Switch Core agents, and provider matrix:
```bash
cd /Users/araza/minici-edge
uv run --env-file .env python3 scripts/provision_switch_agent.py --doctor
```

### B. Check Local Ollama Engine & Active Models
Check which models are installed and currently resident in VRAM:
```bash
# Terminal CLI:
ollama list
ollama ps

# API Check:
curl -s http://127.0.0.1:11434/api/tags | jq '.models[].name'
curl -s http://127.0.0.1:11434/api/ps | jq
```

### C. Test Any Provider End-to-End from Terminal
You can test live report generation with any provider without needing Slack:

```bash
# 1. Test Ollama (Local $0 inference):
uv run --env-file .env python3 scripts/provision_switch_agent.py --test-provider ollama --repo astral-sh/uv

# 2. Test Antigravity:
uv run --env-file .env python3 scripts/provision_switch_agent.py --test-provider antigravity --repo expressjs/express

# 3. Test Claude:
uv run --env-file .env python3 scripts/provision_switch_agent.py --test-provider claude --repo MaximVote/maxim

# 4. Test Codex / OpenAI:
uv run --env-file .env python3 scripts/provision_switch_agent.py --test-provider codex --repo expressjs/express
```

### D. Run Automated Test Suite
```bash
cd /Users/araza/minici-edge
uv run pytest
```
*(All 35 unit & integration tests validate router resolution, tenant overrides, sanitizer guardrails, and CLI fallback resilience).*
