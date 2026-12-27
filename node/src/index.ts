/**
 * Entity: pragmatic, friendly and efficient unique identifiers.
 *
 * ```ts
 * import { generate } from "@deliberatelygeneric/entityid";
 * generate("user"); // "user_0JEZkG9znAe"
 * ```
 *
 * Internally the 63-bit value is handled as plain numbers (a 41-bit timestamp
 * and a 22-bit node/sequence word) so the hot paths never touch BigInt. A
 * BigInt is only built when a caller asks for the raw value.
 *
 * @packageDocumentation
 */

export const VERSION = "1.2.1";

/** The base62 alphabet, in ASCII order so string order equals numeric order. */
export const ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/** 2025-01-01T00:00:00Z in Unix milliseconds. */
export const DEFAULT_EPOCH = 1_735_689_600_000;

/** The largest valid value, 2^63 - 1. */
export const MAX_VALUE = 0x7fff_ffff_ffff_ffffn;

const MAX_TIMESTAMP = 2 ** 41 - 1;
const MAX_EPOCH = Number.MAX_SAFE_INTEGER - MAX_TIMESTAMP; // keeps epoch + timestamp exact
const MAX_NODE = 1023;
const MAX_SEQUENCE = 4095;
const LOW = 4_194_304; // 2^22: the node + sequence word
const BODY_LENGTH = 11;
const SECRET_LENGTH = 22;
const MAX_PREFIX_LENGTH = 32;
const D4 = 62 ** 4; // 14_776_336
const D2 = 62 * 62; // 3_844

/** The kind of failure behind an {@link EntityError}. */
export type EntityErrorCode =
  | "invalid_prefix"
  | "invalid_id"
  | "invalid_value"
  | "invalid_node"
  | "invalid_epoch"
  | "clock_before_epoch"
  | "exhausted"
  | "no_random_source";

/** Thrown for invalid prefixes, malformed IDs and generator failures. */
export class EntityError extends Error {
  readonly code: EntityErrorCode;

  constructor(message: string, code: EntityErrorCode = "invalid_id") {
    super(message);
    this.name = "EntityError";
    this.code = code;
  }
}

/**
 * A string known at compile time to be an ID with prefix `P`. There is no
 * runtime difference from a string. Opt in by naming the type, or by checking a
 * value with {@link isValid}:
 *
 * ```ts
 * const id: Id<"user"> = generate("user");
 * if (isValid<"user">(input, "user")) input;   // Id<"user">
 * ```
 */
export type Id<P extends string> = string & { readonly "~entityPrefix": P };

/** `P`, but never inferred from the argument: only an annotation or `<"user">` sets it. */
type Explicit<P extends string> = [P][P extends unknown ? 0 : never];

/** The decoded parts of an Entity ID. */
export interface Parsed {
  prefix: string;
  /** The raw 63-bit integer. */
  value: bigint;
  /** Creation time in Unix milliseconds. */
  timestamp: number;
  node: number;
  sequence: number;
  /** Whether the ID carries a 22-character random secret. */
  secret: boolean;
  /** Creation time as a Date. */
  date: Date;
}

export interface EntityOptions {
  /** 0-1023. Defaults to `ENTITY_NODE_ID` or a random value. */
  node?: number;
  /** Custom epoch in Unix milliseconds. Defaults to {@link DEFAULT_EPOCH}. */
  epoch?: number;
  /** Returns the current Unix time in milliseconds. Defaults to `Date.now`. */
  clock?: () => number;
  /**
   * Returns where the sequence starts in each new millisecond; only the low
   * 12 bits are used. Defaults to a fast random generator seeded from
   * `crypto.getRandomValues`, independently for each generator. Mainly useful
   * in tests, e.g. `() => 0`.
   */
  sequenceStart?: () => number;
}

// --------------------------------------------------------------------------- //
// Lookup tables
// --------------------------------------------------------------------------- //

/** Two-character base62 strings for 0..3843. */
const PAIRS: string[] = new Array(D2);
for (let i = 0; i < D2; i++) PAIRS[i] = ALPHABET[(i / 62) | 0] + ALPHABET[i % 62];

