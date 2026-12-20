<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="logo/deliberately-generic-logo-colour-on-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset="logo/deliberately-generic-logo-colour-on-light.svg">
  <img alt="Deliberately Generic" src="logo/deliberately-generic-logo-colour-on-light.svg" width="320">
</picture>

# 🧬 Entity

**Pragmatic, friendly and efficient unique identifiers.**

`user_0JEZkG9znAe`

Python · TypeScript / Node · Go · Rust · C++ · Java

</div>

---

Entity IDs are short, typed, sortable, unique IDs that are easy for people to
read and fast for machines to handle. The format is the same in every language,
so an ID made in Go parses in Python, sorts correctly in Postgres and renders
the same in your TypeScript frontend.

```
user_0JEZkG9znAe                          api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1
└──┘ └─────────┘                          └─────┘ └─────────┘└────────────────────┘
type  when + where + counter              type    same as left  + 131 bits of randomness
```

## Why Entity?

- 🏷️ **Typed.** The prefix tells you what you're looking at (`user_`, `org_`,
  `inv_`), in logs, support tickets and URLs, so `acct_…` can't be mixed up
  with `user_…`.
- 📏 **Short.** 11 characters after the prefix. A UUID needs 36.
- 🔢 **One `BIGINT` underneath.** Every ID is a 63-bit integer. Store 8 bytes
  in your database and show the string in your API.
- 📈 **Sortable.** IDs sort by creation time as strings *and* as integers. That
  keeps B-tree indexes compact and gives you "newest first" for free.
- 🖱️ **Friendly.** Only `a–z A–Z 0–9 _`, so IDs are URL-safe without escaping
  and select with a single double-click.
- 🔐 **Secret IDs.** One call adds 22 random characters (~131 bits of entropy)
  for API keys, invite links and password-reset tokens.
- 🕰️ **Readable.** Get the creation time, node and sequence back from any ID.
- ⚡ **Fast and never blocking.** Millions of IDs per second per process. A
  clock jump or traffic spike never makes the generator sleep.
- 🧵 **Thread-safe**, with **zero dependencies** (Rust uses `getrandom` for OS
  randomness) and **identical behaviour** in every language, checked by
  shared test vectors.

## Install

| Language   | Package                                                    | Install                                                 |
|------------|------------------------------------------------------------|---------------------------------------------------------|
| Python     | [`entityid`](python/)                                      | `pip install entityid`                                  |
| Node / TS  | [`entityid`](node/)                                        | `npm install entityid`                                  |
| Go         | [`github.com/deliberatelygeneric/entity/go`](go/)          | `go get github.com/deliberatelygeneric/entity/go`       |
| Rust       | [`entityid`](rust/)                                        | `cargo add entityid`                                    |
| C++17      | [`entity::entity`](cpp/) (header-only)                     | CMake `FetchContent` or copy `cpp/include/entity/entity.hpp` |
| Java 11+   | [`io.github.deliberatelygeneric:entityid`](java/)          | Maven / Gradle                                          |

## Usage

<details open>
<summary><b>Python</b></summary>

```python
import entityid

entityid.generate("user")        # 'user_0JEZkG9znAe'
entityid.secret("api_key")       # 'api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1'
entityid.next_id()               # 260387289985089536 (for a BIGINT primary key)
entityid.encode("user", 260387289985089536)   # 'user_0JEZkG9znAe'

p = entityid.parse("user_0JEZkG9znAe")
p.prefix, p.node, p.sequence, p.secret  # ('user', 360, 0, False)
p.datetime                              # datetime(2026, 12, 20, ..., tzinfo=utc)

entityid.is_valid("user_0JEZkG9znAe", "user")  # True

# Your own generator: fixed node, custom epoch or a test clock.
ids = entityid.Entity(node=7)
ids.generate("order")
```
</details>

<details>
<summary><b>TypeScript / Node</b></summary>

```ts
import { generate, secret, nextId, encode, parse, isValid, Entity } from "entityid";

generate("user");                    // "user_0JEZkG9znAe"
secret("api_key");                   // "api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1"
nextId();                            // 260387289985089536n
encode("user", 260387289985089536n); // "user_0JEZkG9znAe"

const p = parse("user_0JEZkG9znAe"); // { prefix, value, timestamp, node, sequence, secret, date }
isValid("user_0JEZkG9znAe", "user"); // true

const ids = new Entity({ node: 7 });
ids.generate("order");
```

ESM and CommonJS, with types, on Node 20+ and modern browsers.
</details>

<details>
<summary><b>Go</b></summary>

```go
import entity "github.com/deliberatelygeneric/entity/go"

id, err := entity.Generate("user")        // "user_0JEZkG9znAe"
key, err := entity.Secret("api_key")
pk, err := entity.NextID()                // int64 for a BIGINT column
s, err := entity.Encode("user", pk)

p, err := entity.Parse(id)                // p.Prefix, p.Node, p.Sequence, p.Time()
ok := entity.IsValid(id, "user")

g, err := entity.New(entity.WithNode(7))
order := entity.MustGenerate("order")     // panics on error
```

Errors work with `errors.Is`: `ErrInvalidPrefix`, `ErrInvalidID`, and so on.
</details>

