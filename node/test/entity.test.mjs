import { test, describe, afterEach } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

import * as entityid from "../dist/esm/index.js";

const { ALPHABET, DEFAULT_EPOCH, MAX_VALUE, Entity, EntityError } = entityid;

const VECTORS = JSON.parse(readFileSync(new URL("../../spec/vectors.json", import.meta.url), "utf8"));

const ENTRY = new URL("../dist/esm/index.js", import.meta.url).href;

const fixed = (ms) => () => ms;
const zero = () => 0;
const isEntityError = (err) => err instanceof EntityError;

// --------------------------------------------------------------------------- //
// Shared cross-language vectors
// --------------------------------------------------------------------------- //

describe("vectors: valid", () => {
  for (const v of VECTORS.valid) {
    test(`parse ${v.id}`, () => {
      const p = entityid.parse(v.id);
      assert.equal(p.prefix, v.prefix);
      assert.equal(p.value, BigInt(v.value));
      assert.equal(p.timestamp, v.timestamp);
      assert.equal(p.node, v.node);
      assert.equal(p.sequence, v.sequence);
      assert.equal(p.secret, v.secret);
      assert.equal(p.date.getTime(), v.timestamp);
      assert.ok(entityid.isValid(v.id));
      assert.ok(entityid.isValid(v.id, v.prefix));
      assert.ok(!entityid.isValid(v.id, "other"));
    });
    if (!v.secret) {
      test(`encode ${v.id}`, () => {
        assert.equal(entityid.encode(v.prefix, BigInt(v.value)), v.id);
        const n = Number(v.value);
        if (Number.isSafeInteger(n)) assert.equal(entityid.encode(v.prefix, n), v.id);
      });
    }
  }
});

describe("vectors: decode", () => {
  for (const v of VECTORS.valid.filter((v) => !v.secret)) {
    test(`decode ${v.id}`, () => assert.equal(entityid.decode(v.prefix, v.id), BigInt(v.value)));
  }
  for (const v of VECTORS.decode_errors) {
    test(`reject ${v.reason}`, () => {
      assert.throws(
        () => entityid.decode(v.prefix, v.id),
        (err) => isEntityError(err) && err.code === v.error && !err.message.includes("0JEZkG9znA"),
      );
    });
  }
  test("reject values that aren't strings", () => {
    assert.throws(() => entityid.decode(undefined, "user_0JEZkG9znAe"), { code: "invalid_prefix" });
    for (const id of [undefined, null, 5, ["user_0JEZkG9znAe"]]) {
      assert.throws(() => entityid.decode("user", id), { code: "invalid_id" });
    }
  });
});

describe("vectors: invalid", () => {
  for (const s of VECTORS.invalid) {
    test(`reject ${JSON.stringify(s)}`, () => {
      assert.throws(
        () => entityid.parse(s),
        (err) => isEntityError(err) && !err.message.includes("0123456789ABCDEFGHIJ"),
      );
      assert.ok(!entityid.isValid(s));
    });
  }
});

describe("vectors: invalid prefixes", () => {
  for (const prefix of VECTORS.invalid_prefixes) {
    test(`reject prefix ${JSON.stringify(prefix)}`, () => {
      const g = new Entity({ node: 0 });
      assert.throws(() => g.generate(prefix), isEntityError);
      assert.throws(() => g.secret(prefix), isEntityError);
      assert.throws(() => entityid.encode(prefix, 1), isEntityError);
      assert.throws(() => entityid.encode(prefix, 1n), isEntityError);
    });
  }
});

