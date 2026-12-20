import { test } from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const NAMES = ["ALPHABET", "DEFAULT_EPOCH", "MAX_VALUE", "VERSION", "Entity", "EntityError", "encode", "generate", "isValid", "nextId", "parse", "secret"];

function check(mod) {
  for (const name of NAMES) assert.ok(name in mod, `missing export ${name}`);
  const id = mod.generate("user");
  assert.ok(mod.isValid(id, "user"));
  assert.equal(mod.parse("user_00000000001").value, 1n);
  assert.throws(() => mod.parse("bad"), mod.EntityError);
}

test("ESM entry point loads via the exports map", async () => {
  check(await import("entityid"));
});

test("CJS entry point loads via the exports map", () => {
  const cjs = require("entityid");
  check(cjs);
  assert.ok(require.resolve("entityid").endsWith("dist/cjs/index.js".replaceAll("/", require("node:path").sep)));
});

test("ESM and CJS builds agree", async () => {
  const esm = await import("entityid");
  const cjs = require("entityid");
  assert.notEqual(esm.Entity, cjs.Entity); // genuinely separate builds
  const g1 = new esm.Entity({ node: 9, clock: () => esm.DEFAULT_EPOCH + 123, sequenceStart: () => 0 });
  const g2 = new cjs.Entity({ node: 9, clock: () => cjs.DEFAULT_EPOCH + 123, sequenceStart: () => 0 });
  for (let i = 0; i < 100; i++) assert.equal(g1.generate("x"), g2.generate("x"));
});

test("package version matches VERSION", () => {
  assert.equal(require("entityid/package.json").version, require("entityid").VERSION);
});
