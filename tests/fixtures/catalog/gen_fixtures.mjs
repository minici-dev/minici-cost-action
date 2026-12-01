// Regenerates the signed-envelope fixtures used by crates/minici/src/catalog_remote.rs tests.
// Uses a FIXED TEST-ONLY seed. Never reuse this key for production catalogs.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const dir = path.dirname(new URL(import.meta.url).pathname);
const seed = Buffer.alloc(32, 0x42); // test-only
const priv = crypto.createPrivateKey({
  key: Buffer.concat([Buffer.from("302e020100300506032b657004220420", "hex"), seed]),
  format: "der",
  type: "pkcs8"
});
const pubHex = crypto.createPublicKey(priv).export({ format: "der", type: "spki" }).subarray(-32).toString("hex");

const payload = JSON.stringify({
  catalog_version: "2026.11.25-fixture1",
  generated_at: "2026-11-25T02:00:00Z",
  rates: { "ubuntu-latest": 0.008, "saas-linux-small-amd64": 0.006 },
  rows: []
});
const payloadHex = Buffer.from(payload).toString("hex");
const sig = crypto.sign(null, Buffer.from(payload), priv).toString("hex");
const envelope = (ph, sg) =>
  JSON.stringify({
    alg: "Ed25519",
    key_id: "fixture-2026-11",
    catalog_version: "2026.11.25-fixture1",
    fetched_at: "2026-11-25T02:00:00Z",
    payload_hex: ph,
    signature_hex: sg
  }) + "\n";

const tamperedPayloadHex = Buffer.from(payload.replace('"ubuntu-latest":0.008', '"ubuntu-latest":0.001')).toString("hex");
const flipped = (sg) => (sg[0] === "0" ? "1" : "0") + sg.slice(1);

fs.writeFileSync(path.join(dir, "public_key.hex"), pubHex + "\n");
fs.writeFileSync(path.join(dir, "envelope_good.json"), envelope(payloadHex, sig));
fs.writeFileSync(path.join(dir, "envelope_tampered_payload.json"), envelope(tamperedPayloadHex, sig));
fs.writeFileSync(path.join(dir, "envelope_bad_signature.json"), envelope(payloadHex, flipped(sig)));
console.log("fixtures written; public key", pubHex);
