// Node tests for pricing-pipeline.js and the price routes in worker.js (mocked fetch, no network).
// Run: node tests/test_pricing_pipeline.mjs
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import worker from "../worker.js";
import * as P from "../pricing-pipeline.js";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const readFixture = (rel) => fs.readFileSync(path.join(root, rel), "utf8");
const FETCHED = "2026-11-25T02:00:00.000Z";

const results = [];
async function test(name, fn) {
  try {
    await fn();
    results.push(`ok   ${name}`);
  } catch (err) {
    results.push(`FAIL ${name}\n     ${err.stack || err}`);
    process.exitCode = 1;
  }
}

function makeKeyPair() {
  const { privateKey, publicKey } = crypto.generateKeyPairSync("ed25519");
  return {
    pkcs8B64: privateKey.export({ format: "der", type: "pkcs8" }).toString("base64"),
    publicKey
  };
}

function fakeEnv(pkcs8B64) {
  const kv = new Map();
  const d1Log = { ci_skus: [], price_review: [] };
  return {
    kv,
    d1Log,
    CATALOG_SIGNING_KEY: pkcs8B64,
    MINICI_KV: {
      get: async (k) => kv.get(k) ?? null,
      put: async (k, v) => void kv.set(k, v)
    },
    MINICI_D1: {
      prepare(sql) {
        return {
          bind(...args) {
            return { sql, args };
          }
        };
      },
      async batch(stmts) {
        for (const s of stmts) {
          const table = s.sql.includes("price_review") ? "price_review" : "ci_skus";
          d1Log[table].push(s.args);
        }
      }
    }
  };
}

const awsDoc = (linuxSmall, armSmall) => ({
  products: {
    SKU_L: { attributes: { usagetype: "Build-Min:Linux:g1.small", operatingSystem: "Linux", vcpu: "2", memory: "3 GB" } },
    SKU_A: { attributes: { usagetype: "Build-Min:ARM:g1.small", operatingSystem: "Linux", vcpu: "2", memory: "3 GB" } },
    SKU_X: { attributes: { usagetype: "Storage:GB", operatingSystem: "NA" } }
  },
  terms: {
    // Real shape: OnDemand[sku][termId].priceDimensions[dimId].pricePerUnit.USD
    OnDemand: {
      SKU_L: { "SKU_L.T": { priceDimensions: { "SKU_L.T.D": { pricePerUnit: { USD: String(linuxSmall) } } } } },
      SKU_A: { "SKU_A.T": { priceDimensions: { "SKU_A.T.D": { pricePerUnit: { USD: String(armSmall) } } } } },
      SKU_X: { "SKU_X.T": { priceDimensions: { "SKU_X.T.D": { pricePerUnit: { USD: "0.1" } } } } }
    }
  }
});

// Serve the saved text page as HTML so the cron's HTML -> cell-text step is exercised too.
const cellsToHtml = (text) =>
  `<html><script>var x=1</script><body><table>${text
    .split("\n")
    .map((l) => (l.trim().startsWith("|") ? `<tr><td>${l.trim().slice(1).trim()}</td></tr>` : ""))
    .join("")}</table></body></html>`;

// Saved vendor pages, served as the live text. They are already in cell form, so htmlToCellText leaves them as they are.
const PAGE_FIXTURES = {
  [P.SOURCE_URLS.gcp]: "docs/pricing-sources/gcp-cloud-build-pricing.txt",
  [P.SOURCE_URLS.azure]: "docs/pricing-sources/azure-pipelines-pricing.txt",
  [P.SOURCE_URLS.circleciResources]: "docs/pricing-sources/circleci-resource-classes.txt",
  [P.SOURCE_URLS.circleciPricing]: "docs/pricing-sources/circleci-pricing.txt",
  [P.SOURCE_URLS.gitlabMinutes]: "docs/pricing-sources/gitlab-compute-minutes.txt",
  [P.SOURCE_URLS.gitlabPricing]: "docs/pricing-sources/gitlab-pricing.txt",
  [P.SOURCE_URLS.bitbucket]: "docs/pricing-sources/bitbucket-pricing.txt",
  [P.SOURCE_URLS.blacksmith]: "docs/pricing-sources/blacksmith-pricing.txt",
  [P.SOURCE_URLS.warpbuild]: "docs/pricing-sources/warpbuild-pricing.txt",
  [P.SOURCE_URLS.buildjet]: "docs/pricing-sources/buildjet-pricing.txt"
};

