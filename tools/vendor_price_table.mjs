// Prints embedded vs parsed vs delta for every CI vendor, from the saved pages in docs/pricing-sources.
// Run: node tools/vendor_price_table.mjs
// Embedded rates are read from crates/minici/src/catalog.rs (rate_per_min_usd per sku_label).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import * as P from "../pricing-pipeline.js";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const fixture = (rel) => fs.readFileSync(path.join(root, "docs/pricing-sources", rel), "utf8");
const at = "2026-11-25T02:00:00.000Z";

const embedded = {};
const catalogRs = fs.readFileSync(path.join(root, "crates/minici/src/catalog.rs"), "utf8");
for (const block of catalogRs.split("RunnerSkuSpec {").slice(1)) {
  const label = /sku_label: "([^"]+)"/.exec(block)?.[1];
  const rate = /rate_per_min_usd: ([\d.]+)/.exec(block)?.[1];
  if (label && rate) embedded[label] = Number(rate);
}

// Saved pages per vendor, in the order the vendor's parser expects them.
const pages = {
  "github-actions": [fixture("github-actions-runner-pricing.txt")],
  "gcp-cloud-build": [fixture("gcp-cloud-build-pricing.txt")],
  "azure-pipelines": [fixture("azure-pipelines-pricing.txt")],
  circleci: [fixture("circleci-resource-classes.txt"), fixture("circleci-pricing.txt")],
  "gitlab-ci": [fixture("gitlab-compute-minutes.txt"), fixture("gitlab-pricing.txt")],
  bitbucket: [fixture("bitbucket-pricing.txt")],
  blacksmith: [fixture("blacksmith-pricing.txt")],
  warpbuild: [fixture("warpbuild-pricing.txt")],
  buildjet: [fixture("buildjet-pricing.txt")]
};

const lines = ["| vendor | embedded label | embedded $/min | parsed | delta |", "|---|---|---|---|---|"];
// AWS is read from its saved table page (the live JSON path is covered by the cron tests).
const awsRows = P.parseAwsCodeBuildTable(fixture("aws-codebuild-price-list-us-east-1.txt"), at).filter(
  (r) => P.SKU_LABEL_MAP[r.provider]?.[r.sku]
);
const vendorRows = [["aws-codebuild", awsRows]];
for (const v of P.VENDOR_SOURCES) {
  if (pages[v.id]) vendorRows.push([v.id, v.parse(pages[v.id], at)]);
}

for (const [vendor, rows] of vendorRows) {
  if (rows.length === 0) {
    lines.push(`| ${vendor} | - | - | PARSE_FAILED | held at previous |`);
    continue;
  }
  for (const r of rows) {
    const label = P.SKU_LABEL_MAP[r.provider]?.[r.sku];
    if (r.unit !== "minute") {
      lines.push(`| ${vendor} | ${label} | ${embedded[label] ?? "-"} | ${r.usd} per ${r.unit} | n/a (not per-minute) |`);
      continue;
    }
    const emb = embedded[label];
    const delta = emb === undefined ? "n/a" : `${(((r.usd - emb) / emb) * 100).toFixed(1)}%`;
    lines.push(`| ${vendor} | ${label} | ${emb ?? "-"} | ${r.usd} (${r.sku}) | ${delta} |`);
  }
}
console.log(lines.join("\n"));
