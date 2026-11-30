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
  azure: "https://azure.microsoft.com/en-us/pricing/details/devops/azure-devops-services/",
  circleciResources: "https://circleci.com/product/features/resource-classes/",
  circleciPricing: "https://circleci.com/pricing/",
  gitlabMinutes: "https://docs.gitlab.com/ci/pipelines/compute_minutes/",
  gitlabPricing: "https://about.gitlab.com/pricing/",
  bitbucket: "https://www.atlassian.com/software/bitbucket/pricing",
  blacksmith: "https://www.blacksmith.sh/pricing",
  warpbuild: "https://www.warpbuild.com/pricing",
  buildjet: "https://buildjet.com/for-github-actions/docs/about/pricing"
};

// Source SKU -> embedded catalog `sku_label` (what the CLI looks up). Unmapped SKUs are ignored.
// Keys are the parser's sku strings: CircleCI `section/size`, GitLab `runner/size`.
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
  // Parallel-job price ($/month) is not a per-minute rate: the row maps to the label but is never published.
  "azure-pipelines": {
    "parallel-job-month": "azure-pipelines-ms-hosted"
  },
  circleci: {
    "(x86) Docker/Small": "docker-small",
    "(x86) Docker/Medium": "docker-medium",
    "(x86) Docker/Medium+": "docker-medium+",
    "(x86) Docker/Large": "docker-large",
    "(x86) Docker/X-large": "docker-xlarge",
    "(x86) Docker/2 X-large": "docker-2xlarge",
    "(x86) Docker/2 X-large+": "docker-2xlarge+",
    "(x86) Docker (Gen 2)/Small": "docker-small.gen2",
    "(x86) Docker (Gen 2)/Medium": "docker-medium.gen2",
    "(x86) Docker (Gen 2)/Medium+": "docker-medium+.gen2",
    "(x86) Docker (Gen 2)/Large": "docker-large.gen2",
    "(x86) Docker (Gen 2)/X-large": "docker-xlarge.gen2",
    "(x86) Docker (Gen 2)/2 X-large": "docker-2xlarge.gen2",
    "(x86) Docker (Gen 2)/2 X-large+": "docker-2xlarge+.gen2",
    "(Arm) Docker/Medium": "circleci-arm-medium",
    "(Arm) Docker/Large": "arm.large",
    "(Arm) Docker/X-large": "arm.xlarge",
    "(Arm) Docker/2 X-large": "arm.2xlarge"
  },
  "gitlab-ci": {
    "Linux x86-64/small": "saas-linux-small-amd64",
    "Linux x86-64/medium": "saas-linux-medium-amd64",
    "Linux x86-64/large": "saas-linux-large-amd64",
    "macOS M1/medium": "saas-macos-medium-m1"
  },
  bitbucket: {
    "1x": "bitbucket-1x",
    "2x": "bitbucket-2x"
  },
  // Three microVM vendors share one embedded 2 vCPU x64 SKU; the first vendor in VENDOR_SOURCES that parses wins.
  blacksmith: { "ubuntu-x64-2vcpu": "third-party-microvm-2vcpu" },
  warpbuild: { "linux-x86-64-2vcpu": "third-party-microvm-2vcpu" },
  buildjet: { "buildjet-2vcpu-ubuntu-2204": "third-party-microvm-2vcpu" }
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

// ---- Parsers for the other vendors (fixtures in docs/pricing-sources) ----

// Pages are read as `| cell` lines (htmlToCellText output); each line is stripped of the leading `| `.
const cellLines = (text) => text.split("\n").map((l) => l.trim().replace(/^\|\s*/, "").trim());
const roundUsd = (n) => Math.round(n * 1e6) / 1e6;
const minuteRow = (provider, sku, usd, sourceUrl, fetchedAt, extra = {}) => ({
  provider,
  sku,
  unit: "minute",
  usd: roundUsd(usd),
  source_url: sourceUrl,
  fetched_at: fetchedAt,
  ...extra
});
// Every row a new parser returns must map to an embedded SKU; anything else is dropped before the gate.
const keepMapped = (rows) => rows.filter((r) => SKU_LABEL_MAP[r.provider]?.[r.sku]);
// First `$rate` line within `span` lines after `from` (`$0.004`, `$0.004 / min`).
const findRate = (lines, from, span) => {
  for (let j = from + 1; j <= Math.min(from + span, lines.length - 1); j++) {
    const m = /^\$(\d+(?:\.\d+)?)(?:\s*\/\s*min)?$/.exec(lines[j]);
    if (m) return Number(m[1]);
  }
  return null;
};

