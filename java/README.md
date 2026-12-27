# entityid (Java)

Java implementation of Entity: friendly, k-sortable, 63-bit IDs like `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and
[the Entity standard](https://github.com/deliberatelygeneric/entity/blob/main/CONTRIBUTING.md#the-entity-standard) for the full specification.

Runs on Java 11+, with no runtime dependencies.

## Install

```xml
<dependency>
  <groupId>io.github.deliberatelygeneric</groupId>
  <artifactId>entityid</artifactId>
  <version>1.2.1</version>
</dependency>
```

## Usage

```java
import io.github.deliberatelygeneric.entity.Entities;
import io.github.deliberatelygeneric.entity.Entity;   // a wildcard would clash with JPA's @Entity
import io.github.deliberatelygeneric.entity.Parsed;
import java.time.Instant;

// Static helpers backed by a lazily created default generator
String id  = Entities.generate("user");      // "user_0JEZkG9znAe"
String key = Entities.secret("api_key");     // "api_key_0JEZkG9znAe" + 22 random chars
long   pk  = Entities.nextId();              // 63-bit integer for a BIGINT column
String s   = Entities.encode("user", pk);    // render a stored integer
long   n   = Entities.decode("user", s);     // and back: any other type, or a secret ID, throws
Parsed p   = Entities.parse(id);             // prefix, value, timestamp, node, sequence, isSecret
p.instant();                                 // java.time.Instant
Entities.isValid(id, "user");                // true
long from  = Entities.firstIdAt(Instant.parse("2026-01-01T00:00:00Z")); // for WHERE id >= from

// Your own generator (thread-safe; share one per process)
Entity ids = Entity.builder()
    .node(5)                                 // 0-1023, default: $ENTITY_NODE_ID or random
    .epoch(1_735_689_600_000L)               // Unix ms, default 2025-01-01T00:00:00Z
    .clock(System::currentTimeMillis)        // injectable for tests
    .sequenceStart(() -> 0)                  // tests only; default: random 0-4095 per new ms
    .build();
ids.generate("order");
```

Generators in one process that share a node share a counter too, so they never repeat each other's
IDs. Each new millisecond the 12-bit sequence starts at a random value from `SecureRandom` instead
of 0, so two processes that accidentally share a node and each make one ID in the same millisecond
collide about 1 time in 4,096 rather than always (more often when busy). Pass `sequenceStart(...)`
only to make tests reproducible (`null` restores the default; only the low 12 bits are used): a
generator with its own clock or sequence start has its own counter.

`Entity` instance methods (`nextId`, `generate`, `secret`, `parse`, `isValid`,
`firstIdAt`) mirror the static `Entities` helpers; `parse` and `firstIdAt` on an instance use that
instance's epoch.

All failures throw `EntityException` (an `IllegalArgumentException`) with a `code()` of
`INVALID_PREFIX`, `INVALID_ID`, `INVALID_NODE`, `INVALID_EPOCH`, `CLOCK_BEFORE_EPOCH` or
`EXHAUSTED`. `isValid` never throws.

## Development

```sh
mvn -B verify                                  # build and run the tests (incl. ../spec/vectors.json)
mvn -q test-compile exec:java                  # quick throughput benchmark
java -cp target/classes:target/test-classes io.github.deliberatelygeneric.entity.Bench
```

## License

[Apache-2.0](../LICENSE)
