-- GitHub App installations (`installation` / `installation_repositories` webhooks) and
-- Slack "Add to Slack" team installs (`/slack/oauth/callback`). Removed on uninstall / token revocation.
-- Same statements as lib/app-schema.mjs (APP_INSTALL_SCHEMA); keep them in sync.

CREATE TABLE IF NOT EXISTS github_installations (
  installation_id INTEGER PRIMARY KEY,
  account_login TEXT NOT NULL,
  account_type TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS github_installation_repos (
  installation_id INTEGER NOT NULL,
  repo_full_name TEXT NOT NULL,
  added_at INTEGER NOT NULL,
  PRIMARY KEY (installation_id, repo_full_name)
);

CREATE TABLE IF NOT EXISTS slack_installations (
  team_id TEXT PRIMARY KEY,
  team_name TEXT NOT NULL DEFAULT '',
  bot_token TEXT NOT NULL,
  bot_user_id TEXT NOT NULL DEFAULT '',
  installer_user_id TEXT NOT NULL DEFAULT '',
  scopes TEXT NOT NULL DEFAULT '',
  installed_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