/** ASCII code -> digit, or -1. */
const INDEX = new Int8Array(128).fill(-1);
for (let i = 0; i < 62; i++) INDEX[ALPHABET.charCodeAt(i)] = i;

/** 16-bit values below this map evenly onto the 3,844 pairs; the rest are rejected. */
const PAIR_LIMIT = D2 * 17; // 65_348

// --------------------------------------------------------------------------- //
// Encoding helpers
// --------------------------------------------------------------------------- //

let lastPrefix = "";

function checkPrefix(prefix: unknown): asserts prefix is string {
  if (prefix === lastPrefix && prefix !== "") return;
  if (!isValidPrefix(prefix)) {
    const got = typeof prefix === "string" ? quote(prefix) : `a ${typeof prefix}, not a string`;
    throw new EntityError(`invalid prefix: ${got}`, "invalid_prefix");
  }
  lastPrefix = prefix;
}

/** `^[a-z][a-z0-9]*(_[a-z0-9]+)*$`, 1-32 characters. */
function isValidPrefix(prefix: unknown): prefix is string {
  if (typeof prefix !== "string") return false;
  const n = prefix.length;
  if (n === 0 || n > MAX_PREFIX_LENGTH) return false;
  let c = prefix.charCodeAt(0);
  if (c < 97 || c > 122) return false;
  let underscore = false;
  for (let i = 1; i < n; i++) {
    c = prefix.charCodeAt(i);
    if (c === 95) {
      if (underscore) return false;
      underscore = true;
    } else if ((c >= 97 && c <= 122) || (c >= 48 && c <= 57)) {
      underscore = false;
    } else {
      return false;
    }
  }
  return !underscore;
}

/**
 * Base62-encode `ts * 2^22 + low` (ts < 2^41, low < 2^22) to 11 characters.
 * The value is held as three base-2^22 limbs and long-divided by 62^4, so every
 * intermediate stays far below 2^53.
 */
function encodeParts(ts: number, low: number): string {
  let a = Math.floor(ts / LOW); // top 19 bits
  let b = ts - a * LOW; // middle 22 bits
  let c = low; // bottom 22 bits

  // First division by 62^4 -> r0 (last 4 digits).
  let qa = Math.floor(a / D4);
  let t = (a - qa * D4) * LOW + b;
  let qb = Math.floor(t / D4);
  t = (t - qb * D4) * LOW + c;
  let qc = Math.floor(t / D4);
  const r0 = t - qc * D4;

  // Second division -> r1 (middle 4 digits).
  a = qa;
  b = qb;
  c = qc;
  qa = Math.floor(a / D4);
  t = (a - qa * D4) * LOW + b;
  qb = Math.floor(t / D4);
  t = (t - qb * D4) * LOW + c;
  qc = Math.floor(t / D4);
  const r1 = t - qc * D4;

  // The remaining quotient is < 62^3 (qa is always 0 here).
  const q = qb * LOW + qc;
  const q1 = Math.floor(q / D2);
  const h1 = Math.floor(r1 / D2);
  const h0 = Math.floor(r0 / D2);
  return (
    ALPHABET[q1] +
    PAIRS[q - q1 * D2] +
    PAIRS[h1] +
    PAIRS[r1 - h1 * D2] +
    PAIRS[h0] +
    PAIRS[r0 - h0 * D2]
  );
}

/** The digit at `i`, or -1 if it isn't base62. */
function digit(s: string, i: number): number {
  const c = s.charCodeAt(i);
  return c < 128 ? INDEX[c] : -1;
}

/** The value of the three characters from `i`, or -1 if one of them isn't base62. */
function chunk3(s: string, i: number): number {
  const a = digit(s, i);
  const b = digit(s, i + 1);
  const c = digit(s, i + 2);
  return (a | b | c) < 0 ? -1 : (a * 62 + b) * 62 + c;
}

/** Like {@link chunk3}, for four characters. */
function chunk4(s: string, i: number): number {
  const abc = chunk3(s, i);
  const d = digit(s, i + 3);
  return (abc | d) < 0 ? -1 : abc * 62 + d;
}

