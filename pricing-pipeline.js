// Nightly CI/CD vendor price catalog (worker cron `0 2 * * *`) and the cloud-machine price route.
//
// Route A (CI vendor SKUs, free tier): fetch official pages, parse, sanity-gate, sign, publish.
//   - Gate: a SKU that moves more than 25% or disappears is NOT published at its new value. The last
//     published rate is kept and the change goes to D1 `price_review` (status pending) and the log.
//   - Publish: KV `catalog:latest` = signed envelope; D1 `ci_skus` keeps every run with its version.
// Route B (cloud machines, paid tier): Infracost Cloud Pricing API, called only from here, cached 24h.
//
// Secrets (never returned or logged): CATALOG_SIGNING_KEY (PKCS#8 Ed25519, base64), INFRACOST_API_KEY.

export const PRICE_CRON = "0 2 * * *";
export const CATALOG_KV_KEY = "catalog:latest";
export const GATE_THRESHOLD = 0.25;
export const INFRACOST_CACHE_TTL_SECS = 24 * 60 * 60;
// WebCrypto name for Ed25519 signing. Confirm it in workerd before the first deploy.
const ED25519 = { name: "Ed25519" };

export const SOURCE_URLS = {
  github: "https://docs.github.com/en/billing/reference/actions-runner-pricing",
  aws: "https://pricing.us-east-1.amazonaws.com/offers/v1.0/aws/CodeBuild/current/index.json",
  gcp: "https://cloud.google.com/build/pricing",
  circleci: "https://circleci.com/product/features/resource-classes/"
};

// $15 per 25,000-credit pack (docs/pricing-sources/circleci-pricing.txt). Fixed here, not parsed.
// shortcut: credit price is a constant, re-check when CircleCI changes the credit pack price.
export const CIRCLECI_USD_PER_CREDIT = 15 / 25000;
// Resource-class sections with embedded labels. GPU, Windows, macOS and VM sections are not mapped.
const CIRCLECI_SECTIONS = { "(x86) Docker": "docker", "(x86) Docker (Gen 2)": "docker-gen2", "(Arm) Docker": "arm" };

// Source SKU -> embedded catalog `sku_label` (what the CLI looks up). Unmapped SKUs are ignored.
export const SKU_LABEL_MAP = {
  "github-actions": {
    actions_linux: "ubuntu-latest",
    actions_linux_slim: "ubuntu-slim",
    actions_linux_arm: "ubuntu-24.04-arm",
    actions_windows: "windows-latest",
    actions_macos: "macos-latest",
    linux_4_core: "ubuntu-4core",
    linux_8_core: "ubuntu-8core",
    linux_16_core: "ubuntu-16core",
    linux_32_core: "ubuntu-32core",
    linux_64_core: "ubuntu-64core"
  },
  "aws-codebuild": {
    "Build-Min:Linux:g1.small": "BUILD_GENERAL1_SMALL",
    "Build-Min:Linux:g1.medium": "BUILD_GENERAL1_MEDIUM",
    "Build-Min:Linux:g1.large": "BUILD_GENERAL1_LARGE",
    "Build-Min:Linux:g1.xlarge": "BUILD_GENERAL1_XLARGE",
    "Build-Min:Linux:g1.2xlarge": "BUILD_GENERAL1_2XLARGE",
    "Build-Min:ARM:g1.small": "BUILD_ARM1_SMALL",
    "Build-Min:ARM:g1.medium": "BUILD_ARM1_MEDIUM",
    "Build-Min:ARM:g1.large": "BUILD_ARM1_LARGE",
    "Build-Min:ARM:g1.xlarge": "BUILD_ARM1_XLARGE",
    "Build-Min:ARM:g1.2xlarge": "BUILD_ARM1_2XLARGE",
    "Build-Min:LinuxGPU:g1.small": "LINUX_GPU_SMALL",
    "Build-Min:LinuxGPU:g1.large": "LINUX_GPU_LARGE",
    "Build-Min:Windows:g1.medium": "WINDOWS_MEDIUM",
    "Build-Min:Windows:g1.large": "WINDOWS_LARGE",
    "Build-Min:Windows:g1.xlarge": "WINDOWS_XLARGE"
  },
  "gcp-cloud-build": {
    "e2-standard-2": "cloudbuild-e2-standard-2"
  },
  circleci: {
    "docker/Small": "docker-small",
    "docker/Medium": "docker-medium",
    "docker/Medium+": "docker-medium+",
    "docker/Large": "docker-large",
    "docker/X-large": "docker-xlarge",
    "docker/2 X-large": "docker-2xlarge",
    "docker/2 X-large+": "docker-2xlarge+",
    "docker-gen2/Small": "docker-small.gen2",
    "docker-gen2/Medium": "docker-medium.gen2",
    "docker-gen2/Medium+": "docker-medium+.gen2",
    "docker-gen2/Large": "docker-large.gen2",
    "docker-gen2/X-large": "docker-xlarge.gen2",
    "docker-gen2/2 X-large": "docker-2xlarge.gen2",
    "docker-gen2/2 X-large+": "docker-2xlarge+.gen2",
    "arm/Medium": "arm.medium",
    "arm/Large": "arm.large",
    "arm/X-large": "arm.xlarge",
    "arm/2 X-large": "arm.2xlarge"
  }
};