<details>
<summary><b>Rust</b></summary>

```rust
let id = entityid::generate("user")?;          // "user_0JEZkG9znAe"
let key = entityid::secret("api_key")?;
let pk: i64 = entityid::next_id()?;
let s = entityid::encode("user", pk)?;

let p = entityid::parse(&id)?;                 // p.prefix, p.node, p.sequence, p.system_time()
assert!(entityid::is_valid(&id, Some("user")));

let ids = entityid::Entity::builder().node(7).build()?;
let order = ids.generate("order")?;
```

Lock-free, `#![forbid(unsafe_code)]`, MSRV 1.70.
</details>

<details>
<summary><b>C++17</b></summary>

```cpp
#include <entity/entity.hpp>

std::string id  = entity::generate("user");   // "user_0JEZkG9znAe"
std::string key = entity::secret("api_key");
int64_t pk      = entity::next_id();
std::string s   = entity::encode("user", pk);

entity::Parsed p = entity::parse(id);         // p.prefix, p.node, p.sequence, p.time_point()
bool ok = entity::is_valid(id, "user");

entity::Generator::Options opts;
opts.node = 7;
entity::Generator ids(opts);
ids.generate("order");
```

```cmake
include(FetchContent)
FetchContent_Declare(entity GIT_REPOSITORY https://github.com/deliberatelygeneric/entity GIT_TAG main SOURCE_SUBDIR cpp)
FetchContent_MakeAvailable(entity)
target_link_libraries(app PRIVATE entity::entity)
```
</details>

<details>
<summary><b>Java</b></summary>

```java
import io.github.deliberatelygeneric.entity.*;

String id  = Entities.generate("user");     // "user_0JEZkG9znAe"
String key = Entities.secret("api_key");
long   pk  = Entities.nextId();
String s   = Entities.encode("user", pk);

Parsed p = Entities.parse(id);              // p.prefix(), p.node(), p.instant()
Entities.isValid(id, "user");               // true

Entity ids = Entity.builder().node(7).build();
ids.generate("order");
```

```xml
<dependency>
  <groupId>io.github.deliberatelygeneric</groupId>
  <artifactId>entityid</artifactId>
  <version>1.0.0</version>
</dependency>
```
</details>

## How it works

Every ID wraps one 63-bit integer:

```
 0 │ timestamp: 41 bits    │ node: 10 bits │ sequence: 12 bits
   │ ms since 2025-01-01   │ 0 – 1023      │ 0 – 4095 per ms
```

- **41-bit millisecond timestamp.** Enough for about 70 years (until 2094 with
  the default epoch).
- **10-bit node.** Up to 1,024 generators running at once.
- **12-bit sequence.** 4,096 IDs per millisecond per node, or about 4 million
  per second.

The integer is written in **base62** (`0-9A-Za-z`, ASCII order), padded to
exactly 11 characters, so sorting the strings gives the same order as sorting
the numbers.

**It never blocks.** When a node exhausts its 4,096 IDs in one millisecond, or
the system clock jumps backwards, Entity borrows the next millisecond instead
of sleeping. IDs stay unique and strictly increasing, and timestamps catch up
with the wall clock as soon as load drops.

**Secret IDs** append 22 characters drawn uniformly (without modulo bias) from
the OS's cryptographically secure random source. The ID stays readable and
sortable, and it can't be guessed.

The complete, language-neutral specification is
[**the Entity standard**](CONTRIBUTING.md#the-entity-standard).

## Choosing node IDs

The node keeps IDs from different machines apart. Entity picks one in this
order:

1. the `node` option you pass to a generator,
2. the `ENTITY_NODE_ID` environment variable (`0`–`1023`),
3. a cryptographically random node.

The random default is fine for a single service or a few instances. **For
larger deployments, set `ENTITY_NODE_ID`**, for example from a StatefulSet
ordinal, a database lease or an instance index, so two processes never share a
node.

## Using Entity with a database

Store the integer, not the string:

```sql
CREATE TABLE users (
  id BIGINT PRIMARY KEY,   -- entityid.next_id()
  ...
);
```

Then `encode("user", row.id)` at your API boundary and `parse(id).value` when a
request comes back. You get 8-byte keys, index locality and typed, readable IDs
on the outside.

If you'd rather store strings, the IDs sort correctly as text, so ordering by
the ID column still gives creation order.

## Good to know

- **IDs reveal their creation time.** That's usually useful, for debugging and
  for range queries. If creation time is sensitive, don't expose plain IDs.
- **Secret IDs are bearer tokens.** Store them like passwords (hashed) and
  compare them in constant time.
- **Prefix rules:** lowercase letters and digits, starting with a letter, up to
  32 characters, with single underscores allowed between segments (`api_key`).
- **One generator per process.** Generators are thread-safe; share a single
  one. The module-level helpers already do this for you.

## Contributing

Contributions are welcome, from bug reports to whole new language ports. See
[CONTRIBUTING.md](CONTRIBUTING.md) for setup, guidelines and the Entity standard,
and [SECURITY.md](.github/SECURITY.md) for reporting vulnerabilities.

## License

[Apache License 2.0](LICENSE)