/** Quotes a value for an error message, with every control character escaped. */
function quote(value: string): string {
  return JSON.stringify(value).replace(
    /[\u007f-\u009f\u2028\u2029]/g,
    (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"),
  );
}

type RandomSource = { getRandomValues<T extends ArrayBufferView>(array: T): T };
let rng: RandomSource | undefined;

function randomSource(): RandomSource {
  if (rng) return rng;
  const g = globalThis as { crypto?: RandomSource };
  if (g.crypto && typeof g.crypto.getRandomValues === "function") return (rng = g.crypto);
  throw new EntityError("no secure random source (globalThis.crypto.getRandomValues) available", "no_random_source");
}

type FileSystem = {
  openSync(path: string, flags: string): number;
  readSync(fd: number, buffer: ArrayBufferView): number;
};
type Runtime = {
  Deno?: unknown;
  process?: { platform?: string; getBuiltinModule?(id: string): FileSystem };
};
let readKernel: ((buffer: ArrayBufferView) => void) | null | undefined;

/**
 * A reader for the Linux kernel's random bytes, or null where there is none: on
 * other systems, in browsers and in Node before 20.16.
 */
function kernelReader(): ((buffer: ArrayBufferView) => void) | null {
  const { Deno, process } = globalThis as Runtime;
  // Deno would ask the user for permission to read the file.
  if (Deno || process?.platform !== "linux" || !process.getBuiltinModule) return null;
  try {
    const fs = process.getBuiltinModule("node:fs");
    const fd = fs.openSync("/dev/urandom", "r"); // stays open, for speed
    return (buffer) => void fs.readSync(fd, buffer);
  } catch {
    return null;
  }
}

/**
 * Fill both arrays, which have the same length, and leave the result in the first.
 *
 * Node keeps its random state in memory, so processes restored from one snapshot
 * get the same values from it. The kernel's bytes differ in each. Combining the
 * two is never weaker than either.
 */
function fillRandom(values: Uint16Array, kernel: Uint16Array): void {
  randomSource().getRandomValues(values);
  if (readKernel === undefined) readKernel = kernelReader();
  if (!readKernel) return;
  readKernel(kernel);
  for (let i = 0; i < values.length; i++) values[i] ^= kernel[i];
}

// Refilled for every secret. Keeping spare bytes for later would be faster, but
// processes started from one Node startup snapshot would then share them.
const scratch = new Uint16Array(SECRET_LENGTH / 2 + 5);
const kernelScratch = new Uint16Array(scratch.length);

/** `SECRET_LENGTH` random characters, two at a time. */
function randomSecret(): string {
  let out = "";
  let pairs = 0;
  for (;;) {
    fillRandom(scratch, kernelScratch);
    for (let i = 0; i < scratch.length; i++) {
      const r = scratch[i];
      if (r >= PAIR_LIMIT) continue; // no modulo bias
      out += PAIRS[r % D2];
      if (++pairs === SECRET_LENGTH / 2) return out;
    }
  }
}

/** Render a stored 63-bit integer as an Entity ID string. */
export function encode<P extends string = never>(prefix: Explicit<P>, value: bigint | number): Id<P>;
export function encode(prefix: string, value: bigint | number): string;
export function encode(prefix: string, value: bigint | number): string {
  checkPrefix(prefix);
  let ts: number;
  let low: number;
  if (typeof value === "bigint") {
    if (value < 0n || value > MAX_VALUE) throw new EntityError(`value out of range: ${value}`, "invalid_value");
    ts = Number(value >> 22n);
    low = Number(value & 0x3fffffn);
  } else if (typeof value === "number" && Number.isSafeInteger(value) && value >= 0) {
    ts = Math.floor(value / LOW);
    low = value - ts * LOW;
  } else {
    throw new EntityError(`value out of range: ${String(value)}`, "invalid_value");
  }
  return prefix + "_" + encodeParts(ts, low);
}

// What decodeParts() found. Returning an object from it would make isValid slower.
let decodedPrefix = "";
const decoded = new Float64Array(2); // value >> 22, then node + sequence

/**
 * Decode `id` into the variables above. Returns what is wrong with it, or
 * undefined if it is well-formed: creating an error is slow, and isValid
 * doesn't need one.
 */
function decodeParts(id: unknown): string | undefined {
  if (typeof id !== "string") return "ID must be a string";
  const sep = id.lastIndexOf("_");
  if (sep < 0) return "missing prefix separator in ID";
  const prefix = id.slice(0, sep);
  // Not echoed: with stray text after a secret ID, this holds the secret.
  if (!isValidPrefix(prefix)) return "invalid prefix in ID";
  const start = sep + 1;
  const len = id.length - start;
  if (len !== BODY_LENGTH) {
    if (len !== BODY_LENGTH + SECRET_LENGTH) return "invalid ID length";
    for (let i = start + BODY_LENGTH; i < id.length; i++) {
      if (digit(id, i) < 0) return "invalid secret part in ID";
    }
  }

  // value = (top3 * 62^4 + mid4) * 62^4 + low4
  const top = chunk3(id, start);
  const mid = chunk4(id, start + 3);
  const r0 = chunk4(id, start + 7);
  if (top < 0 || mid < 0 || r0 < 0) return "invalid character in ID";
  const hi = top * D4 + mid; // < 2^42
  const hiHigh = Math.floor(hi / LOW);
  const lo = (hi - hiHigh * LOW) * D4 + r0; // < 2^46
  const carry = Math.floor(lo / LOW);
  const ts = hiHigh * D4 + carry;
  if (ts > MAX_TIMESTAMP) return "ID value overflows 63 bits";
  decodedPrefix = prefix;
  decoded[0] = ts;
  decoded[1] = lo - carry * LOW;
  return undefined;
}

/** Whether the ID that decodeParts() just accepted is a secret one. */
function hasSecret(id: string): boolean {
  return id.length > decodedPrefix.length + 1 + BODY_LENGTH;
}

/**
 * Return the integer inside an ID of the type `prefix`: the inverse of
 * {@link encode}.
 *
 * Use it for an ID you were sent. Another type, a malformed ID and a secret ID
 * are all errors with the code `"invalid_id"`, so each integer has exactly one
 * accepted text.
 */
export function decode(prefix: string, id: string): bigint {
  // Not echoed: with the arguments swapped, this is the ID.
  if (!isValidPrefix(prefix)) throw new EntityError("invalid prefix, expected decode(prefix, id)", "invalid_prefix");
  const problem = decodeParts(id);
  if (problem !== undefined) throw new EntityError(problem);
  if (decodedPrefix !== prefix) throw new EntityError("ID has a different prefix");
  if (hasSecret(id)) throw new EntityError("expected a normal ID, got a secret ID");
  return (BigInt(decoded[0]) << 22n) | BigInt(decoded[1]);
}

function parseWith(id: string, epoch: number): Parsed {
  const problem = decodeParts(id);
  if (problem !== undefined) throw new EntityError(problem);
  const ts = decoded[0];
  const low = decoded[1];
  const timestamp = ts + epoch;
  return {
    prefix: decodedPrefix,
    value: (BigInt(ts) << 22n) | BigInt(low),
    timestamp,
    node: low >>> 12,
    sequence: low & MAX_SEQUENCE,
    secret: hasSecret(id),
    date: new Date(timestamp),
  };
}

function firstIdWith(when: unknown, epoch: number): bigint {
  const raw = when instanceof Date ? when.getTime() : when;
  if (typeof raw !== "number") throw new EntityError("time must be a Date or Unix milliseconds", "invalid_value");
  const ts = Math.floor(raw) - epoch;
  if (!(ts >= 0 && ts <= MAX_TIMESTAMP)) {
    throw new EntityError(`time out of range for this epoch: ${raw}`, "invalid_value");
  }
  return BigInt(ts) << 22n;
}

function nodeFromEnv(): number | undefined {
  const proc = (globalThis as { process?: { env?: Record<string, string | undefined> } }).process;
  const raw = proc && proc.env ? proc.env.ENTITY_NODE_ID : undefined;
  if (raw === undefined || raw === "") return undefined;
  if (!/^[0-9]{1,4}$/.test(raw) || Number(raw) > MAX_NODE) {
    throw new EntityError(`ENTITY_NODE_ID must be an integer 0-${MAX_NODE}, got ${quote(raw)}`, "invalid_node");
  }
  return Number(raw);
}

function randomNode(): number {
  const buf = new Uint16Array(1);
  randomSource().getRandomValues(buf);
  return buf[0] & MAX_NODE;
}

const startBuffer = new Uint16Array(1);
const kernelStartBuffer = new Uint16Array(1);

/**
 * Where the sequence starts in a new millisecond. Fetched each time, because
 * processes started from one snapshot would all repeat the output of a
 * generator kept in memory.
 */
function randomStart(): number {
  fillRandom(startBuffer, kernelStartBuffer);
  return startBuffer[0];
}

/** The last timestamp and sequence issued for one node. */
type Counter = { last: number; sequence: number };

// Generators that share a node share its counter as well, so they never repeat
// each other's IDs. The map is global because `import` and `require` load
// separate copies of this module.
const COUNTERS = Symbol.for("@deliberatelygeneric/entityid/counters");

function sharedCounter(node: number, epoch: number): Counter {
  const counters = ((globalThis as { [COUNTERS]?: Map<string, Counter> })[COUNTERS] ??= new Map());
  const key = `${epoch}:${node}`;
  let counter = counters.get(key);
  if (!counter) counters.set(key, (counter = { last: -1, sequence: 0 }));
  return counter;
}

// --------------------------------------------------------------------------- //
// Generator
// --------------------------------------------------------------------------- //

/** An Entity ID generator. Generation is synchronous, so it is always atomic. */
export class Entity {
  readonly node: number;
  readonly epoch: number;
  #clock: () => number;
  #start: () => number;
  #counter: Counter;
  #low: number;

  constructor(opts: EntityOptions = {}) {
    let node = opts.node;
    if (node === undefined) node = nodeFromEnv();
    if (node === undefined) node = randomNode();
    if (typeof node !== "number" || !Number.isInteger(node) || node < 0 || node > MAX_NODE) {
      throw new EntityError(`node must be an integer 0-${MAX_NODE}, got ${String(node)}`, "invalid_node");
    }
    const epoch = opts.epoch === undefined ? DEFAULT_EPOCH : opts.epoch;
    if (typeof epoch !== "number" || !Number.isSafeInteger(epoch) || epoch < 0 || epoch > MAX_EPOCH) {
      throw new EntityError(`epoch must be an integer 0-${MAX_EPOCH}, got ${String(epoch)}`, "invalid_epoch");
    }
    const clock = opts.clock === undefined ? Date.now : opts.clock;
    if (typeof clock !== "function") throw new EntityError("clock must be a function", "invalid_value");
    const start = opts.sequenceStart;
    if (start !== undefined && typeof start !== "function") {
      throw new EntityError("sequenceStart must be a function", "invalid_value");
    }
    this.node = node;
    this.epoch = epoch;
    this.#clock = clock;
    this.#start = start === undefined ? randomStart : start;
    // With its own clock or start, a generator keeps to itself, so tests stay predictable.
    const own = opts.clock !== undefined || start !== undefined;
    this.#counter = own ? { last: -1, sequence: 0 } : sharedCounter(node, epoch);
    this.#low = node * 4096;
  }

  /** Moves the counter on. The new ID is (counter.last, #low + counter.sequence). */
  #advance(): Counter {
    const counter = this.#counter;
    const now = Math.floor(this.#clock()) - this.epoch;
    if (now < 0) throw new EntityError("clock is before the epoch", "clock_before_epoch");
    if (Number.isNaN(now)) throw new EntityError("clock returned a non-number", "invalid_value");
    if (now > counter.last) {
      const start = this.#start();
      if (!Number.isInteger(start)) {
        throw new EntityError(`sequenceStart returned a non-integer: ${String(start)}`, "invalid_value");
      }
      counter.last = now;
      counter.sequence = start & MAX_SEQUENCE;
    } else if (++counter.sequence > MAX_SEQUENCE) {
      counter.last += 1;
      counter.sequence = 0;
    }
    if (counter.last > MAX_TIMESTAMP) throw new EntityError("timestamp space exhausted for this epoch", "exhausted");
    return counter;
  }

  /** Return the next raw 63-bit integer (ideal for a BIGINT primary key). */
  nextId(): bigint {
    const { last, sequence } = this.#advance();
    return (BigInt(last) << 22n) | BigInt(this.#low + sequence);
  }

  /** Return a new ID such as `user_0JEZkG9znAe`. */
  generate<P extends string = never>(prefix: Explicit<P>): Id<P>;
  generate(prefix: string): string;
  generate(prefix: string): string {
    checkPrefix(prefix);
    const { last, sequence } = this.#advance();
    return prefix + "_" + encodeParts(last, this.#low + sequence);
  }

  /** Return a new ID with 22 extra random characters (~131 bits). */
  secret<P extends string = never>(prefix: Explicit<P>): Id<P>;
  secret(prefix: string): string;
  secret(prefix: string): string {
    checkPrefix(prefix);
    const { last, sequence } = this.#advance();
    return prefix + "_" + encodeParts(last, this.#low + sequence) + randomSecret();
  }

  /** Decode an ID using this generator's epoch. */
  parse(id: string): Parsed {
    return parseWith(id, this.epoch);
  }

  /** Whether `id` is well-formed (and has `prefix`, if given). */
  isValid<P extends string = never>(id: unknown, prefix: Explicit<P>): id is Id<P>;
  isValid(id: unknown, prefix?: string): boolean;
  isValid(id: unknown, prefix?: string): boolean {
    return validWith(id, prefix);
  }

  /** Like {@link firstIdAt}, using this generator's epoch. */
  firstIdAt(when: Date | number): bigint {
    return firstIdWith(when, this.epoch);
  }

  toString(): string {
    return `Entity(node=${this.node}, epoch=${this.epoch})`;
  }
}

function validWith(id: unknown, prefix: string | undefined): boolean {
  return decodeParts(id) === undefined && (prefix === undefined || decodedPrefix === prefix);
}

// --------------------------------------------------------------------------- //
// Module-level convenience API
// --------------------------------------------------------------------------- //

// `import` and `require` load separate copies of this module. The copies share
// one default generator, because two would both use ENTITY_NODE_ID and repeat IDs.
const SHARED = Symbol.for("@deliberatelygeneric/entityid/default-generator");
let defaultGenerator: Entity | undefined;

function gen(): Entity {
  if (defaultGenerator) return defaultGenerator;
  const shared = globalThis as { [SHARED]?: Entity };
  return (defaultGenerator = shared[SHARED] ??= new Entity());
}

/** Return a new ID from the default generator. */
export function generate<P extends string = never>(prefix: Explicit<P>): Id<P>;
export function generate(prefix: string): string;
export function generate(prefix: string): string {
  return gen().generate(prefix);
}

/** Return a new secret ID from the default generator. */
export function secret<P extends string = never>(prefix: Explicit<P>): Id<P>;
export function secret(prefix: string): string;
export function secret(prefix: string): string {
  return gen().secret(prefix);
}

/** Return a new raw integer from the default generator. */
export function nextId(): bigint {
  return gen().nextId();
}

/** Decode an ID using the default epoch. */
export function parse(id: string): Parsed {
  return parseWith(id, DEFAULT_EPOCH);
}

/** Whether `id` is well-formed (and has `prefix`, if given). */
export function isValid<P extends string = never>(id: unknown, prefix: Explicit<P>): id is Id<P>;
export function isValid(id: unknown, prefix?: string): boolean;
export function isValid(id: unknown, prefix?: string): boolean {
  return validWith(id, prefix);
}

/**
 * The smallest raw integer an ID created at `when` could have, for querying a
 * time range on the primary key:
 * `id >= firstIdAt(start) AND id < firstIdAt(end)`.
 *
 * `when` is a Date or Unix milliseconds, floored to the millisecond. A time the
 * default epoch can't represent is an error.
 */
export function firstIdAt(when: Date | number): bigint {
  return firstIdWith(when, DEFAULT_EPOCH);
}
