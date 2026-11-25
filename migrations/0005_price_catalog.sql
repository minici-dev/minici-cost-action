-- MiniCI nightly price catalog (`migrations/0003_price_catalog.sql`).
-- ci_skus: every CI-vendor rate per catalog run. status = 'pending' when the sanity gate held the row.
-- price_review: one row per gate finding (changed >25% or disappeared, or a failed source fetch).

CREATE TABLE IF NOT EXISTS ci_skus (
  catalog_version TEXT NOT NULL,
  label TEXT NOT NULL,
  provider TEXT NOT NULL,
  sku TEXT NOT NULL,
  os TEXT,
  arch TEXT,
  vcpu INTEGER,
  ram_gb REAL,
  unit TEXT NOT NULL DEFAULT 'minute',
  usd REAL NOT NULL,
  rounding TEXT,
  source_url TEXT NOT NULL,
  fetched_at TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'published',
  PRIMARY KEY (catalog_version, label)
);

CREATE TABLE IF NOT EXISTS price_review (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  checked_at TEXT NOT NULL,
  catalog_version TEXT NOT NULL,
  label TEXT NOT NULL,
  previous_usd REAL,
  next_usd REAL,
  reason TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_price_review_checked ON price_review (checked_at);
