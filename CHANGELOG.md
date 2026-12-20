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

- Python: the minimum supported version is now 3.10. Python 3.9 reached end of
  life in October 2025 and can no longer be tested on current CI runners.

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

[Unreleased]: https://github.com/deliberatelygeneric/entity/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/deliberatelygeneric/entity/releases/tag/v1.0.0
