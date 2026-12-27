# entity (Go)

Go implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

```sh
go get github.com/deliberatelygeneric/entity/go
```

```go
import entity "github.com/deliberatelygeneric/entity/go"

id, err := entity.Generate("user")    // "user_0JEZkG9znAe"
key, err := entity.Secret("api_key")  // 11-char body + 22 random chars, for API keys
n, err := entity.NextID()             // raw int64 for a BIGINT primary key
s, err := entity.Encode("user", n)    // render a stored integer as an ID
n, err = entity.Decode("user", s)     // and back: any other type, or a secret ID, is an error

p, err := entity.Parse(id)            // p.Prefix, p.Value, p.Timestamp, p.Node, p.Sequence, p.Secret, p.Time()
ok := entity.IsValid(id, "user")
from, err := entity.FirstIDAt(time.Now().Add(-24 * time.Hour)) // for WHERE id >= from
```

Use your own generator to choose a node (0-1023), a custom epoch, or a test clock:

```go
g, err := entity.New(entity.WithNode(5), entity.WithEpoch(ms), entity.WithClock(func() int64 { ... }))
```

Generators in one process that share a node number share a counter too, so they never repeat each other's IDs. In each
new millisecond the sequence starts at a random value (0-4095) instead of 0, so two processes that share a node number
only collide if their sequences overlap in the same millisecond (about 1 in 4,096 for one ID each, more when busy).

For predictable IDs in tests, pass `entity.WithSequenceStart(func() int { return 0 })`. Only its low 12 bits are used. A
generator with its own clock or sequence start has its own counter.

If you don't pass a node, the generator reads `ENTITY_NODE_ID`. If that is not set, it picks a random node. An invalid
`ENTITY_NODE_ID` returns an error and is never silently ignored.

Every error wraps a sentinel you can check with `errors.Is`: `ErrInvalidPrefix`, `ErrInvalidID`,
`ErrInvalidValue`, `ErrInvalidNode`, `ErrInvalidEpoch`, `ErrClockBeforeEpoch` or `ErrExhausted`.

A `Generator` is safe for concurrent use and never blocks. `Generate` allocates once and `Parse` doesn't allocate.
The package uses only the standard library and needs Go 1.21 or newer.

Licensed under Apache-2.0.
