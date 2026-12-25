# MiniCI website assistant (Dify + Ollama + Cloudflare Tunnel)

A self-hosted chat assistant for minici.dev. It answers from the site's own content (`llms.txt`, sitemap pages, blog), suggests the right next step (free CLI, GitHub Action, or a plan), and runs locally. Visitor messages stay on your machine when the model is local Ollama.

This folder is additive. It does not change the Cloudflare Worker, the landing page, or the Rust crates.

## Components

| Part | What it does | Where |
|---|---|---|
| Dify (Docker Compose) | Chat app, knowledge base, web chat page | `chatbot/dify/` (cloned by `setup.sh`) |
| Ollama (host) | LLM (`qwen2.5:7b`) and embeddings (`nomic-embed-text`) | `127.0.0.1:11434` |
| Cloudflare Tunnel `minici-chat` | Public HTTPS for `chat.minici.dev` | `cloudflared/` |
| `kb_sync.py` | Rebuilds the knowledge base from the live site | `chatbot/kb_sync.py` |
| `widget.html` | Click-to-open embed for the landing page | `chatbot/widget.html` |

`minici-edge` (`edge.minici.dev`) is a separate tunnel and is not used here.

## 1. Prerequisites

- Docker Desktop with Compose 2.35+, and at least 8 GB RAM allocated.
- At least **20 GB free disk**. Weaviate (the vector store) goes read-only when the disk is nearly full, and indexing silently stops working. Check with `df -h /`.
- Ollama running on the host, with the models pulled:
  ```sh
  ollama pull qwen2.5:7b
  ollama pull nomic-embed-text
  ```
- `cloudflared` installed (`brew install cloudflared`) if you want the public URL.

## 2. Start Dify

```sh
cd chatbot
./setup.sh
```

`setup.sh` clones the official Dify repository, copies its env file, starts the stack, and creates the admin account. The admin credentials are read from `chatbot/.env.local`, which you create from `chatbot/.env.example` and never commit.

Open http://localhost and sign in to confirm the stack is up.

## 3. Connect Ollama

In Dify: **Settings → Model Provider → Ollama**, then install the Ollama plugin from the marketplace.

Then add two models:
- LLM: model `qwen2.5:7b`, base URL `http://host.docker.internal:11434`, context 8192.
- Embedding: model `nomic-embed-text`, same base URL.

Set both as workspace defaults.

Dify's plugin signature check should stay on (`FORCE_VERIFYING_SIGNATURE=true`, the default). If marketplace install is refused, see Troubleshooting.

## 4. Build the knowledge base and the assistant

```sh
python3 kb_sync.py --apply
```

This downloads `llms.txt`, `sitemap.xml`, and the blog posts from minici.dev, creates a knowledge base named `minici-site-<timestamp>`, uploads the files, points the chat app at it, and then deletes older `minici-site-*` knowledge bases. Re-run it after any site or blog change.

Without `--apply` it only fetches the files and lists them, which is a safe check.

System prompt: see `prompt.md`. It tells the assistant to answer only from the knowledge base, not to name competitors, and not to promise specific savings.

## 5. Public URL with Cloudflare Tunnel

The tunnel exposes only the chat pages. Routes outside the allow-list return 404, so the Dify admin console is never public.

1. Create the tunnel once. In the Cloudflare dashboard: **Zero Trust → Networks → Tunnels → Create**, name it `minici-chat`, and copy its token.
2. Set its public hostname to `chat.minici.dev` with the path rules from `cloudflared/config.template.json`.
3. Run the connector with the token in an environment variable, never on the command line:
   ```sh
   export TUNNEL_TOKEN=...   # paste from the dashboard; do not commit
   cloudflared tunnel run
   ```

Test: `https://chat.minici.dev/chat/<share-code>`. The share code is shown in Dify under the app's **Publish → Web App** settings.

## 6. Add the chat to the landing page

`widget.html` contains a small button that loads the chat in an iframe only when clicked. Nothing loads on page open, so the landing page stays light. Paste it into the page where you want the button. It is not added automatically.

## Troubleshooting

- **Documents show "completed" but search returns nothing.** Check for `store is read-only due to: resource pressure` in `docker compose logs weaviate`. Free disk space, then re-run `kb_sync.py --apply`.
- **Plugin install says "bad signature".** Install the plugin from the marketplace UI, not from a local package. Only temporarily set `FORCE_VERIFYING_SIGNATURE=false` in `chatbot/dify/docker/.env` if you accept that risk, and set it back to `true` after installing.
- **Model answers "I don't know" when the page has the answer.** A 7B model may ignore context. Try a larger model, or tighten `prompt.md`.
- **Worker logs show `character varying = uuid`.** This is an upstream Dify bug in a background task, not in the chat path. It does not affect answers.

## Security notes

- Keep `chatbot/.env.local`, the Dify cookies, and the Cloudflare token out of git.
- Only the paths in `cloudflared/config.template.json` should be public. If you add routes, check that `/console` and `/install` still return 404 from the public hostname.
- Visitor messages are processed by local Ollama. If you switch to a hosted model, update the privacy notice on the landing page.
- Dify's license keeps its logo and copyright in the frontend. Do not remove them. Multi-tenant hosting needs written permission from Dify.