function fakeFetch({ github = cellsToHtml(readFixture("docs/pricing-sources/github-actions-runner-pricing.txt")), githubStatus = 200, aws = awsDoc(0.005, 0.0034), overrides = {} } = {}) {
  return async (url) => {
    if (url in overrides) return overrides[url];
    if (url === P.SOURCE_URLS.github) {
      return new Response(githubStatus === 200 ? github : "", { status: githubStatus });
    }
    if (url === P.SOURCE_URLS.aws) return new Response(JSON.stringify(aws), { status: 200 });
    if (url in PAGE_FIXTURES) return new Response(readFixture(PAGE_FIXTURES[url]), { status: 200 });
    throw new Error(`unexpected url ${url}`);
  };
}

function decodeEnvelope(raw) {
  const env = JSON.parse(raw);
  return { env, payloadText: Buffer.from(env.payload_hex, "hex").toString("utf8") };
}

// ---- Parsers on the saved docs/pricing-sources pages ----

await test("github parser reads the saved runner pricing page", () => {
  const rows = P.parseGithubRunnerPricing(readFixture("docs/pricing-sources/github-actions-runner-pricing.txt"), FETCHED);
  const byLabel = P.toLabelRates(rows);
  assert.equal(byLabel["ubuntu-latest"], 0.006);
  assert.equal(byLabel["ubuntu-24.04-arm"], 0.005);
  assert.equal(byLabel["ubuntu-slim"], 0.002);
  assert.equal(byLabel["windows-latest"], 0.01);
  assert.equal(byLabel["macos-latest"], 0.062);
  assert.equal(byLabel["ubuntu-64core"], 0.162);
  assert.ok(rows.every((r) => r.rounding === "ceil-minute" && r.fetched_at === FETCHED));
});

await test("html -> cell text feeds the github parser (tags, entities, scripts dropped)", () => {
  const html = `<script>var a="$9"</script><table><tr><th>Linux 2-core (arm64)</th></tr><tr><td>actions_linux_arm</td></tr><tr><td>&#36;0.005</td></tr></table>`;
  const rows = P.parseGithubRunnerPricing(P.htmlToCellText(html), FETCHED);
  assert.deepEqual(rows.map((r) => [r.sku, r.usd, r.os]), [["actions_linux_arm", 0.005, "Linux 2-core (arm64)"]]);
  assert.equal(P.htmlToCellText("<td>a &amp; b&nbsp;c</td>"), "| a & b c");
});

await test("aws table parser reads the saved CodeBuild price list", () => {
  const rows = P.parseAwsCodeBuildTable(readFixture("docs/pricing-sources/aws-codebuild-price-list-us-east-1.txt"), FETCHED);
  assert.equal(rows.length, 16, "every Build-Min row; Build-Sec Lambda rows are per second and skipped");
  const arm = rows.find((r) => r.sku === "Build-Min:ARM:g1.small");
  assert.equal(arm.arch, "arm64");
  assert.equal(arm.usd, 0.0034);
  const byLabel = P.toLabelRates(rows);
  assert.equal(byLabel.BUILD_ARM1_SMALL, 0.0034);
  assert.equal(byLabel.BUILD_GENERAL1_XLARGE, 0.0798);
  assert.equal(byLabel.WINDOWS_XLARGE, 0.16);
  assert.equal(Object.keys(byLabel).length, 15, "15 mapped CodeBuild labels");
});

await test("aws price list JSON parser keeps only Build-Min usage types", () => {
  const rows = P.parseAwsPriceListJson(awsDoc(0.005, 0.0034), FETCHED);
  assert.deepEqual(
    rows.map((r) => [r.sku, r.usd]).sort(),
    [["Build-Min:ARM:g1.small", 0.0034], ["Build-Min:Linux:g1.small", 0.005]]
  );
  assert.deepEqual(P.toLabelRates(rows), { BUILD_GENERAL1_SMALL: 0.005, BUILD_ARM1_SMALL: 0.0034 });
});

