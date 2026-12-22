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
  check(await import("@deliberatelygeneric/entityid"));
});

test("CJS entry point loads via the exports map", () => {
  const cjs = require("@deliberatelygeneric/entityid");
  check(cjs);
  assert.ok(require.resolve("@deliberatelygeneric/entityid").endsWith("dist/cjs/index.js".replaceAll("/", require("node:path").sep)));
});

test("ESM and CJS builds agree", async () => {
  const esm = await import("@deliberatelygeneric/entityid");
  const cjs = require("@deliberatelygeneric/entityid");
  assert.notEqual(esm.Entity, cjs.Entity); // genuinely separate builds
  const g1 = new esm.Entity({ node: 9, clock: () => esm.DEFAULT_EPOCH + 123, sequenceStart: () => 0 });
  const g2 = new cjs.Entity({ node: 9, clock: () => cjs.DEFAULT_EPOCH + 123, sequenceStart: () => 0 });
  for (let i = 0; i < 100; i++) assert.equal(g1.generate("x"), g2.generate("x"));
});

test("package version matches VERSION", () => {
  assert.equal(require("@deliberatelygeneric/entityid/package.json").version, require("@deliberatelygeneric/entityid").VERSION);
});

test("ESM and CJS copies share the default generator", async () => {
  // Two default generators in one process would both use ENTITY_NODE_ID and repeat IDs.
  const { execFileSync } = await import("node:child_process");
  const code = `
    const esm = await import("@deliberatelygeneric/entityid");
    const cjs = createRequire(import.meta.url)("@deliberatelygeneric/entityid");
    const ids = [];
    for (let i = 0; i < 100000; i++) ids.push(esm.nextId(), cjs.nextId());
    console.log(ids.length - new Set(ids).size, ids.every((id, i) => i === 0 || id > ids[i - 1]));
  `;
  const out = execFileSync(
    process.execPath,
    ["--input-type=module", "-e", `import { createRequire } from "node:module";${code}`],
    { cwd: new URL("..", import.meta.url), env: { ...process.env, ENTITY_NODE_ID: "7" }, encoding: "utf8" },
  );
  assert.equal(out.trim(), "0 true");
});