// ---- Parsers ----

/** GitHub Actions runner pricing page (text extracted from HTML: `| label`, `| sku`, `| $rate` cells). */
export function parseGithubRunnerPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.github) {
  const lines = text.split("\n").map((l) => l.trim());
  const rows = [];
  for (let i = 2; i < lines.length; i++) {
    const rate = /^\|\s*\$(\d+(?:\.\d+)?)\s*$/.exec(lines[i]);
    const sku = /^\|\s*([a-z0-9_]+)\s*$/.exec(lines[i - 1]);
    const label = /^\|\s*(.+?)\s*$/.exec(lines[i - 2]);
    if (rate && sku && label) {
      rows.push({
        provider: "github-actions",
        sku: sku[1],
        os: label[1],
        usd: Number(rate[1]),
        unit: "minute",
        rounding: "ceil-minute",
        source_url: sourceUrl,
        fetched_at: fetchedAt
      });
    }
  }
  return rows;
}

/**
 * Live HTML -> the `| cell` line format the parsers read (same shape as docs/pricing-sources).
 * Each <td>/<th> becomes its own line; rows and breaks become newlines; tags and scripts are dropped.
 */
export function htmlToCellText(html) {
  const text = html
    .replace(/<(script|style)[\s\S]*?<\/\1>/gi, "")
    .replace(/<t[dh][^>]*>/gi, "\n| ")
    .replace(/<\/t[dh]>/gi, "\n")
    .replace(/<\/(tr|p|li|div|h\d)>|<br\s*\/?>/gi, "\n")
    .replace(/<[^>]+>/g, "")
    .replace(/&#(\d+);/g, (_, n) => String.fromCodePoint(Number(n)))
    .replace(/&nbsp;/g, " ")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"');
  return text
    .split("\n")
    .map((l) => l.replace(/\s+/g, " ").trim())
    .filter((l) => l.length > 0)
    .join("\n");
}

/** AWS CodeBuild pricing as saved in docs/pricing-sources (`usagetype | OS | family | vCPU | memory | unit | USD`). */
export function parseAwsCodeBuildTable(text, fetchedAt, sourceUrl = SOURCE_URLS.aws) {
  const rows = [];
  for (const line of text.split("\n")) {
    const cells = line.split("|").map((c) => c.trim());
    if (cells.length !== 7 || cells[5] !== "minutes" || !/^\d+(\.\d+)?$/.test(cells[6])) continue;
    rows.push({
      provider: "aws-codebuild",
      sku: cells[0],
      os: cells[1],
      arch: /:ARM:/.test(cells[0]) ? "arm64" : "x86_64",
      vcpu: Number(cells[3]),
      ram_gb: parseFloat(cells[4]) || null,
      unit: "minute",
      usd: Number(cells[6]),
      source_url: sourceUrl,
      fetched_at: fetchedAt
    });
  }
  return rows;
}

/** AWS Price List API JSON (`products` + `terms.OnDemand`). Only Build-Min usage types are kept. */
export function parseAwsPriceListJson(doc, fetchedAt, sourceUrl = SOURCE_URLS.aws) {
  const rows = [];
  for (const [sku, product] of Object.entries(doc.products || {})) {
    const usagetype = product.attributes?.usagetype;
    if (!usagetype || !usagetype.startsWith("Build-Min:")) continue;
    const terms = doc.terms?.OnDemand?.[sku];
    const dim = terms && Object.values(terms)[0] && Object.values(Object.values(terms)[0].priceDimensions || {})[0];
    const usd = Number(dim?.pricePerUnit?.USD);
    if (!Number.isFinite(usd)) continue;
    rows.push({
      provider: "aws-codebuild",
      sku: usagetype,
      os: product.attributes.operatingSystem || "Linux",
      arch: /:ARM:/.test(usagetype) ? "arm64" : "x86_64",
      vcpu: Number(product.attributes.vcpu) || null,
      ram_gb: parseFloat(product.attributes.memory) || null,
      unit: "minute",
      usd,
      source_url: sourceUrl,
      fetched_at: fetchedAt
    });
  }
  return rows;
}

/** GCP Cloud Build pricing page: `machine | vCPU | RAM GB | $X / 1 minute` cells, one per line. */
export function parseGcpCloudBuildPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.gcp) {
  // Accepts saved-page lines and htmlToCellText output (leading "|" and blank separator lines).
  const lines = text.split("\n").map((l) => l.trim().replace(/^(\|\s*)+/, "").trim()).filter((l) => l.length > 0);
  const rows = [];
  for (let i = 0; i + 3 < lines.length; i++) {
    const rate = /^\$(\d+(?:\.\d+)?) \/ 1 minute$/.exec(lines[i + 3]);
    if (!/^[a-z]\d-[a-z0-9-]+$/.test(lines[i]) || !/^\d+$/.test(lines[i + 1]) || !/^\d+$/.test(lines[i + 2]) || !rate) continue;
    rows.push({
      provider: "gcp-cloud-build",
      sku: lines[i],
      vcpu: Number(lines[i + 1]),
      ram_gb: Number(lines[i + 2]),
      unit: "minute",
      usd: Number(rate[1]),
      source_url: sourceUrl,
      fetched_at: fetchedAt
    });
  }
  return rows;
}