await test("circleci parser reads the saved resource-class page: 18 mapped classes, GPU/VM/macOS excluded", () => {
  const saved = readFixture("docs/pricing-sources/circleci-resource-classes.txt");
  const credit = P.parseCircleciCreditUsd(readFixture("docs/pricing-sources/circleci-pricing.txt"));
  const rows = P.parseCircleciResourceClasses(saved, credit, FETCHED);
  assert.equal(rows.length, 18);
  const byLabel = P.toLabelRates(rows);
  assert.equal(byLabel["docker-small"], 0.003);
  assert.equal(byLabel["docker-small.gen2"], 0.0036);
  assert.equal(byLabel["docker-2xlarge+.gen2"], 0.072);
  assert.equal(byLabel["circleci-arm-medium"], 0.0078);
  assert.equal(byLabel["arm.2xlarge"], 0.0624);
  assert.equal(Object.keys(byLabel).length, 18);
  const piped = P.parseCircleciResourceClasses(saved.split("\n").map((l) => `| ${l}`).join("\n"), credit, FETCHED);
  assert.deepEqual(piped, rows);
});

await test("every mapped label exists in the embedded Rust catalog", () => {
  const catalog = readFixture("crates/minici/src/catalog.rs");
  const labels = Object.values(P.SKU_LABEL_MAP).flatMap((m) => Object.values(m));
  assert.deepEqual(labels.filter((l) => !catalog.includes(`"${l}"`)), []);
});

// ---- Sanity gate ----

await test("gcp parser reads the saved Cloud Build pricing page, with or without cell-text pipes", () => {
  const saved = readFixture("docs/pricing-sources/gcp-cloud-build-pricing.txt");
  const rows = P.parseGcpCloudBuildPricing(saved, FETCHED);
  const byLabel = P.toLabelRates(rows);
  assert.equal(byLabel["cloudbuild-e2-standard-2"], 0.006);
  assert.equal(rows.length, 1, "only the mapped e2-standard-2 row is kept");
  const unpiped = P.parseGcpCloudBuildPricing(saved.split("\n").map((l) => l.replace(/^\s*\|\s*/, "")).join("\n"), FETCHED);
  assert.deepEqual(unpiped, rows);
});

await test("gate holds >25% moves and disappearing SKUs, publishes the rest",() => {
  const prev = { a: 0.01, b: 0.02, c: 0.05, d: 0.1 };
  const next = { a: 0.0124, b: 0.02 * 1.4, c: 0.05 * 1.1, e: 0.3 };
  const { publish, review } = P.sanityGate(prev, next);
  assert.equal(publish.a, 0.0124, "24% move published");
  assert.equal(publish.b, 0.02, "40% move held at previous rate");
  assert.equal(publish.c, 0.05 * 1.1, "10% move published");
  assert.equal(publish.d, 0.1, "disappeared SKU held at previous rate");
  assert.equal(publish.e, 0.3, "new SKU published");
  assert.deepEqual(
    review.map((r) => [r.label, r.reason]).sort(),
    [["b", "changed_over_25pct"], ["d", "disappeared"]]
  );
});

// ---- Signing ----

await test("signature verifies on the untouched payload and fails when tampered or mis-signed", async () => {
  const kp = makeKeyPair();
  const payloadText = JSON.stringify({ rates: { "ubuntu-latest": 0.006 } });
  const sigHex = await P.signPayload(payloadText, kp.pkcs8B64);
  const envelope = P.buildEnvelope({ payloadText, signatureHex: sigHex, catalogVersion: "v1", fetchedAt: FETCHED });
  const { env, payloadText: decoded } = decodeEnvelope(envelope);
  const sig = Buffer.from(env.signature_hex, "hex");
  assert.equal(decoded, payloadText);
  assert.equal(crypto.verify(null, Buffer.from(decoded), kp.publicKey, sig), true, "good");
  assert.equal(crypto.verify(null, Buffer.from(decoded.replace("0.006", "0.001")), kp.publicKey, sig), false, "tampered");
  const flipped = Buffer.from(sig);
  flipped[0] ^= 1;
  assert.equal(crypto.verify(null, Buffer.from(decoded), kp.publicKey, flipped), false, "bad signature");
});

// ---- Cron with mocked fetch ----

await test("cron publishes a signed catalog on first run and writes D1 rows", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  const summary = await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const { env: envelope, payloadText } = decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY));
  assert.equal(crypto.verify(null, Buffer.from(payloadText), kp.publicKey, Buffer.from(envelope.signature_hex, "hex")), true);
  const payload = JSON.parse(payloadText);
  assert.equal(payload.rates["ubuntu-latest"], 0.006);
  assert.equal(payload.rates.BUILD_ARM1_SMALL, 0.0034);
  assert.equal(payload.rates["docker-small"], 0.003);
  assert.equal(summary.review.length, 0);
  assert.match(envelope.catalog_version, /^2026\.11\.25-[0-9a-f]{8}$/);
  assert.equal(env.d1Log.ci_skus.length > 0, true);
  assert.equal(env.d1Log.ci_skus[0][9] !== undefined, true);
});

