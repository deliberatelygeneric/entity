// Tiny micro-benchmark: `npm run bench`.
import { Entity, generate, parse, secret, nextId, encode } from "../dist/esm/index.js";

function bench(name, fn, ms = 1000) {
  for (let i = 0; i < 50_000; i++) fn(i); // warm up
  let ops = 0;
  const start = performance.now();
  let elapsed = 0;
  while (elapsed < ms) {
    for (let i = 0; i < 10_000; i++) fn(i);
    ops += 10_000;
    elapsed = performance.now() - start;
  }
  const rate = (ops / elapsed) * 1000;
  console.log(`${name.padEnd(22)} ${Math.round(rate).toLocaleString("en-US").padStart(14)} ops/sec`);
}

const sample = new Entity({ node: 1 });
const ids = Array.from({ length: 1024 }, () => sample.generate("user"));
const secrets = Array.from({ length: 1024 }, () => sample.secret("sk_live"));
const value = sample.nextId();

console.log(`node ${process.version}`);
bench("generate()", () => generate("user"));
bench("secret()", () => secret("sk_live"));
bench("nextId()", () => nextId());
bench("encode(bigint)", () => encode("user", value));
bench("parse()", (i) => parse(ids[i & 1023]));
bench("parse(secret)", (i) => parse(secrets[i & 1023]));