describe("vectors: first IDs", () => {
  for (const v of VECTORS.first_ids) {
    test(`first ID at ${v.timestamp}`, () => {
      const value = entityid.firstIdAt(v.timestamp);
      assert.equal(value, BigInt(v.value));
      assert.equal(entityid.firstIdAt(new Date(v.timestamp)), value);
      const p = entityid.parse(entityid.encode("x", value));
      assert.deepEqual([p.timestamp, p.node, p.sequence], [v.timestamp, 0, 0]);
    });
  }
  for (const ms of [...VECTORS.invalid_timestamps, NaN, Infinity, new Date(NaN), "1767225600000", null, undefined]) {
    test(`no first ID at ${String(ms)}`, () => {
      assert.throws(() => entityid.firstIdAt(ms), isEntityError);
    });
  }
  test("fractions of a millisecond are floored", () => {
    assert.equal(entityid.firstIdAt(DEFAULT_EPOCH + 1.9), entityid.firstIdAt(DEFAULT_EPOCH + 1));
  });
  test("a generator uses its own epoch", () => {
    const g = new Entity({ node: 1, epoch: 1000, clock: fixed(1005), sequenceStart: zero });
    assert.equal(g.firstIdAt(1005), 5n << 22n);
    const id = g.nextId();
    assert.ok(g.firstIdAt(1005) <= id && id < g.firstIdAt(1006));
    assert.throws(() => g.firstIdAt(999), isEntityError);
  });
});

describe("vectors: base62", () => {
  for (const v of VECTORS.base62) {
    test(`base62 ${v.value}`, () => {
      assert.equal(entityid.encode("x", BigInt(v.value)), "x_" + v.encoded);
      assert.equal(entityid.parse("x_" + v.encoded).value, BigInt(v.value));
      const n = Number(v.value);
      if (Number.isSafeInteger(n)) assert.equal(entityid.encode("x", n), "x_" + v.encoded);
    });
  }
});

test("vectors: generation", () => {
  const gen = VECTORS.generation;
  const run = (make) => {
    let i = 0;
    let j = 0;
    const g = new Entity({
      node: gen.node,
      clock: () => gen.clock[i++],
      sequenceStart: () => {
        assert.ok(j < gen.sequence_starts.length, "too many sequence starts drawn");
        return gen.sequence_starts[j++];
      },
    });
    const out = gen.clock.map(() => make(g));
    assert.equal(i, gen.clock.length);
    assert.equal(j, gen.sequence_starts.length, "every sequence start is consumed");
    return out;
  };
  assert.deepEqual(run((g) => String(g.nextId())), gen.values);
  // generate() follows the same sequence.
  assert.deepEqual(
    run((g) => g.generate("t")),
    gen.values.map((v) => entityid.encode("t", BigInt(v))),
  );
});

test("vectors: max_value", () => {
  assert.equal(MAX_VALUE, BigInt(VECTORS.max_value));
  assert.equal(DEFAULT_EPOCH, VECTORS.epoch);
});

// --------------------------------------------------------------------------- //
// Encoding: exhaustive-ish round trips against a BigInt reference
// --------------------------------------------------------------------------- //

function referenceEncode(value) {
  let out = "";
  for (let i = 0; i < 11; i++) {
    out = ALPHABET[Number(value % 62n)] + out;
    value /= 62n;
  }
  return out;
}

test("encode/parse round-trip matches a BigInt reference", () => {
  const values = [0n, 1n, MAX_VALUE, MAX_VALUE - 1n, 1n << 62n, (1n << 22n) - 1n, 1n << 22n];
  for (let k = 0; k < 63; k++) values.push(1n << BigInt(k), (1n << BigInt(k)) - 1n);
  for (let k = 1; k <= 10; k++) values.push(62n ** BigInt(k), 62n ** BigInt(k) - 1n);
  const buf = new BigUint64Array(5000);
  crypto.getRandomValues(buf);
  for (const r of buf) values.push(r & MAX_VALUE);
  for (const v of values) {
    const id = entityid.encode("x", v);
    assert.equal(id, "x_" + referenceEncode(v), `value ${v}`);
    const p = entityid.parse(id);
    assert.equal(p.value, v);
    assert.equal(BigInt(p.timestamp - DEFAULT_EPOCH), v >> 22n);
    assert.equal(BigInt(p.node), (v >> 12n) & 1023n);
    assert.equal(BigInt(p.sequence), v & 4095n);
  }
});

test("parse rejects every value just above 2^63 - 1", () => {
  assert.throws(() => entityid.parse("x_AzL8n0Y58m8"), isEntityError);
  assert.throws(() => entityid.parse("x_AzL8n0Y58n0"), isEntityError);
  assert.throws(() => entityid.parse("x_B0000000000"), isEntityError);
  assert.ok(entityid.isValid("x_AzL8n0Y58m7"));
});