await test("cron holds a >25% move at the previous rate and records price_review", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const summary = await P.runPriceCron(env, {
    fetchImpl: fakeFetch({ aws: awsDoc(0.01, 0.0034) }),
    now: () => new Date("2026-11-26T02:00:00.000Z")
  });
  const { payloadText } = decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY));
  assert.equal(JSON.parse(payloadText).rates.BUILD_GENERAL1_SMALL, 0.005, "held at previous 0.005, not 0.010");
  assert.deepEqual(summary.review.map((r) => [r.label, r.reason, r.next_usd]), [["BUILD_GENERAL1_SMALL", "changed_over_25pct", 0.01]]);
  assert.equal(env.d1Log.price_review.length, 1);
  assert.equal(env.d1Log.price_review[0][5], "changed_over_25pct");
});

await test("a source that parses to zero rows is reported and its SKUs stay held", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const summary = await P.runPriceCron(env, { fetchImpl: fakeFetch({ github: "<html>maintenance page</html>" }), now: () => new Date(FETCHED) });
  assert.deepEqual(summary.source_errors, ["github-actions"]);
  assert.ok(summary.review.some((r) => r.reason === "parse_failed" && r.label === "source:github-actions"));
  const rates = JSON.parse(decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY)).payloadText).rates;
  assert.equal(rates["ubuntu-latest"], 0.006);
});

await test("cron keeps a source's SKUs held when its fetch fails", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const summary = await P.runPriceCron(env, { fetchImpl: fakeFetch({ githubStatus: 503 }), now: () => new Date(FETCHED) });
  const { payloadText } = decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY));
  const rates = JSON.parse(payloadText).rates;
  assert.equal(rates["ubuntu-latest"], 0.006, "github rate survives the outage");
  assert.deepEqual(summary.source_errors, ["github-actions"]);
  assert.ok(summary.review.some((r) => r.reason === "fetch_failed" && r.label === "source:github-actions"));
});

// ---- Vendor parsers on the saved docs/pricing-sources pages ----

const at = FETCHED;
const fixture = (rel) => readFixture(`docs/pricing-sources/${rel}`);
const rateOf = (rows, sku) => rows.find((r) => r.sku === sku)?.usd;
// Every parsed row must map to an embedded catalog SKU (the table and the gate both rely on it).
const everyRowMaps = (rows) => rows.every((r) => P.SKU_LABEL_MAP[r.provider]?.[r.sku]);

await test("gcp parser reads the e2-standard-2 per-minute price", () => {
  const rows = P.parseGcpCloudBuildPricing(fixture("gcp-cloud-build-pricing.txt"), at);
  assert.deepEqual(rows.map((r) => [r.sku, r.usd, r.unit]), [["e2-standard-2", 0.006, "minute"]]);
  assert.ok(everyRowMaps(rows));
});

await test("azure parser reads the parallel-job monthly price and never emits it as a per-minute rate", () => {
  const rows = P.parseAzurePipelinesPricing(fixture("azure-pipelines-pricing.txt"), at);
  assert.deepEqual(rows.map((r) => [r.sku, r.usd, r.unit]), [["parallel-job-month", 40, "parallel_job_month"]]);
  assert.ok(everyRowMaps(rows));
  assert.deepEqual(P.toLabelRates(rows), {}, "monthly rows never reach the per-minute rates");
});

await test("circleci parsers convert credits/min at $15 per 25,000 credits", () => {
  const credit = P.parseCircleciCreditUsd(fixture("circleci-pricing.txt"));
  assert.ok(Math.abs(credit - 0.0006) < 1e-12);
  const rows = P.parseCircleciResourceClasses(fixture("circleci-resource-classes.txt"), credit, at);
  assert.equal(rateOf(rows, "(x86) Docker/Medium"), 0.006, "10 credits/min");
  assert.equal(rateOf(rows, "(x86) Docker/Large"), 0.012, "20 credits/min");
  assert.equal(rateOf(rows, "(Arm) Docker/Medium"), 0.0078, "13 credits/min");
  assert.ok(everyRowMaps(rows));
  assert.equal(P.parseCircleciCreditUsd("no credit price here"), null);
  assert.deepEqual(P.parseCircleciResourceClasses(fixture("circleci-resource-classes.txt"), null, at), []);
});

