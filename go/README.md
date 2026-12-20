# entity (Go)

Go implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

```sh
go get github.com/deliberatelygeneric/entity/go
```

```go
import entity "github.com/deliberatelygeneric/entity/go"

id, err := entity.Generate("user")    // "user_0JEZkG9znAe"
key, err := entity.Secret("sk_live")  // 11-char body + 22 random chars, for API keys
n, err := entity.NextID()             // raw int64 for a BIGINT primary key
s, err := entity.Encode("user", n)    // render a stored integer as an ID

p, err := entity.Parse(id)            // p.Prefix, p.Value, p.Timestamp, p.Node, p.Sequence, p.Secret, p.Time()
ok := entity.IsValid(id, "user")
```

Use your own generator to choose a node (0-1023), a custom epoch, or a test clock:

```go
g, err := entity.New(entity.WithNode(5), entity.WithEpoch(ms), entity.WithClock(func() int64 { ... }))
```

If you don't pass a node, the generator reads `ENTITY_NODE_ID`. If that is not set, it picks a random node. An invalid
`ENTITY_NODE_ID` returns an error and is never silently ignored.

Every error wraps a sentinel you can check with `errors.Is`: `ErrInvalidPrefix`, `ErrInvalidID`,
`ErrInvalidValue`, `ErrInvalidNode`, `ErrInvalidEpoch`, `ErrClockBeforeEpoch` or `ErrExhausted`.

A `Generator` is safe for concurrent use and never blocks. `Generate` allocates once and `Parse` doesn't allocate.
The package uses only the standard library and needs Go 1.21 or newer.

Licensed under Apache-2.0.
