# Changelog

All notable changes to Entity are documented here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
every package follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
All language packages share one version number. A release is tagged `vX.Y.Z`,
and the Go module is additionally tagged `go/vX.Y.Z`.

Versioning rules for Entity:

- **MAJOR**: a breaking change to [the Entity standard](CONTRIBUTING.md#the-entity-standard)
  (alphabet, bit layout, body length, default epoch), or a breaking public API
  change in any language.
- **MINOR**: new backwards-compatible features or APIs, mirrored across languages.
- **PATCH**: backwards-compatible bug fixes, performance work and docs.

## [Unreleased]

## [1.3.0] - 2026-12-27

### Security

- Node and C#: on Linux, processes restored from one memory snapshot (such as
  CRIU's) made secret IDs with the same random part. Both take their random bytes
  from OpenSSL, which keeps its state in memory. The kernel's random bytes are now
  mixed in, so every copy differs. If you made secret IDs in processes restored that
  way, replace them. The other languages weren't affected, and AWS says that .NET's
  random generator is safe with SnapStart on its own Lambda runtimes. In Node the fix
  needs version 20.16 or newer.

### Added

- **PHP** (8.3+) implementation, on Packagist as `deliberatelygeneric/entityid`.
- `decode` (`Decode` in Go and C#) in every language: the inverse of `encode`, for
  an ID from a request. It returns the number, and only accepts a normal ID of the
  type you name. Checking that took three steps before. C# also has `TryDecode`.
- **PostgreSQL functions.** `entity_encode` and `entity_decode` are for using IDs in
  queries on a `BIGINT` column. `entity_next_id` makes new ones, and never makes a
  duplicate, however many processes insert at once. See [`postgres/`](postgres/).
- Python: a command that shows an ID's type and creation time,
  `python -m entityid user_0JEZkG9znAe`.
- README: how Entity compares with UUIDv7, ULID, TypeID and Snowflake, and when to
  choose one of them. Patterns for OpenAPI and JSON Schema, and for finding leaked
  keys. How many duplicates to expect, and three ways to rule them out.

### Changed

- Fewer duplicates, in every language. Speed is about the same:
  - Generators in one process with the same node number share one counter, so they
    never repeat each other's IDs. Two busy ones used to: 2,126 duplicates in 400,000
    IDs in one test. A generator with its own clock or sequence start keeps its own
    counter, so test IDs don't change.
  - The counter's random start is read from the operating system in each new
    millisecond, instead of from a generator kept in memory. Processes copied from one
    memory image (a fork in C++ or Rust, or a snapshot) used to make the same IDs.

### Fixed

- README: a plain `TEXT` column isn't enough to store IDs as text. IDs that differ
  only in upper and lower case are different IDs, but MySQL's default settings treat
  them as equal, and some PostgreSQL settings sort them out of order. The README now
  gives a safe column type for each database. IDs stored as a `BIGINT` aren't affected.
- README: `ENTITY_NODE_ID` reaches every worker in a container, so setting it for a
  server with several workers makes duplicates more likely, not less.

## [1.2.1] - 2026-12-23

### Added

- C# is on NuGet as `EntityId`, and Ruby is on RubyGems as `entityid`. The other
  packages are unchanged.

## [1.2.0] - 2026-12-22

### Added

- **C#** (.NET 10+) and **Ruby** (3.3+) implementations. They aren't on NuGet or
  RubyGems yet; their READMEs show how to install them from GitHub.
- `first_id_at` (`firstIdAt`, `FirstIDAt`, `FirstIdAt`) in every language: the
  smallest ID a time can have, for querying by creation time on the primary key.
- TypeScript: opt-in `Id<"user">` types, so the compiler catches an order ID
  passed as a user ID. Ordinary calls compile as before, but a test double typed
  as `typeof generate`, or as part of `Entity`, may now need a cast.
- Python and Node: `EntityError` has a `code`.
- C++: `Parsed` can be compared with `==` and `!=`.
- Java: the jar contains the license. C++: so does the CMake install.

### Security

- A malformed ID could appear in the error message, and so in logs, when the
  part before its last underscore wasn't a valid prefix (Python, Node, Go, Rust).
- Node: secret IDs always use freshly fetched random bytes. Bytes used to be
  fetched 4 KB at a time, so processes started from one Node startup snapshot
  could hand out identical secrets. Restoring a whole process from memory can
  still repeat the runtime's own random state; see the README. `secret()` is
  slower as a result, at roughly half a million a second.
- Java and C++: control characters no longer reach error messages.
- C++: `parse` errors no longer repeat the prefix of the rejected ID.

### Fixed

- Node: loading the package with both `import` and `require` in one process
  created two default generators, which repeated IDs when `ENTITY_NODE_ID` was set.
- Node: a bigint or symbol as a prefix throws `EntityError`, not `TypeError`.
- Java: a bad `ENTITY_NODE_ID` throws `EntityException` instead of breaking the
  `Entities` class.
- Go: a bad `ENTITY_NODE_ID` is no longer remembered for the life of the process.
- Go and Java: an extreme custom clock can't produce an ID after an exhausted error.
- Go, Rust, Java and Node: epochs too large to add a timestamp to are rejected.
- C++: the header compiles after `<windows.h>`. Shared libraries built with
  hidden visibility share one default generator, where each used to have its own
  and repeated IDs when `ENTITY_NODE_ID` was set. Creating a generator no longer
  keeps `/dev/urandom` open, and `time_point()` reports a time it can't hold.
- Python: a fork while the default generator was being created could hang the
  child. Copying or pickling a generator, which would repeat its IDs, is an error.
  Custom clocks may return fractions. A bad `clock` or `sequence_start` is an
  `EntityError`, not a `TypeError`.
- `ENTITY_VERSION_STRING` in C++ is kept in step with the package version.

### Changed

- Python: `generate` takes about 45% less time, `encode` and `secret` 55%, `parse`
  30% (50% for a secret ID) and `is_valid` 75%.
- Node: `isValid` is about twice as fast for a valid ID and 40 times for a
  malformed one.
- Rust: `is_valid` no longer allocates for a valid ID.

## [1.1.0] - 2026-12-20

### Added

- **Random sequence start** (the Entity standard, §6). In every new
  millisecond the counter starts at a random value from 0–4,095 instead of 0.
  Two generators that share a node number now collide only about 1 in 4,096
  times instead of always, and IDs no longer reveal how many were made in each
  millisecond. The ID format is unchanged: every existing ID stays valid and
  decodes the same. Peak throughput is unchanged, because borrowed
  milliseconds still start at 0.
- A `sequence_start` hook on every generator (`sequenceStart` in TypeScript and
  Java, `WithSequenceStart` in Go) for reproducible IDs in tests.
- Python: generators re-pick a random node and counter start in forked child
  processes, so pre-forking servers don't share identical generators.

### Changed

- Python: the minimum supported version is now 3.10. Python 3.9 reached end of
  life in October 2025 and can no longer be tested on current CI runners.
- IDs generated with the default settings now have a random sequence number in
  the first ID of each millisecond. Code that relied on it being 0 should pass
  a `sequence_start` that returns 0.
- npm: the package is published as `@deliberatelygeneric/entityid`, because
  npm doesn't allow the unscoped name `entityid`.

## [1.0.0] - 2026-12-20

### Added

- The Entity standard, version 1: prefixed IDs wrapping a 63-bit integer
  (41-bit millisecond timestamp, 10-bit node, 12-bit sequence), encoded as an
  11-character, lexicographically sortable base62 body.
- Secret IDs with 22 extra cryptographically random characters (~131 bits).
- A non-blocking, strictly monotonic generator that borrows the next millisecond
  on sequence overflow or a backwards clock jump.
- Node selection from an explicit option, `ENTITY_NODE_ID`, or a secure random value.
- Shared cross-language test vectors in `spec/vectors.json`.
- Implementations: Python (`entityid`), TypeScript/Node (`entityid`), Go
  (`github.com/deliberatelygeneric/entity/go`), Rust (`entityid`), header-only
  C++17 (`entity::entity`) and Java 11+ (`io.github.deliberatelygeneric:entityid`).

[Unreleased]: https://github.com/deliberatelygeneric/entity/compare/v1.3.0...HEAD
[1.3.0]: https://github.com/deliberatelygeneric/entity/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/deliberatelygeneric/entity/compare/v1.2.0...v1.2.1
[1.2.0]: https://github.com/deliberatelygeneric/entity/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/deliberatelygeneric/entity/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/deliberatelygeneric/entity/releases/tag/v1.0.0
