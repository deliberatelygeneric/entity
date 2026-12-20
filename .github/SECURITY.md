# Security policy

## Reporting a vulnerability

Please **do not open a public issue** for security problems. Report them privately via
[GitHub private vulnerability reporting](https://github.com/deliberatelygeneric/entity/security/advisories/new).

Examples: weak or biased randomness in secret IDs, a way to predict or forge the secret
part, or a parser that accepts IDs the standard says to reject.

We aim to acknowledge reports within 72 hours.

## Supported versions

The latest release of each language package receives security fixes.

## Things to know

- The standard (non-secret) part of every ID shows its creation time and node.
  Don't use plain IDs where that's sensitive; use secret IDs for bearer tokens.
- Secret IDs have about 131 bits of entropy from the OS's secure random source.
  Store them like passwords: hashed, and compared in constant time.
