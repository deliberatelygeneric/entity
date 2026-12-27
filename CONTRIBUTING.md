# Contributing to Entity

Thanks for helping make Entity better! 🧬

Entity is one ID format implemented in many languages. Every implementation must
produce and accept the **exact same IDs**, so this document is two things:

1. **The contributor guide**: how to set up, test and submit changes.
2. **[The Entity standard](#the-entity-standard)**: the normative specification
   every implementation must follow. In the standard, the words MUST, MUST NOT,
   SHOULD and MAY are used as in [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119).

---

## Table of contents

- [Ground rules](#ground-rules)
- [Repository layout](#repository-layout)
- [Development setup](#development-setup)
- [Making a change](#making-a-change)
- [Commit messages](#commit-messages)
- [Versioning and releases](#versioning-and-releases)
- [Changing the standard](#changing-the-standard)
- [Adding a new language](#adding-a-new-language)
- [Implementation guidelines](#implementation-guidelines)
- [Pull request checklist](#pull-request-checklist)
- [Reporting bugs and security issues](#reporting-bugs-and-security-issues)
- [The Entity standard](#the-entity-standard)

---

## Ground rules

- Be kind and constructive. Assume good intent.
- **The standard comes first.** If code and standard disagree, the code is wrong.
- **The shared vectors decide.** Every implementation MUST pass
  [`spec/vectors.json`](spec/vectors.json) unmodified.
- **No surprise dependencies.** Implementations have zero runtime dependencies
  beyond the language's standard library and its OS secure random source.
  (Rust's `getrandom` is the one accepted exception.)
- By contributing you agree that your work is licensed under the
  [Apache License 2.0](LICENSE).

## Repository layout

```
CONTRIBUTING.md        this guide + the Entity standard
spec/
  vectors.json         shared test vectors (generated, do not edit by hand)
  generate_vectors.py  regenerates vectors.json from the Python reference
python/                reference implementation   (PyPI: entityid)
node/                  TypeScript, ESM + CJS       (npm: @deliberatelygeneric/entityid)
go/                    Go                          (github.com/deliberatelygeneric/entity/go)
rust/                  Rust                        (crates.io: entityid)
cpp/                   header-only C++17           (CMake: entity::entity)
java/                  Java 11+                    (Maven: io.github.deliberatelygeneric:entityid)
csharp/                C#, .NET 10+                (NuGet: EntityId)
ruby/                  Ruby 3.3+                   (RubyGems: entityid)
php/                   PHP 8.3+                    (Composer: deliberatelygeneric/entityid)
composer.json          the PHP package; Composer only reads it from the top directory
postgres/              SQL functions for PostgreSQL
```

**Python is the reference implementation.** It is the one used to generate the
vectors, and it is kept deliberately plain and readable.

## Development setup

You only need the toolchain for the language you're changing. CI runs them all.

| Language | Requirements      | Test command                                                   |
|----------|-------------------|----------------------------------------------------------------|
| Python   | Python 3.10+      | `cd python && pip install -e '.[test]' && pytest`              |
| Node     | Node 20+          | `cd node && npm ci && npm test`                                |
| Go       | Go 1.21+          | `cd go && go vet ./... && go test -race ./...`                 |
| Rust     | Rust stable (the crate itself builds on 1.70) | `cd rust && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` |
| C++      | C++17, CMake 3.16+| `cd cpp && cmake -S . -B build && cmake --build build && ctest --test-dir build` |
| Java     | JDK 11+, Maven    | `cd java && mvn -B verify`                                     |
| C#       | .NET SDK 10+      | `cd csharp && dotnet test`                                     |
| Ruby     | Ruby 3.3+         | `cd ruby && bundle install && bundle exec rake test`           |
| PHP      | 64-bit PHP 8.3+, Composer | `composer install && php/vendor/bin/phpunit -c php`    |
| PostgreSQL functions | Node 20+ (it runs a PostgreSQL of its own) | `cd postgres && npm ci && npm test` |

Benchmarks: `python bench/bench.py` (Python), `npm run bench` (Node), `go test -bench=. -benchmem -run=^$` (Go),
`cargo run --release --example bench` (Rust), the `bench` target (C++), the
`Bench` class (Java), `bench/EntityId.Bench` (C#), `bench/bench.rb` (Ruby) and `bench/bench.php` (PHP). See each package's README.

## Making a change

1. **Open an issue first** for anything bigger than a bug fix or typo, so we can
   agree on the approach before you invest time.
2. Fork, then create a branch: `git checkout -b fix/parse-overflow`.
3. Make the change **with tests**. A bug fix starts with a failing test.
4. Run the test command for every language you touched.
5. Write commit messages using [Conventional Commits](#commit-messages).
6. Open a pull request using the template and fill in the checklist. Its title
   should also follow Conventional Commits, because squash merges use it as the
   commit message.

## Commit messages

We use [Conventional Commits 1.0](https://www.conventionalcommits.org/en/v1.0.0/):

```
<type>(<scope>): <imperative summary, lowercase, no full stop>

[optional body: what and why]

[optional footer: BREAKING CHANGE: ..., Closes #123]
```

| Type       | Use for                                       | Version bump |
|------------|-----------------------------------------------|--------------|
| `feat`     | A new feature or API                          | minor        |
| `fix`      | A bug fix                                     | patch        |
| `perf`     | A performance improvement                     | patch        |
| `docs`     | Documentation only                            | none         |
| `test`     | Adding or fixing tests                        | none         |
| `refactor` | Code change that neither fixes nor adds       | none         |
| `build`    | Packaging, build system, dependencies         | none         |
| `ci`       | CI configuration                              | none         |
| `chore`    | Maintenance that fits nothing else            | none         |

**Scopes:** `python`, `node`, `go`, `rust`, `cpp`, `java`, `csharp`, `ruby`, `php`, `postgres`,
`spec` (the standard and vectors), `deps`, `release`. Leave the scope out for repo-wide changes.

**Breaking changes** add `!` after the type or scope and a `BREAKING CHANGE:`
footer. They trigger a **major** version bump.

```
fix(go): reject 12-character bodies in Parse
feat(rust)!: return Parsed by value from parse

BREAKING CHANGE: parse now returns Parsed instead of Box<Parsed>.
```

## Versioning and releases

Entity follows [Semantic Versioning 2.0](https://semver.org/spec/v2.0.0.html).
**All packages share one version**, so `entityid 1.4.2` means the same thing in
every language. See [CHANGELOG.md](CHANGELOG.md) for what counts as major,
minor and patch.

Releases are automatic. To cut one, a maintainer:

1. moves the `[Unreleased]` entries in `CHANGELOG.md` under the right headings
   (the bump below dates them),
2. runs `python3 scripts/version.py bump X.Y.Z`, which updates the version in
   every package and doc at once,
3. commits `chore(release): X.Y.Z` and pushes to `main`.

The [release workflow](.github/workflows/release.yml) then runs the full test
suite, tags `vX.Y.Z` and `go/vX.Y.Z`, and publishes to npm, PyPI, crates.io,
Maven Central, NuGet, RubyGems and GitHub Packages, then creates a GitHub Release from the
changelog.
Packagist takes the PHP package from the tag by itself.
A registry that already has the version is skipped, so a failed release can be
finished with **Actions → Release → Run workflow**.

NuGet and RubyGems trust this repository's `release.yml` through trusted
publishing. Their jobs need two repository variables, and are skipped without
them: `NUGET_USER`, the nuget.org username (not organization) that made the policy, and
`RUBYGEMS_OWNER_ID`, the RubyGems account ID.

A major version also needs the Go module path to end in `/vN`. The bump refuses to
run until `go/go.mod` says so.

`python3 scripts/version.py` on its own prints the version and fails if any
package disagrees.

## Changing the standard

A change to the standard affects every user in every language, so it has a
higher bar:

1. Open an issue with the **Standard change** template first and describe the
   motivation, the compatibility impact and the alternatives.
2. In the same pull request:
   - update [the standard](#the-entity-standard) below,
   - update `spec/generate_vectors.py` and regenerate:
     `python3 spec/generate_vectors.py`,
   - update **all** implementations so they pass the new vectors.
3. CI fails if `spec/vectors.json` is out of date with the generator.

**Compatibility promise:** within a major version, an ID that was valid stays
valid and keeps decoding to the same value. Changing the alphabet, bit layout,
body length or default epoch is a breaking change and needs a new major version
of the standard.

## Adding a new language

New ports are very welcome! A port is accepted when it:

- lives in its own top-level directory named after the language,
- implements the full [API surface](#8-api-surface),
- loads `spec/vectors.json` in its tests and passes every vector,
- covers the behaviour tests listed in [§10](#10-conformance), and
- adds a CI job in `.github/workflows/ci.yml` and a row to the
  [layout](#repository-layout) and [setup](#development-setup) tables.

## Implementation guidelines

These apply to every port.

- **Be idiomatic.** Follow the language's naming conventions (`next_id` /
  `nextId` / `NextID`), error style (exceptions, `Result`, `error` values) and
  packaging norms.
- **Keep the hot path lean.** No reflection when generating or parsing, and
  regular expressions only where a benchmark shows they win (as in Python).
  Where the language allows, encode into a fixed 11-byte buffer and allocate
  the result string once.
- **Never leak IDs in errors.** Error messages MUST NOT contain the ID being
  parsed, because a rejected secret ID would otherwise end up in logs. That
  includes any "prefix" taken from it that isn't valid: it may be part of the
  secret.
- **No raw control characters in errors.** A quoted prefix or environment value
  is escaped or cleaned, so it can't forge log lines.
- **Never fail silently.** Invalid input raises or returns an error. Never
  truncate, clamp or guess.
- **Thread safety.** Generators are safe to share between threads (lock, atomic
  compare-and-swap, or single-threaded runtime).
- **Document public API** with the language's doc tooling and examples.

## Pull request checklist

- [ ] Tests added or updated, and the test command passes locally.
- [ ] `spec/vectors.json` passes unmodified (or was regenerated as part of an
      approved standard change).
- [ ] Public API changes are mirrored in every language, or there is a tracking
      issue for the others.
- [ ] Docs and READMEs updated.
- [ ] No new runtime dependencies.

## Reporting bugs and security issues

- **Bugs and feature requests:** use the issue templates.
- **Security issues** (for example weak randomness in secret IDs, or anything
  that allows predicting or forging secrets): **do not open a public issue.**
  Report privately through GitHub's
  [private vulnerability reporting](https://github.com/deliberatelygeneric/entity/security/advisories/new).

---

# The Entity standard

**Version 1.3.** This section is normative. Every implementation MUST conform to it
and pass [`spec/vectors.json`](spec/vectors.json).

## 1. Anatomy

```
user_0JEZkG9znAe
└──┘ └─────────┘
prefix   body (11 chars)

api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1
└─────┘ └─────────┘└────────────────────┘
prefix   body       secret (22 chars)
```

An Entity ID is `prefix "_" body`, where `body` is either:

- a **standard body**: 11 base62 characters encoding a 63-bit integer, or
- a **secret body**: the 11 standard characters followed by 22 random base62
  characters (33 characters in total).

The two kinds are told apart by body length alone.

## 2. Prefix

- 1–32 characters.
- MUST match `^[a-z][a-z0-9]*(_[a-z0-9]+)*$`: lowercase ASCII letters and
  digits, starting with a letter. Single underscores MAY separate segments
  (`api_key`). A prefix MUST NOT start or end with `_` or contain `__`.
- The body alphabet never contains `_`, so an ID is split at its **last**
  underscore.
- A prefix is REQUIRED. It tells humans and code what an ID refers to.

## 3. The 63-bit integer

```
 bit 63   62 ................ 22   21 ....... 12   11 ....... 0
 ┌───┬──────────────────────────┬───────────────┬──────────────┐
 │ 0 │  timestamp (41 bits)     │  node (10)    │ sequence (12)│
 └───┴──────────────────────────┴───────────────┴──────────────┘
```

- **Bit 63 is always 0.** The value fits a signed 64-bit integer (`BIGINT` in
  SQL, `i64`, `int64`, `long`) and is always non-negative.
- **timestamp**: milliseconds since the epoch. Default epoch:
  `2025-01-01T00:00:00Z` = `1735689600000` ms Unix time. 41 bits give about 69.7
  years, which lasts until 2094 with the default epoch.
- **node**: 0–1023. Identifies the generating process or machine.
- **sequence**: 0–4095. Counter within one millisecond on one node.

`value = (timestamp << 22) | (node << 12) | sequence`

## 4. Base62 body encoding

- Alphabet, in ASCII order so that string order equals numeric order:
  `0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz`
- Big-endian, left-padded with `0` to exactly 11 characters.
- Decoding MUST reject a wrong length, characters outside the alphabet
  (including any non-ASCII character), and values greater than `2^63 - 1`
  (`AzL8n0Y58m7`).
- Consequence: IDs with the same prefix sort lexicographically in creation
  order (k-sortable).

## 5. Secret part

- 22 characters, each chosen uniformly at random from the base62 alphabet using
  a cryptographically secure random source (about 131 bits of entropy).
- Implementations MUST avoid modulo bias: discard random bytes `>= 248`
  (`248 = 62 × 4`) and use `byte % 62`.
- Secret IDs are for API keys, invite links and other bearer tokens. The
  standard body, and with it the creation time, stays readable.
- If the secure random source fails, an implementation MUST raise an error
  (or panic where that is the language norm). It MUST NOT fall back to a weaker
  source.

## 6. Generation algorithm

Each generator has a `node`, an `epoch`, a sequence-start source `start()` and a
counter: `last` (initially `-1`) and `sequence`. Generation MUST be atomic per
counter:

```
now = clock_unix_ms() - epoch
if now < 0:            error (clock before epoch)
if now > last:         last = now; sequence = start() & 4095
else:                  sequence += 1
                       if sequence > 4095: last += 1; sequence = 0
if last >= 2^41:       error (timestamp space exhausted)
return (last << 22) | (node << 12) | sequence
```

- **Shared counters.** Generators in one process with the same `node` and `epoch`
  MUST use the same counter, so they never repeat each other's IDs. A counter MUST
  outlive the generators that use it: one created later carries on from there. A
  generator with a custom clock or `start()` has a counter of its own, so tests stay
  predictable. Where threads can't share memory (Ractors, worker threads), each one
  counts as a process.
- **Random sequence start.** Whenever the clock moves on to a new millisecond,
  the sequence starts at a random value from 0–4095 instead of 0. Two
  processes that share a node number then collide only if they also draw the
  same start in the same millisecond, about 1 in 4,096 instead of always. That
  is for one ID each: if both make `k` IDs in the millisecond, their ranges
  overlap with a probability of up to `(2k − 1) / 4096`. It also stops outsiders reading how many IDs were made in each millisecond.
- **Borrowed milliseconds start at 0.** When the sequence overflows, the next
  millisecond is borrowed and starts at 0, so peak throughput stays at 4,096
  IDs per millisecond per counter.
- **`start()`** is called exactly once each time `now > last`, and never
  otherwise. Only its low 12 bits are used. By default it MUST read the secure
  random source each time. Sequence values aren't secret, but processes copied
  from one memory image (a fork, or a snapshot such as Lambda SnapStart) would all
  repeat the output of a generator kept in memory. It runs at most once per
  millisecond, so the cost stays small. Implementations MUST let tests replace it,
  so the shared vectors are reproducible.
- **Forked processes.** Where pre-forking servers are common (Python, Ruby, PHP), a
  forked child SHOULD re-draw a random node, so workers don't all inherit the same
  one. Nodes set explicitly stay as they are.
- **Copied memory.** Random bytes for secrets MUST NOT be fetched ahead and kept
  for later IDs: processes started from one snapshot would share them. Some secure
  random sources keep their own state in memory, such as OpenSSL's, which Node and
  .NET use on Linux. Where the operating system's bytes can be read directly,
  implementations MUST use them, alone or combined with such a source. A
  generator SHOULD NOT be copyable where the language makes that easy.
- **Never blocks.** On sequence overflow, or if the wall clock moves backwards,
  the generator borrows the next millisecond instead of sleeping. Under
  sustained load above about 4 million IDs per second per counter, timestamps
  can therefore run slightly ahead of the wall clock. They catch up once load
  drops.
- **Strictly monotonic** per counter, so a process never repeats an ID. Two
  processes with the same node, including one before and after a restart, have no
  such guarantee.
- The clock is read exactly once per ID.
- After a timestamp-exhausted error, an implementation MAY either keep `last`
  advanced or leave its state unchanged. Either way, it MUST NOT return an ID
  whose timestamp is `>= 2^41`.

## 7. Node selection

In order of precedence:

1. An explicit `node` option (0–1023; anything else is an error).
2. The `ENTITY_NODE_ID` environment variable: 1–4 ASCII digits with a value of
   0–1023. An empty value counts as unset. Any other value is an error and
   MUST NOT be silently ignored.
3. A cryptographically random value from 0–1023, chosen once per generator.

The random default, together with the random sequence start (§6), makes
collisions rare but not impossible. Large or busy fleets SHOULD give every
running process its own node number, which rules out collisions between them.

**One counter for everyone.** A database can make IDs for all processes at once. It
fills the node and sequence bits together with the low 22 bits of a single sequence,
as `entity_next_id` in [`postgres/`](postgres/) does. Those IDs are unique among
themselves whatever the number of processes, and `parse` still reads them, but their
`node` doesn't name a process. They SHOULD NOT be mixed with generated IDs in one
table.

## 8. API surface

Names follow each language's conventions. Every implementation provides:

| Operation   | Description                                                   |
|-------------|---------------------------------------------------------------|
| generator   | Construct with optional `node`, `epoch`, `clock` and `sequence_start` (a test hook for §6). |
| `generate`  | `prefix → "prefix_<11 chars>"`                                |
| `secret`    | `prefix → "prefix_<11 chars><22 chars>"`                      |
| `next_id`   | The raw 63-bit integer, for database primary keys.            |
| `encode`    | `(prefix, integer) → string`, to render a stored integer.     |
| `decode`    | `(prefix, string) → integer`, the inverse of `encode`, for an ID from outside. Accepts only a normal ID with exactly that prefix. |
| `parse`     | `string → {prefix, value, timestamp, node, sequence, secret}` |
| `is_valid`  | `(string, optional expected prefix) → bool`, never errors. Accepts normal and secret IDs. |
| `first_id_at` | `time → integer`: the smallest value an ID made at that time can have, `(time − epoch) << 22`. A time outside the epoch's 41 bits is an error. |

- `parse().timestamp` is Unix milliseconds (the epoch is added back).
- Module- or package-level helpers use a lazily created default generator and
  the default epoch. `parse`, `encode`, `decode`, `is_valid` and `first_id_at` MUST NOT
  need a generator.
- `decode` MUST reject a secret ID, so that each integer has one accepted text. It MUST
  report an invalid `prefix` argument as `InvalidPrefix`, and anything wrong with the
  ID, its prefix included, as `InvalidId`: the first is a mistake in the program, the
  second is bad input. It MUST NOT show either argument in the error, because with the
  two swapped the prefix is the ID.

## 9. Errors

Implementations MUST raise or return an error, and never truncate or return a
partial result, for:

| Condition                         | Typical name         |
|-----------------------------------|----------------------|
| Invalid prefix                    | `InvalidPrefix`      |
| Malformed ID or base62 overflow   | `InvalidId` (or `InvalidPrefix`, when `parse` finds a bad prefix) |
| `decode` of a secret ID or another prefix | `InvalidId`  |
| `encode` value outside 0…2^63−1, or `first_id_at` time out of range | `InvalidValue` (some ports use `InvalidId`) |
| Node outside 0–1023               | `InvalidNode`        |
| Epoch negative or too large¹     | `InvalidEpoch`       |
| Clock before epoch                | `ClockBeforeEpoch`   |
| Timestamp space exhausted         | `Exhausted`          |

¹ Implementations with fixed-width integers MUST reject epochs above
`2^63 − 2^41`, so that `epoch + timestamp` can never overflow. The same applies
to the largest exact integer of a language without 64-bit timestamps.

Error messages MUST NOT include the ID being parsed, or any part of it that
failed validation.

## 10. Conformance

An implementation conforms when its test suite:

1. passes every entry in `spec/vectors.json`:
   - `valid`: parse each ID into exactly the listed fields, `encode` each
     non-secret entry back to the same string, and `decode` it to its value;
   - `decode_errors`: `decode` fails with the listed kind of error;
   - `invalid`: every string fails to parse and `is_valid` returns false;
   - `invalid_prefixes`: `generate`, `secret` and `encode` reject each one;
   - `base62`: encode and decode each value;
   - `first_ids`: `first_id_at` returns each value;
   - `invalid_timestamps`: `first_id_at` rejects each time;
   - `generation`: a generator with `node`, a scripted `clock` and a scripted
     `sequence_starts` source yields exactly `values`;
2. and tests sequence overflow without blocking, monotonic and sorted output,
   concurrent uniqueness, clock-before-epoch, exhaustion, invalid node, epoch
   and `ENTITY_NODE_ID` values, secret shape and character uniformity, and a
   custom epoch, and that two generators with the same node never repeat each
   other's IDs.