/**
 * CircleCI resource-classes page: a section header line, then per class `size`, `N CPU`, `M GB RAM`,
 * `X credits/min`. Rows are kept only for the sections in CIRCLECI_SECTIONS.
 */
export function parseCircleciResourceClasses(text, fetchedAt, sourceUrl = SOURCE_URLS.circleci) {
  // Accepts saved-page lines and htmlToCellText output (leading "|" cells).
  const lines = text.split("\n").map((l) => l.trim().replace(/^(\|\s*)+/, "").trim()).filter((l) => l.length > 0);
  const rows = [];
  let section = null;
  for (let i = 0; i + 3 < lines.length; i++) {
    if (lines[i] === "CPU") section = CIRCLECI_SECTIONS[lines[i - 1]] ?? null;
    const credits = /^([\d,]+) credits\/min$/.exec(lines[i + 3]);
    if (!section || !/^\d+ CPU$/.test(lines[i + 1]) || !/^[\d.]+ GB RAM$/.test(lines[i + 2]) || !credits) continue;
    rows.push({
      provider: "circleci",
      sku: `${section}/${lines[i]}`,
      os: "linux",
      arch: section === "arm" ? "arm64" : "x86_64",
      vcpu: Number(lines[i + 1].split(" ")[0]),
      ram_gb: parseFloat(lines[i + 2]),
      unit: "minute",
      usd: Number((Number(credits[1].replace(/,/g, "")) * CIRCLECI_USD_PER_CREDIT).toFixed(6)),
      source_url: sourceUrl,
      fetched_at: fetchedAt
    });
  }
  return rows;
}