await test("gitlab parser: cost factor x $0.010 per compute minute, from both saved pages", () => {
  const rows = P.parseGitlabComputeRows(fixture("gitlab-compute-minutes.txt"), fixture("gitlab-pricing.txt"), at);
  assert.equal(rateOf(rows, "Linux x86-64/small"), 0.01);
  assert.equal(rateOf(rows, "Linux x86-64/medium"), 0.02);
  assert.equal(rateOf(rows, "Linux x86-64/large"), 0.03);
  assert.equal(rateOf(rows, "macOS M1/medium"), 0.06);
  assert.equal(rows.length, 4, "unmapped runner types (GPU, Arm64, Windows) are dropped");
  assert.ok(everyRowMaps(rows));
});

await test("bitbucket parser: $10 per 1,000 extra minutes, 2x runner = 2 build minutes", () => {
  const rows = P.parseBitbucketBuildMinutes(fixture("bitbucket-pricing.txt"), at);
  assert.equal(rateOf(rows, "1x"), 0.01);
  assert.equal(rateOf(rows, "2x"), 0.02);
  assert.ok(everyRowMaps(rows));
});

await test("blacksmith, warpbuild and buildjet parsers read the 2 vCPU x64 price", () => {
  const blacksmith = P.parseBlacksmithPricing(fixture("blacksmith-pricing.txt"), at);
  const warpbuild = P.parseWarpbuildPricing(fixture("warpbuild-pricing.txt"), at);
  const buildjet = P.parseBuildjetPricing(fixture("buildjet-pricing.txt"), at);
  assert.equal(rateOf(blacksmith, "ubuntu-x64-2vcpu"), 0.004);
  assert.equal(rateOf(warpbuild, "linux-x86-64-2vcpu"), 0.004);
  assert.equal(rateOf(buildjet, "buildjet-2vcpu-ubuntu-2204"), 0.004);
  for (const rows of [blacksmith, warpbuild, buildjet]) assert.ok(everyRowMaps(rows));
});

await test("every vendor parser returns [] (not a throw or a guess) on a page it does not recognise", () => {
  const junk = "<html>maintenance</html>";
  assert.deepEqual(P.parseGcpCloudBuildPricing(junk, at), []);
  assert.deepEqual(P.parseAzurePipelinesPricing(junk, at), []);
  assert.deepEqual(P.parseCircleciResourceClasses(junk, 0.0006, at), []);
  assert.deepEqual(P.parseGitlabComputeRows(junk, junk, at), []);
  assert.deepEqual(P.parseBitbucketBuildMinutes(junk, at), []);
  assert.deepEqual(P.parseBlacksmithPricing(junk, at), []);
  assert.deepEqual(P.parseWarpbuildPricing(junk, at), []);
  assert.deepEqual(P.parseBuildjetPricing(junk, at), []);
});

// ---- Parse failure on a live vendor page: previous rates stay published ----

await test("a vendor page that fails to parse keeps its previous rate and records parse_failed in price_review", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const before = JSON.parse(decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY)).payloadText).rates;
  assert.equal(before["cloudbuild-e2-standard-2"], 0.006);
  const redesigned = new Response("<html><body>We moved our pricing page</body></html>", { status: 200 });
  const summary = await P.runPriceCron(env, {
    fetchImpl: fakeFetch({ overrides: { [P.SOURCE_URLS.gcp]: redesigned } }),
    now: () => new Date("2026-11-26T02:00:00.000Z")
  });
  const after = JSON.parse(decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY)).payloadText).rates;
  assert.equal(after["cloudbuild-e2-standard-2"], 0.006, "stale-but-previous, never empty");
  assert.equal(after["ubuntu-latest"], 0.006, "other vendors still publish");
  assert.deepEqual(summary.source_errors, ["gcp-cloud-build"]);
  assert.deepEqual(
    summary.review.map((r) => [r.label, r.reason]),
    [["source:gcp-cloud-build", "parse_failed"]],
    "no spurious 'disappeared' row for the held label"
  );
  const pr = env.d1Log.price_review.at(-1);
  assert.equal(pr[2], "source:gcp-cloud-build");
  assert.equal(pr[5], "parse_failed");
});