/** GCP Cloud Build pricing: the `e2-standard-2` row carries its per-minute price in the same table row. */
export function parseGcpCloudBuildPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.gcp) {
  const lines = cellLines(text);
  const i = lines.indexOf("e2-standard-2");
  const rate = i < 0 ? null : findRate(lines, i, 8);
  return rate == null ? [] : keepMapped([minuteRow("gcp-cloud-build", "e2-standard-2", rate, sourceUrl, fetchedAt)]);
}

/** Azure DevOps pricing: `$40 per extra Microsoft-hosted CI/CD parallel job` (USD per job per month, not per minute). */
export function parseAzurePipelinesPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.azure) {
  const m = /\$(\d+(?:\.\d+)?) per extra Microsoft-hosted CI\/CD parallel job/.exec(text);
  if (!m) return [];
  return keepMapped([
    { provider: "azure-pipelines", sku: "parallel-job-month", os: "Microsoft-hosted", unit: "parallel_job_month", usd: Number(m[1]), source_url: sourceUrl, fetched_at: fetchedAt }
  ]);
}

/** CircleCI pricing: `$15 for every additional 25,000 credits` -> USD per credit (null when absent). */
export function parseCircleciCreditUsd(text) {
  const m = /\$(\d+(?:\.\d+)?) for every additional ([\d,]+) credits/.exec(text);
  return m ? Number(m[1]) / Number(m[2].replace(/,/g, "")) : null;
}

const CIRCLE_SIZES = new Set(["Small", "Medium", "Medium+", "Large", "X-large", "2 X-large", "2 X-large+"]);

/**
 * CircleCI resource-classes page: a section header (`(x86) Docker`), then per size `N CPU` and `N credits/min`.
 * USD/min = credits/min x USD per credit.
 */
export function parseCircleciResourceClasses(text, usdPerCredit, fetchedAt, sourceUrl = SOURCE_URLS.circleciResources) {
  if (!Number.isFinite(usdPerCredit)) return [];
  const rows = [];
  let section = null;
  let size = null;
  let vcpu = null;
  for (const line of cellLines(text)) {
    if (/^(\(.+\)|Linux VM).*(Docker|VM)/.test(line)) {
      section = line;
      size = null;
    } else if (CIRCLE_SIZES.has(line) && section) {
      size = line;
      vcpu = null;
    } else if (/^\d+ CPU$/.test(line) && size) {
      vcpu = Number(line.split(" ")[0]);
    } else if (/^\d+(?:\.\d+)? credits\/min$/.test(line) && size) {
      const credits = Number(line.split(" ")[0]);
      rows.push(
        minuteRow("circleci", `${section}/${size}`, credits * usdPerCredit, sourceUrl, fetchedAt, {
          os: section,
          arch: /\(Arm\)/.test(section) ? "arm64" : "x86_64",
          vcpu,
          credits_per_min: credits
        })
      );
      size = null;
    }
  }
  return keepMapped(rows);
}

/** GitLab compute-minutes page: `runner | size | cost factor` rows (minutes billed per job minute). */
export function parseGitlabCostFactors(text) {
  const lines = cellLines(text);
  const factors = {};
  for (let i = 2; i < lines.length; i++) {
    if (/^\d+(?:\.\d+)?(?: \(Beta\))?$/.test(lines[i])) {
      const runner = lines[i - 2].replace(/ \(default\)$/, "");
      factors[`${runner}/${lines[i - 1]}`] = Number(lines[i].replace(/ \(Beta\)$/, ""));
    }
  }
  return factors;
}

/** GitLab pricing page: `Compute Minutes` / `$10` / `per 1,000 minutes` -> USD per compute minute. */
export function parseGitlabExtraMinutePrice(text) {
  const lines = cellLines(text);
  for (let i = 0; i + 2 < lines.length; i++) {
    const usd = /^\$(\d+(?:\.\d+)?)$/.exec(lines[i + 1]);
    const mins = /^per ([\d,]+) minutes/.exec(lines[i + 2]);
    if (lines[i] === "Compute Minutes" && usd && mins) return Number(usd[1]) / Number(mins[1].replace(/,/g, ""));
  }
  return null;
}

