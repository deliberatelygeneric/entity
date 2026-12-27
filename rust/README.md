# entityid (Rust)

The Rust implementation of **Entity**: pragmatic, friendly and efficient
unique identifiers such as `user_0JEZkG9znAe`. See the
[main README](https://github.com/deliberatelygeneric/entity#readme) for the
format, and [the Entity standard](https://github.com/deliberatelygeneric/entity/blob/main/CONTRIBUTING.md#the-entity-standard)
for the specification.

```toml
[dependencies]
entityid = "1"
```

```rust
let id = entityid::generate("user")?;            // "user_0JEZkG9znAe"
let key = entityid::secret("api_key")?;          // "api_key_0JEZkG9znAe" + 22 random chars
let pk: i64 = entityid::next_id()?;              // raw value for a BIGINT column
let rendered = entityid::encode("order", pk)?;   // "order_..."
let back = entityid::decode("order", &rendered)?; // any other type, or a secret ID, is an error
assert_eq!(back, pk);

let from = entityid::first_id_at(1767225600000)?; // Unix ms, for WHERE id >= from

let p = entityid::parse(&id)?;                   // prefix, value, timestamp, node, sequence, secret
assert!(entityid::is_valid(&id, Some("user")));

// Your own generator: fixed node, custom epoch or a test clock.
let ids = entityid::Entity::builder().node(5).build()?;
let invoice = ids.generate("invoice")?;

// Fully reproducible IDs for tests: fixed clock and sequence start.
let test_ids = entityid::Entity::builder()
    .node(1)
    .clock(|| entityid::DEFAULT_EPOCH + 1)
    .sequence_start(|| 0)
    .build()?;
assert_eq!(test_ids.generate("acct")?, "acct_0000000HcC8");
# Ok::<(), entityid::Error>(())
```

* `Entity` is `Send + Sync` and lock-free; generation never blocks.
* The node comes from `.node(..)`, then `ENTITY_NODE_ID`, then a random value.
* Generators in one process that share a node share a counter too, so they never
  repeat each other's IDs. One with its own `.clock(..)` or `.sequence_start(..)` doesn't.
* Each new millisecond starts its sequence at a random value (0-4095), so two
  processes that share a node rarely collide (about 1 in 4,096 for one ID each in the
  same millisecond) and IDs do not reveal how many were made per millisecond.
  `.sequence_start(..)` replaces the source in tests (only the low 12 bits are used).
* Only dependency: [`getrandom`](https://crates.io/crates/getrandom). No `unsafe`.
* MSRV: Rust 1.70.

## Development

```sh
cargo test                              # unit, integration, shared vectors and doctests
cargo clippy --all-targets -- -D warnings
cargo run --release --example bench     # ops/sec for generate, parse, ...
```

## License

[Apache-2.0](https://github.com/deliberatelygeneric/entity/blob/main/LICENSE)