// --------------------------------------------------------------------------- //
// Generator behaviour
// --------------------------------------------------------------------------- //

test("generate shape", () => {
  const id = entityid.generate("user");
  const i = id.lastIndexOf("_");
  assert.equal(id.slice(0, i), "user");
  const body = id.slice(i + 1);
  assert.equal(body.length, 11);
  for (const c of body) assert.ok(ALPHABET.includes(c));
});

test("secret shape and randomness", () => {
  const a = entityid.secret("api_key");
  const b = entityid.secret("api_key");
  assert.notEqual(a, b);
  assert.equal(a.length, "api_key_".length + 33);
  const p = entityid.parse(a);
  assert.equal(p.prefix, "api_key");
  assert.ok(p.secret);
  assert.notEqual(a.slice(-22), b.slice(-22));
});

test("secret alphabet is uniform-ish", () => {
  const counts = new Map([...ALPHABET].map((c) => [c, 0]));
  for (let i = 0; i < 3000; i++) {
    for (const c of entityid.secret("k").slice(-22)) counts.set(c, counts.get(c) + 1);
  }
  assert.equal(counts.size, 62);
  const expected = (3000 * 22) / 62;
  for (const [c, n] of counts) assert.ok(0.8 * expected < n && n < 1.2 * expected, `${c}: ${n}`);
});

test("parse fields round-trip", () => {
  const now = DEFAULT_EPOCH + 1234567;
  const g = new Entity({ node: 77, clock: fixed(now), sequenceStart: zero });
  const p = g.parse(g.generate("order"));
  assert.deepEqual(
    [p.prefix, p.timestamp, p.node, p.sequence, p.secret],
    ["order", now, 77, 0, false],
  );
  assert.equal(p.date.getTime(), now);
  assert.ok(p.date instanceof Date);
  const s = g.parse(g.secret("order"));
  assert.deepEqual([s.timestamp, s.node, s.sequence, s.secret], [now, 77, 1, true]);
});

test("sequence increments within a millisecond", () => {
  const g = new Entity({ node: 1, clock: fixed(DEFAULT_EPOCH + 5), sequenceStart: zero });
  const seqs = Array.from({ length: 10 }, () => Number(g.nextId() & 4095n));
  assert.deepEqual(seqs, [...Array(10).keys()]);
});

test("sequence overflow borrows the next millisecond without blocking", () => {
  const g = new Entity({ node: 1, clock: fixed(DEFAULT_EPOCH + 5), sequenceStart: zero });
  const ids = Array.from({ length: 4096 * 3 + 1 }, () => g.nextId());
  for (let i = 1; i < ids.length; i++) assert.ok(ids[i] > ids[i - 1]);
  const last = g.parse(entityid.encode("x", ids.at(-1)));
  assert.equal(last.timestamp, DEFAULT_EPOCH + 8);
  assert.equal(last.sequence, 0);
  assert.equal(last.node, 1);
});

function steppingClock(start = DEFAULT_EPOCH) {
  let t = start;
  return () => ++t;
}

const seq = (g) => Number(g.nextId() & 4095n);

test("sequence starts randomly in each new millisecond", () => {
  const g = new Entity({ node: 1, clock: steppingClock() });
  const starts = Array.from({ length: 4000 }, () => seq(g));
  assert.ok(new Set(starts).size > 2000); // ~2,500 distinct values expected out of 4,096
  assert.ok(Math.min(...starts) < 200 && Math.max(...starts) > 3900);
});

test("sequence start is drawn only when the clock moves on", () => {
  let calls = 0;
  let ms = DEFAULT_EPOCH + 1;
  const g = new Entity({ node: 1, clock: () => ms, sequenceStart: () => (calls++, 100) });
  assert.deepEqual([seq(g), seq(g), seq(g)], [100, 101, 102]);
  ms -= 1; // clock goes backwards: no new draw
  g.nextId();
  ms += 2; // new millisecond: one new draw
  g.nextId();
  assert.equal(calls, 2);
});

