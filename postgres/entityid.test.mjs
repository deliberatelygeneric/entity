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

describe("entity_next_id", () => {
  test("gives each row a new ID in creation order", async () => {
    await db.exec("CREATE TABLE users (id bigint PRIMARY KEY DEFAULT entity_next_id(), n int)");
    const from = Date.now();
    for (let i = 0; i < 5; i++) await db.exec("INSERT INTO users (n) SELECT generate_series(1, 2000)");
    const { rows } = await db.query(`
      SELECT count(DISTINCT id)::int AS ids, count(DISTINCT id >> 22)::int > 5 AS time_moves,
             min((id >> 22) + 1735689600000)::float8 AS first, max((id >> 22) + 1735689600000)::float8 AS last
      FROM users`);
    assert.equal(rows[0].ids, 10000);
    assert.ok(rows[0].time_moves);
    assert.ok(rows[0].first >= from - 1 && rows[0].last <= Date.now() + 1, JSON.stringify(rows[0]));
  });

  test("carries on after the file is run again", async () => {
    const next = async () => Number((await db.query("SELECT entity_next_id() & 4194303 AS n")).rows[0].n);
    const before = await next();
    await db.exec(read("entityid.sql"));
    assert.equal(await next(), before + 1);
  });

  test("works from any schema", async () => {
    await db.exec("CREATE SCHEMA other; SET search_path = other");
    try {
      assert.ok((await db.query("SELECT public.entity_next_id() AS id")).rows[0].id > 0);
    } finally {
      await db.exec("RESET search_path");
    }
  });
});

test("the functions work in an index and are safe to run in parallel", async () => {
  const { rows } = await db.query(
    "SELECT provolatile, proparallel FROM pg_proc WHERE proname IN ('entity_encode', 'entity_decode')",
  );
  assert.deepEqual(rows, Array(2).fill({ provolatile: "i", proparallel: "s" }));
});