/** GitLab: USD/min = cost factor x USD per compute minute (factor 1 = $0.010/min at $10 per 1,000 minutes). */
export function parseGitlabComputeRows(minutesText, pricingText, fetchedAt, sourceUrl = SOURCE_URLS.gitlabMinutes) {
  const perMinute = parseGitlabExtraMinutePrice(pricingText);
  if (!perMinute) return [];
  return keepMapped(
    Object.entries(parseGitlabCostFactors(minutesText)).map(([sku, factor]) =>
      minuteRow("gitlab-ci", sku, factor * perMinute, sourceUrl, fetchedAt)
    )
  );
}

/**
 * Bitbucket pricing: `Get 1,000 more minutes ... for $10 a month` -> USD per build minute.
 * A 2x runner bills 2 build minutes per minute (the page's own example), so 2x = 2 x the base rate.
 */
export function parseBitbucketBuildMinutes(text, fetchedAt, sourceUrl = SOURCE_URLS.bitbucket) {
  const extra = /Get ([\d,]+) more minutes[^$]*\$(\d+(?:\.\d+)?) a month/.exec(text);
  if (!extra || !/2×\s*runner/.test(text)) return [];
  const perMinute = Number(extra[2]) / Number(extra[1].replace(/,/g, ""));
  return keepMapped([
    minuteRow("bitbucket", "1x", perMinute, sourceUrl, fetchedAt),
    minuteRow("bitbucket", "2x", perMinute * 2, sourceUrl, fetchedAt)
  ]);
}

/** Blacksmith pricing: the Ubuntu x64 card (2 vCPU default) -> `$rate` then `/min`. */
export function parseBlacksmithPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.blacksmith) {
  const lines = cellLines(text);
  const i = lines.indexOf("Ubuntu x64");
  const rate = i < 0 ? null : findRate(lines, i, 3);
  return rate == null ? [] : keepMapped([minuteRow("blacksmith", "ubuntu-x64-2vcpu", rate, sourceUrl, fetchedAt)]);
}

/** WarpBuild pricing: Linux (x86-64) table, `2vCPU, 8GB RAM` row -> `$rate`. */
export function parseWarpbuildPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.warpbuild) {
  const lines = cellLines(text);
  const section = lines.indexOf("Cloud Runners - Linux (x86-64)");
  const i = section < 0 ? -1 : lines.indexOf("2vCPU, 8GB RAM", section);
  const rate = i < 0 ? null : findRate(lines, i, 2);
  return rate == null ? [] : keepMapped([minuteRow("warpbuild", "linux-x86-64-2vcpu", rate, sourceUrl, fetchedAt)]);
}

/** BuildJet pricing: the `buildjet-2vcpu-ubuntu-2204` runner tag -> `$rate / min`. */
export function parseBuildjetPricing(text, fetchedAt, sourceUrl = SOURCE_URLS.buildjet) {
  const lines = cellLines(text);
  const i = lines.indexOf("buildjet-2vcpu-ubuntu-2204");
  const rate = i < 0 ? null : findRate(lines, i, 2);
  return rate == null ? [] : keepMapped([minuteRow("buildjet", "buildjet-2vcpu-ubuntu-2204", rate, sourceUrl, fetchedAt)]);
}

/**
 * Every vendor the nightly job reads. `urls` are fetched in order and `parse` gets their texts in the same order.
 * Live HTML is converted with htmlToCellText; saved fixtures are already in cell form (the conversion is idempotent).
 */