/** Rows -> `{ sku_label: usd_per_minute }` using SKU_LABEL_MAP. */
export function toLabelRates(rows) {
  const rates = {};
  for (const row of rows) {
    const label = SKU_LABEL_MAP[row.provider]?.[row.sku];
    if (label) rates[label] = row.usd;
  }
  return rates;
}

// ---- Sanity gate ----

/**
 * Compare a new run with the last published rates. Returns the rates to publish and the review list.
 * A label that moved more than `threshold` (relative) or disappeared keeps its previous rate.
 */
export function sanityGate(previous, next, threshold = GATE_THRESHOLD) {
  const publish = {};
  const review = [];
  for (const [label, prev] of Object.entries(previous)) {
    if (!(label in next)) {
      publish[label] = prev;
      review.push({ label, previous_usd: prev, next_usd: null, reason: "disappeared" });
      continue;
    }
    const cur = next[label];
    if (prev > 0 && Math.abs(cur - prev) / prev > threshold) {
      publish[label] = prev;
      review.push({ label, previous_usd: prev, next_usd: cur, reason: "changed_over_25pct" });
    } else {
      publish[label] = cur;
    }
  }
  for (const [label, cur] of Object.entries(next)) {
    if (!(label in previous)) publish[label] = cur;
  }
  return { publish, review };
}

// ---- Hashing, signing, envelope ----

const enc = new TextEncoder();

export function bytesToHex(bytes) {
  return [...bytes].map((b) => b.toString(16).padStart(2, "0")).join("");
}

export function hexToBytes(hex) {
  return Uint8Array.from(hex.match(/../g) || [], (h) => parseInt(h, 16));
}

async function sha256Hex(text) {
  return bytesToHex(new Uint8Array(await crypto.subtle.digest("SHA-256", enc.encode(text))));
}

/** Signs the raw payload bytes; returns the hex signature. The key never leaves the worker. */
export async function signPayload(payloadText, pkcs8Base64, subtle = crypto.subtle) {
  const der = Uint8Array.from(atob(pkcs8Base64.trim()), (c) => c.charCodeAt(0));
  const key = await subtle.importKey("pkcs8", der, ED25519, false, ["sign"]);
  const sig = await subtle.sign(ED25519, key, enc.encode(payloadText));
  return bytesToHex(new Uint8Array(sig));
}

export function buildEnvelope({ payloadText, signatureHex, catalogVersion, fetchedAt, keyId = "catalog-2026-11" }) {
  return JSON.stringify({
    alg: "Ed25519",
    key_id: keyId,
    catalog_version: catalogVersion,
    fetched_at: fetchedAt,
    payload_hex: bytesToHex(enc.encode(payloadText)),
    signature_hex: signatureHex
  });
}

// ---- Cron ----

async function fetchText(fetchImpl, url) {
  const res = await fetchImpl(url, { headers: { "user-agent": "minici-price-cron/1" } });
  if (!res.ok) throw new Error(`HTTP ${res.status}`);
  return res.text();
}

async function readPreviousRates(env) {
  const raw = await env.MINICI_KV.get(CATALOG_KV_KEY);
  if (!raw) return {};
  try {
    const payloadText = new TextDecoder().decode(hexToBytes(JSON.parse(raw).payload_hex));
    return JSON.parse(payloadText).rates || {};
  } catch {
    return {};
  }
}

