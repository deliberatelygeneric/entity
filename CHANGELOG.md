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

### Changed

- npm: the package is published as `@deliberatelygeneric/entityid`, because
  npm doesn't allow the unscoped name `entityid`.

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

[Unreleased]: https://github.com/deliberatelygeneric/entity/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/deliberatelygeneric/entity/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/deliberatelygeneric/entity/releases/tag/v1.0.0