test("borrowed millisecond starts at zero", () => {
  const g = new Entity({ node: 1, clock: fixed(DEFAULT_EPOCH + 5), sequenceStart: () => 4095 });
  const first = g.nextId();
  const borrowed = g.nextId();
  assert.equal(first & 4095n, 4095n);
  assert.equal(borrowed >> 22n, 6n);
  assert.equal(borrowed & 4095n, 0n);
});

test("sequence start uses only the low 12 bits", () => {
  const g = new Entity({ node: 1, clock: fixed(DEFAULT_EPOCH + 5), sequenceStart: () => 4096 * 3 + 42 });
  assert.equal(seq(g), 42);
});

test("generators sharing a node rarely collide", () => {
  const a = new Entity({ node: 5, clock: steppingClock() });
  const b = new Entity({ node: 5, clock: steppingClock() });
  let same = 0;
  for (let i = 0; i < 4096 * 5; i++) if (a.nextId() === b.nextId()) same++;
  assert.ok(same < 30, `${same} collisions`); // ~5 expected; without random starts all 20,480 would collide
});

test("each generator has its own random stream", () => {
  const a = new Entity({ node: 1, clock: steppingClock() });
  const b = new Entity({ node: 1, clock: steppingClock() });
  const take = (g) => Array.from({ length: 50 }, () => g.nextId());
  assert.notDeepEqual(take(a), take(b));
});

test("clock moving backwards keeps IDs monotonic", () => {
  const ticks = [100, 100, 50, 40, 101, 101];
  let i = 0;
  const g = new Entity({ node: 2, clock: () => DEFAULT_EPOCH + ticks[i++] });
  const ids = ticks.map(() => g.generate("x"));
  assert.deepEqual([...ids].sort(), ids);
  assert.equal(new Set(ids).size, ids.length);
});

test("strictly monotonic and sortable strings", () => {
  const g = new Entity({ node: 3 });
  const ids = Array.from({ length: 20000 }, () => g.generate("evt"));
  assert.equal(new Set(ids).size, ids.length);
  assert.deepEqual([...ids].sort(), ids);
});

test("generate, secret and nextId share one sequence", () => {
  const g = new Entity({ node: 4, clock: fixed(DEFAULT_EPOCH + 9), sequenceStart: zero });
  const a = g.parse(g.generate("a"));
  const b = g.parse(g.secret("b"));
  const c = g.nextId();
  assert.deepEqual([a.sequence, b.sequence, Number(c & 4095n)], [0, 1, 2]);
});

test("separate generators with distinct nodes never collide", () => {
  const clock = fixed(DEFAULT_EPOCH + 1);
  const gens = Array.from({ length: 8 }, (_, node) => new Entity({ node, clock }));
  const out = new Set();
  for (let i = 0; i < 5000; i++) for (const g of gens) out.add(g.nextId());
  assert.equal(out.size, 40000);
});

test("custom epoch", () => {
  const epoch = 1_600_000_000_000;
  const g = new Entity({ node: 0, epoch, clock: fixed(epoch + 42) });
  const id = g.generate("u");
  assert.equal(g.epoch, epoch);
  assert.equal(g.parse(id).timestamp, epoch + 42);
  assert.equal(entityid.parse(id).timestamp, DEFAULT_EPOCH + 42); // default epoch differs
  assert.ok(g.isValid(id, "u"));
  assert.ok(!g.isValid(id, "v"));
});

test("clock before epoch", () => {
  const g = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH - 1) });
  assert.throws(() => g.nextId(), isEntityError);
  assert.throws(() => g.generate("x"), isEntityError);
});

test("clock returning garbage is an error", () => {
  for (const bad of [NaN, undefined, "soon"]) {
    const g = new Entity({ node: 0, clock: () => bad });
    assert.throws(() => g.nextId(), isEntityError);
  }
});

test("fractional clock values are floored", () => {
  const g = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 7.9) });
  assert.equal(g.parse(g.generate("x")).timestamp, DEFAULT_EPOCH + 7);
});

