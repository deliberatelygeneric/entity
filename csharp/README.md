# EntityId for .NET

The C# implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

## Install

EntityId isn't on NuGet yet. From your project's folder, get the source from GitHub and
reference it:

```sh
git clone --depth 1 --branch v1.2.0 https://github.com/deliberatelygeneric/entity ../entity
dotnet add reference ../entity/csharp/src/EntityId/EntityId.csproj
```

Keep it next to your project's folder, not inside it: .NET compiles every `.cs` file inside. In a Git repository, use
`git submodule add https://github.com/deliberatelygeneric/entity ../entity` instead of cloning, so that everyone who
builds your app gets the same source.

## Usage

```csharp
using DeliberatelyGeneric;

string id  = EntityId.Generate("user");     // "user_0JEZkG9znAe"
string key = EntityId.Secret("api_key");    // "api_key_0JEZkG9znAe" + 22 random characters
long   pk  = EntityId.NextId();             // raw value for a BIGINT column
string s   = EntityId.Encode("user", pk);   // render a stored integer

ParsedId p = EntityId.Parse(id);            // Prefix, Value, Timestamp, Node, Sequence, IsSecret, CreatedAt
EntityId.TryParse(input, out var parsed);   // the same, without throwing
EntityId.IsValid(id, "user");               // true

// Rows created in 2026: WHERE id >= @from AND id < @to
long from = EntityId.FirstIdAt(new DateTimeOffset(2026, 1, 1, 0, 0, 0, TimeSpan.Zero));
long to   = EntityId.FirstIdAt(new DateTimeOffset(2027, 1, 1, 0, 0, 0, TimeSpan.Zero));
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
- Failures throw `EntityException` (an `ArgumentException`) with a `Code`. Messages never contain the ID being parsed.
- `IsValid` accepts normal and secret IDs. Check `IsSecret` where only one kind is allowed.
- `FirstIdAt` takes a `DateTimeOffset`. A `DateTime` converts implicitly, and .NET treats one of unspecified kind as
  local time, so set its kind to UTC first.
- In a class with a property named `EntityId`, the property hides this class. Add an alias at the top of the file:
  `using Ids = DeliberatelyGeneric.EntityId;`.
- Send IDs to browsers as text: JavaScript rounds a 63-bit JSON number.
- Thread-safe, no dependencies, works with Native AOT and trimming. Needs .NET 10 or newer.

## Development

```sh
dotnet test
dotnet run -c Release --project bench/EntityId.Bench
```

Licensed under Apache-2.0.
