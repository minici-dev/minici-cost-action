-- Pro waitlist (`POST /api/waitlist`). Interest only: no payment data, and the client IP is stored as a SHA-256 hash.
-- Rate limit: count rows per ip_hash with updated_at inside the window.

CREATE TABLE IF NOT EXISTS waitlist (
  email TEXT PRIMARY KEY,
  ci_provider TEXT NOT NULL,
  team_size TEXT NOT NULL,
  interests TEXT NOT NULL,
  other_text TEXT NOT NULL DEFAULT '',
  ip_hash TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_waitlist_ip_updated ON waitlist (ip_hash, updated_at);