test("timestamp exhaustion", () => {
  const g = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 2 ** 41) });
  assert.throws(() => g.nextId(), isEntityError);
  assert.throws(() => g.generate("x"), isEntityError);
  const ok = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 2 ** 41 - 1) });
  assert.equal(ok.nextId() >> 22n, (1n << 41n) - 1n);
  // Borrowing past the last millisecond is also exhaustion, never a wrap.
  const edge = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 2 ** 41 - 1), sequenceStart: zero });
  for (let i = 0; i < 4096; i++) edge.nextId();
  assert.throws(() => edge.nextId(), isEntityError);
});

describe("bad node", () => {
  for (const node of [-1, 1024, 1.5, "1", true, null, NaN, Infinity]) {
    test(`node ${String(node)}`, () => {
      assert.throws(() => new Entity({ node }), isEntityError);
    });
  }
  test("node bounds are inclusive", () => {
    assert.equal(new Entity({ node: 0 }).node, 0);
    assert.equal(new Entity({ node: 1023 }).node, 1023);
  });
});

describe("bad epoch", () => {
  const max = Number.MAX_SAFE_INTEGER - (2 ** 41 - 1); // epoch + timestamp must stay exact
  test("largest epoch is accepted", () => {
    const p = new Entity({ node: 0, epoch: max }).parse("a_AzL8n0Y58m7");
    assert.equal(p.timestamp, Number.MAX_SAFE_INTEGER);
  });
  for (const epoch of [-1, 1.5, "0", null, NaN, Infinity, 2 ** 53, max + 1]) {
    test(`epoch ${String(epoch)}`, () => {
      assert.throws(() => new Entity({ node: 0, epoch }), isEntityError);
    });
  }
});

test("bad clock", () => {
  assert.throws(() => new Entity({ node: 0, clock: 5 }), isEntityError);
});

test("bad sequenceStart", () => {
  for (const bad of [5, "0", null, {}]) {
    assert.throws(() => new Entity({ node: 0, sequenceStart: bad }), isEntityError);
  }
  for (const bad of [NaN, 1.5, undefined, "7", Infinity]) {
    const g = new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 1), sequenceStart: () => bad });
    assert.throws(() => g.nextId(), isEntityError);
  }
});

describe("ENTITY_NODE_ID", () => {
  const saved = process.env.ENTITY_NODE_ID;
  afterEach(() => {
    if (saved === undefined) delete process.env.ENTITY_NODE_ID;
    else process.env.ENTITY_NODE_ID = saved;
  });

  test("is used when no node is given", () => {
    process.env.ENTITY_NODE_ID = "321";
    assert.equal(new Entity().node, 321);
    assert.equal(new Entity({ node: 4 }).node, 4); // explicit wins
  });

  test("accepts the bounds", () => {
    process.env.ENTITY_NODE_ID = "0";
    assert.equal(new Entity().node, 0);
    process.env.ENTITY_NODE_ID = "1023";
    assert.equal(new Entity().node, 1023);
  });

  for (const raw of ["1024", "-1", "abc", "1.5", "\u00b2", " 1", "1e2", "0x1", "00001"]) {
    test(`invalid value ${JSON.stringify(raw)} is an error`, () => {
      process.env.ENTITY_NODE_ID = raw;
      assert.throws(() => new Entity(), isEntityError);
      // An explicit node still works.
      assert.equal(new Entity({ node: 1 }).node, 1);
    });
  }

  test("empty or unset means random", () => {
    process.env.ENTITY_NODE_ID = "";
    const n = new Entity().node;
    assert.ok(n >= 0 && n <= 1023);
    delete process.env.ENTITY_NODE_ID;
    for (let i = 0; i < 100; i++) {
      const node = new Entity().node;
      assert.ok(Number.isInteger(node) && node >= 0 && node <= 1023);
    }
  });
});

describe("encode rejects bad values", () => {
  for (const value of [-1, -1n, MAX_VALUE + 1n, 1.5, 2 ** 53, NaN, Infinity, "1", true, null, undefined]) {
    test(`value ${typeof value === "string" ? JSON.stringify(value) : String(value)}`, () => {
      assert.throws(() => entityid.encode("x", value), isEntityError);
    });
  }
  test("largest safe integer is accepted", () => {
    assert.equal(entityid.encode("x", Number.MAX_SAFE_INTEGER), entityid.encode("x", 2n ** 53n - 1n));
  });
});

