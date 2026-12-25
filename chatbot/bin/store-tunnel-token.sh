#!/usr/bin/env bash
# One-time setup: fetch the minici-chat tunnel token from Cloudflare and store it in the login keychain.
# Needs CF_API_TOKEN_FILE (a file holding a Cloudflare API token), CF_ACCOUNT_ID and CF_TUNNEL_ID.
# The token is never printed.
set -euo pipefail
: "${CF_API_TOKEN_FILE:?set CF_API_TOKEN_FILE}" "${CF_ACCOUNT_ID:?set CF_ACCOUNT_ID}" "${CF_TUNNEL_ID:?set CF_TUNNEL_ID}"
API_TOKEN="$(tr -d '[:space:]' < "$CF_API_TOKEN_FILE")"
TOKEN="$(curl -s -H "Authorization: Bearer $API_TOKEN" \
  "https://api.cloudflare.com/client/v4/accounts/$CF_ACCOUNT_ID/cfd_tunnel/$CF_TUNNEL_ID/token" \
  | python3 -c 'import sys,json; d=json.load(sys.stdin); assert d.get("success"), d.get("errors"); print(d["result"])')"
security add-generic-password -U -s minici-chat-tunnel -a "$(id -un)" -w "$TOKEN"
echo "Tunnel token stored in the login keychain (service: minici-chat-tunnel)."