export const VENDOR_SOURCES = [
  { id: "github-actions", urls: [SOURCE_URLS.github], parse: ([t], at) => keepMapped(parseGithubRunnerPricing(htmlToCellText(t), at)) },
  { id: "aws-codebuild", urls: [SOURCE_URLS.aws], parse: ([t], at) => keepMapped(parseAwsPriceListJson(JSON.parse(t), at)) },
  { id: "gcp-cloud-build", urls: [SOURCE_URLS.gcp], parse: ([t], at) => parseGcpCloudBuildPricing(htmlToCellText(t), at) },
  { id: "azure-pipelines", urls: [SOURCE_URLS.azure], parse: ([t], at) => parseAzurePipelinesPricing(htmlToCellText(t), at) },
  {
    id: "circleci",
    urls: [SOURCE_URLS.circleciResources, SOURCE_URLS.circleciPricing],
    parse: ([r, p], at) => parseCircleciResourceClasses(htmlToCellText(r), parseCircleciCreditUsd(htmlToCellText(p)), at)
  },
  {
    id: "gitlab-ci",
    urls: [SOURCE_URLS.gitlabMinutes, SOURCE_URLS.gitlabPricing],
    parse: ([m, p], at) => parseGitlabComputeRows(htmlToCellText(m), htmlToCellText(p), at)
  },
  { id: "bitbucket", urls: [SOURCE_URLS.bitbucket], parse: ([t], at) => parseBitbucketBuildMinutes(htmlToCellText(t), at) },
  { id: "blacksmith", urls: [SOURCE_URLS.blacksmith], parse: ([t], at) => parseBlacksmithPricing(htmlToCellText(t), at) },
  { id: "warpbuild", urls: [SOURCE_URLS.warpbuild], parse: ([t], at) => parseWarpbuildPricing(htmlToCellText(t), at) },
  { id: "buildjet", urls: [SOURCE_URLS.buildjet], parse: ([t], at) => parseBuildjetPricing(htmlToCellText(t), at) }
];

/** Rows -> `{ sku_label: usd_per_minute }` using SKU_LABEL_MAP. Per-minute rows only; the first row wins a label. */
export function toLabelRates(rows) {
  const rates = {};
  for (const row of rows) {
    const label = SKU_LABEL_MAP[row.provider]?.[row.sku];
    if (label && row.unit === "minute" && !(label in rates)) rates[label] = row.usd;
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
export async function runPriceCron(env, { fetchImpl = fetch, now = () => new Date(), vendors = VENDOR_SOURCES } = {}) {
  const fetchedAt = now().toISOString();
  const rows = [];
  const failures = [];

  // A vendor whose page cannot be fetched, or parses to zero rows (or throws), publishes nothing new:
  // its labels keep the previous rate and it is recorded as fetch_failed / parse_failed.
  for (const vendor of vendors) {
    let texts;
    try {
      texts = await Promise.all(vendor.urls.map((url) => fetchText(fetchImpl, url)));
    } catch (err) {
      failures.push({ vendor: vendor.id, reason: "fetch_failed", error: String(err.message || err) });
      continue;
    }
    let parsed = [];
    try {
      parsed = vendor.parse(texts, fetchedAt);
    } catch {
      parsed = [];
    }
    if (parsed.length === 0) failures.push({ vendor: vendor.id, reason: "parse_failed" });
    else rows.push(...parsed);
  }

  const previous = await readPreviousRates(env);
  const failedLabels = new Set(failures.flatMap((f) => Object.values(SKU_LABEL_MAP[f.vendor] || {})));
  const gate = sanityGate(previous, toLabelRates(rows));
  const publish = gate.publish;
  // A failed vendor's labels are reported once as a source failure, not as "disappeared" SKUs.
  const review = gate.review.filter((r) => !failedLabels.has(r.label));
  for (const f of failures) review.push({ label: `source:${f.vendor}`, previous_usd: null, next_usd: null, reason: f.reason });

  const ratesJson = JSON.stringify(publish, Object.keys(publish).sort());
  const catalogVersion = `${fetchedAt.slice(0, 10).replace(/-/g, ".")}-${(await sha256Hex(ratesJson)).slice(0, 8)}`;
  const payloadText = JSON.stringify({ catalog_version: catalogVersion, generated_at: fetchedAt, rates: publish, review_count: review.length });
  const signatureHex = await signPayload(payloadText, env.CATALOG_SIGNING_KEY);
  await env.MINICI_KV.put(CATALOG_KV_KEY, buildEnvelope({ payloadText, signatureHex, catalogVersion, fetchedAt }));

  if (env.MINICI_D1) {
    const stmts = [];
    for (const row of rows) {
      const label = SKU_LABEL_MAP[row.provider]?.[row.sku];
      if (!label || row.unit !== "minute") continue;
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
  return { catalog_version: catalogVersion, published: Object.keys(publish).length, review, source_errors: failures.map((f) => f.vendor) };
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