/** Runs the nightly CI-vendor catalog job. `fetchImpl` is injectable for tests. */
export async function runPriceCron(env, { fetchImpl = fetch, now = () => new Date() } = {}) {
  const fetchedAt = now().toISOString();
  const rows = [];
  const sourceErrors = [];

  // A source that answers but parses to zero rows is a failure too: its SKUs then stay held.
  const collect = (source, parsed) => {
    if (parsed.length === 0) throw new Error("parse_empty");
    rows.push(...parsed);
  };
  try {
    collect("github", parseGithubRunnerPricing(htmlToCellText(await fetchText(fetchImpl, SOURCE_URLS.github)), fetchedAt));
  } catch (err) {
    sourceErrors.push({ source: "github", error: String(err.message || err) });
  }
  try {
    const doc = JSON.parse(await fetchText(fetchImpl, SOURCE_URLS.aws));
    collect("aws", parseAwsPriceListJson(doc, fetchedAt));
  } catch (err) {
    sourceErrors.push({ source: "aws", error: String(err.message || err) });
  }
  try {
    collect("gcp", parseGcpCloudBuildPricing(htmlToCellText(await fetchText(fetchImpl, SOURCE_URLS.gcp)), fetchedAt));
  } catch (err) {
    sourceErrors.push({ source: "gcp", error: String(err.message || err) });
  }
  try {
    collect("circleci", parseCircleciResourceClasses(htmlToCellText(await fetchText(fetchImpl, SOURCE_URLS.circleci)), fetchedAt));
  } catch (err) {
    sourceErrors.push({ source: "circleci", error: String(err.message || err) });
  }

  const previous = await readPreviousRates(env);
  const { publish, review } = sanityGate(previous, toLabelRates(rows));
  for (const r of sourceErrors) review.push({ label: `source:${r.source}`, previous_usd: null, next_usd: null, reason: "fetch_failed" });

  const ratesJson = JSON.stringify(publish, Object.keys(publish).sort());
  const catalogVersion = `${fetchedAt.slice(0, 10).replace(/-/g, ".")}-${(await sha256Hex(ratesJson)).slice(0, 8)}`;
  const payloadText = JSON.stringify({ catalog_version: catalogVersion, generated_at: fetchedAt, rates: publish, review_count: review.length });
  const signatureHex = await signPayload(payloadText, env.CATALOG_SIGNING_KEY);
  await env.MINICI_KV.put(CATALOG_KV_KEY, buildEnvelope({ payloadText, signatureHex, catalogVersion, fetchedAt }));

  if (env.MINICI_D1) {
    const stmts = [];
    for (const row of rows) {
      const label = SKU_LABEL_MAP[row.provider]?.[row.sku];
      if (!label) continue;
      const status = review.some((r) => r.label === label) ? "pending" : "published";
      stmts.push(
        env.MINICI_D1.prepare(
          "INSERT OR REPLACE INTO ci_skus (catalog_version, label, provider, sku, os, arch, vcpu, ram_gb, unit, usd, rounding, source_url, fetched_at, status) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
        ).bind(catalogVersion, label, row.provider, row.sku, row.os ?? null, row.arch ?? null, row.vcpu ?? null, row.ram_gb ?? null, row.unit, row.usd, row.rounding ?? null, row.source_url, row.fetched_at, status)
      );
    }
    for (const r of review) {
      stmts.push(
        env.MINICI_D1.prepare(
          "INSERT INTO price_review (checked_at, catalog_version, label, previous_usd, next_usd, reason) VALUES (?,?,?,?,?,?)"
        ).bind(fetchedAt, catalogVersion, r.label, r.previous_usd, r.next_usd, r.reason)
      );
    }
    if (stmts.length) await env.MINICI_D1.batch(stmts);
  }

  for (const r of review) console.warn(`[price-cron] review ${r.reason}: ${r.label} prev=${r.previous_usd} next=${r.next_usd}`);
  return { catalog_version: catalogVersion, published: Object.keys(publish).length, review, source_errors: sourceErrors.map((e) => e.source) };
}