test("parse rejects non-strings", () => {
  for (const bad of [123, null, undefined, {}, 1n]) {
    assert.throws(() => entityid.parse(bad), isEntityError);
    assert.ok(!entityid.isValid(bad));
  }
});

test("nextId fits a signed BIGINT", () => {
  const v = entityid.nextId();
  assert.equal(typeof v, "bigint");
  assert.ok(v > 0n && v <= MAX_VALUE);
  assert.equal(BigInt.asIntN(64, v), v);
});

test("module helpers share the default generator", () => {
  const a = entityid.parse(entityid.generate("a"));
  const b = entityid.parse(entityid.secret("b"));
  assert.equal(a.node, b.node);
  assert.ok(entityid.parse(entityid.encode("c", entityid.nextId())).node === a.node);
});

test("generators with one node never repeat each other", () => {
  const pair = [new Entity({ node: 7 }), new Entity({ node: 7 })];
  let last = -1n;
  for (let i = 0; i < 40000; i++) {
    const id = pair[i % 2].nextId();
    assert.ok(id > last, `ID ${i}`);
    last = id;
  }
  // A generator with its own clock or start keeps to itself, so tests stay predictable.
  const own = () => new Entity({ node: 7, clock: fixed(DEFAULT_EPOCH), sequenceStart: zero }).nextId();
  assert.deepEqual([own(), own()], [7n << 12n, 7n << 12n]);
});

test("every millisecond reads fresh random bytes", () => {
  // State kept in memory would be repeated by every process restored from one snapshot.
  const g = new Entity({ node: 1, clock: steppingClock() });
  const real = crypto.getRandomValues;
  let reads = 0;
  crypto.getRandomValues = function (array) {
    reads++;
    return real.call(crypto, array);
  };
  try {
    for (let i = 0; i < 3; i++) g.nextId();
    assert.equal(reads, 3);
  } finally {
    crypto.getRandomValues = real;
  }
});

test("processes restored from one snapshot make different IDs", { skip: process.platform !== "linux" }, () => {
  // Node keeps its random state in memory, so every copy gets the same values from it.
  const real = crypto.getRandomValues;
  crypto.getRandomValues = (array) => array.fill(0xabc);
  try {
    const secrets = Array.from({ length: 3 }, () => entityid.secret("k").slice(-22));
    assert.equal(new Set(secrets).size, 3);
    const g = new Entity({ node: 1, clock: steppingClock() });
    const starts = Array.from({ length: 8 }, () => seq(g));
    assert.ok(new Set(starts).size > 1, `${starts}`);
  } finally {
    crypto.getRandomValues = real;
  }
});

test("works where the operating system's random source can't be read", () => {
  // Node before 20.16 has no process.getBuiltinModule. Deno would ask for permission, so it isn't tried there.
  for (const setup of ["delete process.getBuiltinModule", "globalThis.Deno = {}; process.getBuiltinModule = () => { throw 1 }"]) {
    const code = `${setup}; const { secret, parse } = await import(${JSON.stringify(ENTRY)}); console.log(parse(secret("k")).secret)`;
    assert.equal(execFileSync(process.execPath, ["--input-type=module", "-e", code], { encoding: "utf8" }), "true\n");
  }
});

test("secrets never use random bytes fetched earlier", () => {
  // Bytes held in memory would be repeated by every process restored from one snapshot.
  const real = crypto.getRandomValues;
  let bytes = 0;
  crypto.getRandomValues = function (array) {
    bytes += array.byteLength;
    return real.call(crypto, array);
  };
  try {
    for (let i = 0; i < 3; i++) {
      bytes = 0;
      entityid.secret("k");
      assert.ok(bytes >= 22 && bytes <= 128, `${bytes} bytes`);
    }
  } finally {
    crypto.getRandomValues = real;
  }
});

test("messages have no raw control characters", () => {
  for (const c of ["\n", "\u007f", "\u0085", "\u009b", "\u2028"]) {
    assert.throws(() => entityid.generate(`a${c}b`), (err) => isEntityError(err) && !err.message.includes(c));
  }
});

