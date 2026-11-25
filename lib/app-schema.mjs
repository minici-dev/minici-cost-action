// D1 tables for GitHub App installations and Slack team installs.
// Mirrors migrations/0004_app_installations.sql. Created on first use, like the waitlist table.
// Tokens are stored in D1 as the ticket requires; keep this database access-restricted.

export const APP_INSTALL_SCHEMA = [
  `CREATE TABLE IF NOT EXISTS github_installations (
     installation_id INTEGER PRIMARY KEY,
     account_login TEXT NOT NULL,
     account_type TEXT NOT NULL,
     created_at INTEGER NOT NULL,
     updated_at INTEGER NOT NULL
   )`,
  `CREATE TABLE IF NOT EXISTS github_installation_repos (
     installation_id INTEGER NOT NULL,
     repo_full_name TEXT NOT NULL,
     added_at INTEGER NOT NULL,
     PRIMARY KEY (installation_id, repo_full_name)
   )`,
  `CREATE TABLE IF NOT EXISTS slack_installations (
     team_id TEXT PRIMARY KEY,
     team_name TEXT NOT NULL DEFAULT '',
     bot_token TEXT NOT NULL,
     bot_user_id TEXT NOT NULL DEFAULT '',
     installer_user_id TEXT NOT NULL DEFAULT '',
     scopes TEXT NOT NULL DEFAULT '',
     installed_at INTEGER NOT NULL,
     updated_at INTEGER NOT NULL
   )`
];

let appTablesReady = false;

export async function ensureAppTables(env) {
  if (appTablesReady) return;
  for (const sql of APP_INSTALL_SCHEMA) {
    await env.MINICI_D1.prepare(sql).run();
  }
  appTablesReady = true;
}