// ---- HTTP routes ----

const JSON_HEADERS = { "content-type": "application/json; charset=utf-8" };

/** GET /api/catalog/latest: the signed envelope, edge cacheable for 1h, with ETag. */
export async function handleCatalogLatest(request, env) {
  const body = await env.MINICI_KV.get(CATALOG_KV_KEY);
  if (!body) {
    return new Response(JSON.stringify({ error: "catalog_not_published" }), { status: 404, headers: JSON_HEADERS });
  }
  const etag = `"${(await sha256Hex(body)).slice(0, 32)}"`;
  const headers = { ...JSON_HEADERS, etag, "cache-control": "public, max-age=3600" };
  if (request.headers.get("if-none-match") === etag) return new Response(null, { status: 304, headers });
  return new Response(request.method === "HEAD" ? null : body, { status: 200, headers });
}

const INFRACOST_QUERY = `query($region: String!, $instance: String!) {
  products(filter: {vendorName: "aws", service: "AmazonEC2", productFamily: "Compute Instance", region: $region,
    attributeFilters: [{key: "instanceType", value: $instance}, {key: "tenancy", value: "Shared"},
      {key: "operatingSystem", value: "Linux"}, {key: "capacitystatus", value: "Used"}, {key: "preInstalledSw", value: "NA"}]}) {
    prices(filter: {purchaseOption: "on_demand"}) { USD }
  }
}`;

/**
 * GET /v1/cloud/price?provider=aws&region=us-east-1&instance_type=c6i.xlarge (paid entitlement required).
 * Server-side only: INFRACOST_API_KEY is sent to Infracost, never to the caller. Cached 24h in KV.
 * Terms: confirm Infracost's API terms allow serving their prices to paying users, or self-host
 * the open-source cloud-pricing-api instead.
 */
export async function handleCloudPrice(url, env, fetchImpl = fetch, now = () => Date.now()) {
  const provider = url.searchParams.get("provider") || "aws";
  const region = url.searchParams.get("region") || "";
  const instance = url.searchParams.get("instance_type") || "";
  if (provider !== "aws") {
    return json(501, { error: "provider_not_wired", message: "Only aws is wired to Infracost in this release." });
  }
  if (!/^[a-z]{2}(-[a-z]+)+-\d$/.test(region) || !/^[a-z0-9]+\.[a-z0-9]+$/.test(instance)) {
    return json(400, { error: "invalid_region_or_instance_type" });
  }
  const cacheKey = `infracost:v1:${provider}:${region}:${instance}`;
  const cached = await env.MINICI_KV.get(cacheKey);
  if (cached) return json(200, { ...JSON.parse(cached), cache: "hit" });

  if (!env.INFRACOST_API_KEY) return json(503, { error: "cloud_pricing_not_configured" });
  const res = await fetchImpl("https://pricing.api.infracost.io/graphql", {
    method: "POST",
    headers: { "content-type": "application/json", "x-api-key": env.INFRACOST_API_KEY },
    body: JSON.stringify({ query: INFRACOST_QUERY, variables: { region, instance } })
  });
  if (!res.ok) return json(502, { error: "upstream_pricing_error", status: res.status });
  const data = await res.json();
  const usdPerHour = Number(data?.data?.products?.[0]?.prices?.[0]?.USD);
  if (!Number.isFinite(usdPerHour)) return json(404, { error: "instance_price_not_found" });

  const result = {
    provider,
    region,
    instance_type: instance,
    usd_per_hour: usdPerHour,
    usd_per_min: usdPerHour / 60,
    source: "infracost",
    fetched_at: new Date(now()).toISOString()
  };
  await env.MINICI_KV.put(cacheKey, JSON.stringify(result), { expirationTtl: INFRACOST_CACHE_TTL_SECS });
  return json(200, { ...result, cache: "miss" });
}

function json(status, body) {
  return new Response(JSON.stringify(body), { status, headers: JSON_HEADERS });
}
