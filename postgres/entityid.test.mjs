import { after, before, describe, test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { PGlite } from "@electric-sql/pglite";

const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const VECTORS = JSON.parse(read("../spec/vectors.json"));
const normal = VECTORS.valid.filter((v) => !v.secret);

const db = new PGlite();
before(() => db.exec(read("entityid.sql")));
after(() => db.close());

// Numbers are compared as text, because a JavaScript number can't hold them.
const encode = async (prefix, value) =>
  (await db.query("SELECT entity_encode($1, $2::bigint) AS id", [prefix, value])).rows[0].id;
const decode = async (id) => (await db.query("SELECT entity_decode($1)::text AS value", [id])).rows[0].value;

/** Checks that a call fails with this SQLSTATE and an error that doesn't show the ID. */
const fails = (call, code) =>
  assert.rejects(call, (error) => {
    assert.equal(error.code, code);
    assert.doesNotMatch(error.message, /0123456789ABCDEFGHIJ|0JEZkG9znA/);
    return true;
  });

describe("shared vectors", () => {
  test("encode and decode", async () => {
    for (const v of normal) {
      assert.equal(await encode(v.prefix, v.value), v.id);
      assert.equal(await decode(v.id), v.value);
    }
    for (const v of VECTORS.base62) {
      assert.equal(await encode("x", v.value), `x_${v.encoded}`);
      assert.equal(await decode(`x_${v.encoded}`), v.value);
    }
  });

  test("invalid IDs are errors", async () => {
    for (const id of VECTORS.invalid) await fails(decode(id), "22P02");
  });

  test("secret IDs are errors", async () => {
    for (const v of VECTORS.valid.filter((v) => v.secret)) await fails(decode(v.id), "22P02");
  });

  test("invalid prefixes are errors", async () => {
    for (const prefix of VECTORS.invalid_prefixes) await fails(encode(prefix, "1"), "22023");
  });
});

test("a negative number is an error", () => fails(encode("user", "-1"), "22003"));

test("NULL stays NULL", async () => {
  assert.equal(await encode("user", null), null);
  assert.equal(await decode(null), null);
});

test("the functions work in an index and are safe to run in parallel", async () => {
  const { rows } = await db.query(
    "SELECT provolatile, proparallel FROM pg_proc WHERE proname IN ('entity_encode', 'entity_decode')",
  );
  assert.deepEqual(rows, Array(2).fill({ provolatile: "i", proparallel: "s" }));
});