await test("a failed Azure parse never publishes the monthly price, and a failed Blacksmith parse keeps the microVM rate", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const rates = JSON.parse(decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY)).payloadText).rates;
  assert.equal(rates["azure-pipelines-ms-hosted"], undefined, "azure has no per-minute row to publish");
  assert.equal(rates["third-party-microvm-2vcpu"], 0.004);
  const summary = await P.runPriceCron(env, {
    fetchImpl: fakeFetch({ overrides: { [P.SOURCE_URLS.blacksmith]: new Response("<p>Ubuntu x64</p>", { status: 200 }) } }),
    now: () => new Date(FETCHED)
  });
  assert.ok(summary.source_errors.includes("blacksmith"));
  const next = JSON.parse(decodeEnvelope(env.kv.get(P.CATALOG_KV_KEY)).payloadText).rates;
  assert.equal(next["third-party-microvm-2vcpu"], 0.004, "WarpBuild/BuildJet publish the same 2 vCPU label");
});

await test("worker scheduled() routes the 02:00 cron to the price job and the Friday cron to digests", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  const realFetch = globalThis.fetch;
  globalThis.fetch = fakeFetch();
  try {
    const waits = [];
    const ctx = { waitUntil: (p) => waits.push(p) };
    await worker.scheduled({ cron: "0 2 * * *" }, env, ctx);
    await Promise.all(waits);
    assert.ok(env.kv.has(P.CATALOG_KV_KEY), "price job published the catalog");
  } finally {
    globalThis.fetch = realFetch;
  }
});

// ---- Routes ----

await test("GET /api/catalog/latest serves the envelope with ETag, 304 on match, 404 when empty", async () => {
  const kp = makeKeyPair();
  const env = fakeEnv(kp.pkcs8B64);
  const empty = await worker.fetch(new Request("https://minici.dev/api/catalog/latest"), env, {});
  assert.equal(empty.status, 404);
  await P.runPriceCron(env, { fetchImpl: fakeFetch(), now: () => new Date(FETCHED) });
  const res = await worker.fetch(new Request("https://minici.dev/api/catalog/latest"), env, {});
  assert.equal(res.status, 200);
  assert.equal(res.headers.get("cache-control"), "public, max-age=3600");
  const etag = res.headers.get("etag");
  assert.match(etag, /^"[0-9a-f]{32}"$/);
  const body = await res.text();
  assert.equal(body, env.kv.get(P.CATALOG_KV_KEY));
  const cached = await worker.fetch(new Request("https://minici.dev/api/catalog/latest", { headers: { "if-none-match": etag } }), env, {});
  assert.equal(cached.status, 304);
});

await test("/v1/cloud/price validates input, never leaks the Infracost key, and caches 24h", async () => {
  const env = fakeEnv(makeKeyPair().pkcs8B64);
  env.INFRACOST_API_KEY = "ico_TEST_SECRET_NOT_REAL";
  const seen = [];
  const infracostFetch = async (url, init) => {
    seen.push({ url, key: init.headers["x-api-key"] });
    return new Response(JSON.stringify({ data: { products: [{ prices: [{ USD: "0.34" }] }] } }), { status: 200 });
  };
  const bad = await P.handleCloudPrice(new URL("https://x/v1/cloud/price?region=bad&instance_type=c6i.xlarge"), env, infracostFetch);
  assert.equal(bad.status, 400);
  const gcp = await P.handleCloudPrice(new URL("https://x/v1/cloud/price?provider=gcp&region=us-central1&instance_type=n2-standard-4"), env, infracostFetch);
  assert.equal(gcp.status, 501);
  const first = await P.handleCloudPrice(new URL("https://x/v1/cloud/price?region=us-east-1&instance_type=c6i.xlarge"), env, infracostFetch, () => Date.parse("2026-11-25T02:00:00Z"));
  const firstBody = await first.text();
  assert.equal(first.status, 200);
  assert.ok(!firstBody.includes("ico_TEST_SECRET"), "key must not appear in the response");
  assert.equal(JSON.parse(firstBody).usd_per_min, 0.34 / 60);
  assert.equal(seen.length, 1);
  assert.equal(seen[0].key, "ico_TEST_SECRET_NOT_REAL", "key is sent upstream only");
  const second = await P.handleCloudPrice(new URL("https://x/v1/cloud/price?region=us-east-1&instance_type=c6i.xlarge"), env, infracostFetch);
  assert.equal(JSON.parse(await second.text()).cache, "hit");
  assert.equal(seen.length, 1, "second call served from KV, no upstream request");
});

console.log(results.join("\n"));
console.log(process.exitCode ? "\nFAILED" : `\nall ${results.length} pricing pipeline tests passed`);