test("errors carry a code", () => {
  const code = (fn) => {
    try {
      fn();
    } catch (err) {
      assert.ok(isEntityError(err), String(err));
      return err.code;
    }
    return undefined;
  };
  assert.equal(code(() => entityid.generate("User")), "invalid_prefix");
  assert.equal(code(() => entityid.encode(1n, "user")), "invalid_prefix"); // swapped arguments
  assert.equal(code(() => entityid.generate(Symbol("x"))), "invalid_prefix");
  assert.equal(code(() => entityid.parse("nope")), "invalid_id");
  assert.equal(code(() => entityid.encode("user", -1)), "invalid_value");
  assert.equal(code(() => entityid.firstIdAt(0)), "invalid_value");
  assert.equal(code(() => new Entity({ node: -1 })), "invalid_node");
  assert.equal(code(() => new Entity({ node: 0, epoch: -1 })), "invalid_epoch");
  assert.equal(code(() => new Entity({ node: 0, clock: fixed(0) }).nextId()), "clock_before_epoch");
  assert.equal(code(() => new Entity({ node: 0, clock: fixed(DEFAULT_EPOCH + 2 ** 41) }).nextId()), "exhausted");
});

test("EntityError is an Error", () => {
  const err = new EntityError("boom");
  assert.ok(err instanceof Error);
  assert.equal(err.name, "EntityError");
  try {
    entityid.parse("nope");
    assert.fail("should throw");
  } catch (e) {
    assert.ok(e instanceof EntityError);
    assert.equal(e.name, "EntityError");
  }
});

test("ALPHABET is in ASCII order", () => {
  assert.equal(ALPHABET.length, 62);
  assert.equal([...ALPHABET].sort().join(""), ALPHABET);
});

test("toString", () => {
  assert.equal(String(new Entity({ node: 5, epoch: 0 })), "Entity(node=5, epoch=0)");
});

// A slow, obvious parser, to check the fast one against.
function referenceParse(id) {
  const m = /^(.*)_([0-9A-Za-z]{11})([0-9A-Za-z]{22})?$/s.exec(id);
  if (!m || m[1].length > 32 || !/^[a-z][a-z0-9]*(_[a-z0-9]+)*$/.test(m[1])) return null;
  let value = 0n;
  for (const c of m[2]) value = value * 62n + BigInt(ALPHABET.indexOf(c));
  if (value > MAX_VALUE) return null;
  const timestamp = Number(value >> 22n) + DEFAULT_EPOCH;
  return {
    prefix: m[1],
    value,
    timestamp,
    node: Number((value >> 12n) & 1023n),
    sequence: Number(value & 4095n),
    secret: m[3] !== undefined,
    date: new Date(timestamp),
  };
}

test("parse and isValid agree with a simple reference on damaged IDs", () => {
  let state = 1;
  const rand = (n) => (state = (state * 48271) % 2147483647) % n; // repeatable
  const chars = ALPHABET + "_-!\u00e9\n ";
  const prefixes = ["a", "user", "api_key", "a".repeat(32)];
  let rejected = 0;
  for (let i = 0; i < 20_000; i++) {
    // 0-B as the first digit straddles the largest value, "AzL8n0Y58m7".
    let id = `${prefixes[rand(4)]}_${ALPHABET[rand(12)]}`;
    for (let n = rand(2) ? 10 : 32; n > 0; n--) id += ALPHABET[rand(62)];
    for (let edits = rand(3); edits > 0; edits--) {
      const at = rand(id.length);
      id = id.slice(0, at) + (rand(3) ? chars[rand(chars.length)] : "") + id.slice(at + rand(2));
    }
    const expected = referenceParse(id);
    assert.equal(entityid.isValid(id), expected !== null, JSON.stringify(id));
    if (expected) assert.deepEqual(entityid.parse(id), expected);
    else {
      rejected++;
      assert.throws(() => entityid.parse(id), isEntityError);
    }
  }
  assert.ok(rejected > 4_000 && rejected < 16_000, `${rejected} rejected`);
});
