# EntityId for .NET

The C# implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

## Install

```sh
dotnet add package EntityId
```

## Usage

```csharp
using DeliberatelyGeneric;

string id  = Entities.Generate("user");     // "user_0JEZkG9znAe"
string key = Entities.Secret("api_key");    // "api_key_0JEZkG9znAe" + 22 random characters
long   pk  = Entities.NextId();             // raw value for a BIGINT column
string s   = Entities.Encode("user", pk);   // render a stored integer
long   n   = Entities.Decode("user", s);    // and back: any other type, or a secret ID, throws
Entities.TryDecode("user", input, out n);   // the same, but false for a bad ID

ParsedId p = Entities.Parse(id);            // Prefix, Value, Timestamp, Node, Sequence, IsSecret, CreatedAt
Entities.TryParse(input, out var parsed);   // the same, without throwing
Entities.IsValid(id, "user");               // true

// Rows created in 2026: WHERE id >= @from AND id < @to
long from = Entities.FirstIdAt(new DateTimeOffset(2026, 1, 1, 0, 0, 0, TimeSpan.Zero));
long to   = Entities.FirstIdAt(new DateTimeOffset(2027, 1, 1, 0, 0, 0, TimeSpan.Zero));
```

These share a default generator, created on first use. To choose a node or a test clock, create your own and
share it, for example as a singleton service:

```csharp
builder.Services.AddSingleton(new EntityGenerator(new() { Node = 7 }));

// The same IDs on every run, for tests
var ids = new EntityGenerator(new() { Node = 1, Clock = () => 1767225600000, SequenceStart = () => 0 });
ids.Generate("user");                       // "user_09lnvBHUqFE"
```

- The node comes from `Node`, else `ENTITY_NODE_ID`, else a random value. An invalid `ENTITY_NODE_ID` is an
  error on first use. See [Can two IDs ever be the same?](https://github.com/deliberatelygeneric/entity#can-two-ids-ever-be-the-same)
- Generators in one process that share a node share a counter too, so they never repeat each other's IDs, unless one has
  its own `Clock` or `SequenceStart`.
- Failures throw `EntityException` (an `ArgumentException`) with a `Code`. Messages never contain the ID being parsed.
- For an ID you were sent, use `Decode` or `TryDecode`. `IsValid` accepts normal and secret IDs: check `IsSecret` where only one kind is allowed.
- `FirstIdAt` takes a `DateTimeOffset`. A `DateTime` converts implicitly, and .NET treats one of unspecified kind as
  local time, so set its kind to UTC first.
- Send IDs to browsers as text: JavaScript rounds a 63-bit JSON number.
- Thread-safe, no dependencies, works with Native AOT and trimming. Needs .NET 10 or newer.

## Development

```sh
dotnet test
dotnet run -c Release --project bench/EntityId.Bench
```

Licensed under Apache-2.0.
