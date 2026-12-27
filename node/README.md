# @deliberatelygeneric/entityid (Node.js / TypeScript)

🧬 The JavaScript and TypeScript implementation of Entity: pragmatic, friendly and efficient unique identifiers.
The format, guarantees and other languages are covered in the [main README](https://github.com/deliberatelygeneric/entity#readme).

```sh
npm install @deliberatelygeneric/entityid
```

```ts
import { generate, secret, nextId, parse, isValid, encode, decode, firstIdAt, Entity } from "@deliberatelygeneric/entityid";

generate("user");          // "user_0JEZkG9znAe"     sortable, 11-char body
secret("api_key");         // "api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1"
nextId();                  // 132271570944028714n    for a BIGINT primary key
encode("user", 132271570944028714n); // render a stored integer
decode("user", "user_09lnvBHUweI");  // and back: any other type, or a secret ID, is an error

parse("org_09lnvBHUweI");
// { prefix: "org", value: 132271570944028714n, timestamp: 1767225600000,
//   node: 7, sequence: 42, secret: false, date: 2026-01-01T00:00:00.000Z }

isValid("user_0JEZkG9znAe", "user"); // true; accepts secret IDs too, so check parse(id).secret if that matters

firstIdAt(new Date("2026-01-01")); // 132271570944000000n, for WHERE id >= ...

// Your own generator: fixed node, custom epoch or a custom clock.
const ids = new Entity({ node: 7, epoch: Date.UTC(2024, 0, 1) });
ids.generate("order");
```

`new Entity(options)` accepts:

| Option          | Default                                   | Purpose                                          |
| --------------- | ----------------------------------------- | ------------------------------------------------ |
| `node`          | `ENTITY_NODE_ID`, else random             | 0-1023, identifies this generator                |
| `epoch`         | `DEFAULT_EPOCH` (2025-01-01)              | custom epoch in Unix milliseconds                |
| `clock`         | `Date.now`                                | current Unix time in milliseconds                |
| `sequenceStart` | secure random bits                        | where the sequence starts in each new millisecond (low 12 bits used) |

Generators that share a node share a counter too, so they never repeat each other's
IDs within a process. Each new millisecond's sequence starts at a random value, so two
processes that happen to share a node and each make one ID in the same millisecond
collide about 1 in 4,096 times instead of always. Busier ones collide more often.
Pass `sequenceStart: () => 0` in tests for fully predictable IDs. A generator with its
own `clock` or `sequenceStart` has its own counter.

- Zero dependencies, ships ESM and CommonJS with type declarations.
- Works in Node.js 20+ and modern browsers (uses `crypto.getRandomValues`, and on Linux the kernel's random bytes as well).
- The node ID comes from the `node` option, else `ENTITY_NODE_ID`, else a random value.
  Worker threads, `cluster` workers and PM2 instances each have their own counter but read the same `ENTITY_NODE_ID`:
  leave it unset there, or give each its own `node`.
- Every error is an `EntityError` with a `code` such as `"invalid_id"`.
- Optional prefix types: `const id: Id<"user"> = generate("user")` makes the compiler reject other IDs, and
  `isValid<"user">(input, "user")` turns a checked string into an `Id<"user">`.
- `JSON.stringify` can't write a `bigint`. Send IDs to browsers as text, with `encode`.

`npm test` builds and runs the test suite (including the shared spec vectors); `npm run bench` prints throughput.

Licensed under the Apache License 2.0.
