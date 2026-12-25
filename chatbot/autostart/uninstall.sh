#!/usr/bin/env bash
# Stops and removes the chatbot's launchd agents. Does not stop Dify, Colima or the tunnel's containers,
# and does not delete the keychain token or the knowledge base.
set -uo pipefail
AGENTS="$HOME/Library/LaunchAgents"
for name in com.minici.chatbot.watch com.minici.chatbot.tunnel com.minici.chatbot.stack com.minici.chatbot.colima; do
  launchctl bootout "gui/$(id -u)/$name" 2>/dev/null && echo "stopped $name"
  rm -f "$AGENTS/$name.plist"
done
