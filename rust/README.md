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
let key = entityid::secret("sk_live")?;          // "sk_live_0JEZkG9znAe" + 22 random chars
let pk: i64 = entityid::next_id()?;              // raw value for a BIGINT column
let rendered = entityid::encode("order", pk)?;   // "order_..."

let p = entityid::parse(&id)?;                   // prefix, value, timestamp, node, sequence, secret
assert!(entityid::is_valid(&id, Some("user")));

// Your own generator: fixed node, custom epoch or a test clock.
let ids = entityid::Entity::builder().node(5).build()?;
let invoice = ids.generate("invoice")?;
# Ok::<(), entityid::Error>(())
```

* `Entity` is `Send + Sync` and lock-free; generation never blocks.
* The node comes from `.node(..)`, then `ENTITY_NODE_ID`, then a random value.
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
