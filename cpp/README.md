# Entity for C++

Header-only C++17 port of [Entity](https://github.com/deliberatelygeneric/entity): pragmatic, friendly and efficient unique identifiers. It has no dependencies and is thread-safe. See the [main README](https://github.com/deliberatelygeneric/entity) and [the Entity standard](https://github.com/deliberatelygeneric/entity/blob/main/CONTRIBUTING.md#the-entity-standard) for the format.

```cpp
#include <entity/entity.hpp>

std::string id  = entity::generate("user");     // "user_0JEZkG9znAe"
std::string key = entity::secret("api_key");    // "api_key_0JEZkG9znAe" + 22 random chars
std::int64_t pk = entity::next_id();            // raw 63-bit value for a BIGINT column

entity::Parsed p = entity::parse(id);           // prefix, value, timestamp, node, sequence, secret
auto when = p.time_point();                     // std::chrono::system_clock::time_point
bool ok   = entity::is_valid(id, "user");       // noexcept
std::string again = entity::encode("user", pk); // render a stored integer
std::int64_t n = entity::decode("user", again); // and back: any other type, or a secret ID, throws

// Rows created since a point in time: WHERE id >= from. Takes Unix ms or a system_clock time_point.
std::int64_t from = entity::first_id_at(1767225600000);
```

### Custom generators

```cpp
entity::Generator::Options opts;
opts.node  = 7;                    // 0-1023; default: $ENTITY_NODE_ID, else random
opts.epoch = 1735689600000;        // Unix ms; default 2025-01-01T00:00:00Z
opts.clock = [] { return my_ms(); };  // optional, for tests
opts.sequence_start = [] { return 0u; };  // optional, for tests; low 12 bits used
entity::Generator gen(opts);
```

Generators in one process that share a node share a counter too, so they never repeat each other's
IDs. Each new millisecond starts its sequence at a random value from 0-4095, read from the OS. Two
processes that share a node then collide only if their sequences overlap in the same millisecond:
about 1 in 4,096 for one ID each, more when busy. When a millisecond's 4,096 IDs run out, the next
millisecond is borrowed and starts at 0. Set `sequence_start` only to make tests reproducible: a
generator with its own clock or sequence start has its own counter.

Errors are thrown as `entity::Error` (derived from `std::invalid_argument`). Call `code()` to get an
`entity::Error::Code`: `InvalidPrefix`, `InvalidId`, `InvalidNode`, `InvalidEpoch`,
`ClockBeforeEpoch` or `Exhausted`.

Shared libraries in one process share the default generator. Windows DLLs, and libraries loaded with
`dlopen(..., RTLD_LOCAL)`, may each get their own: there, pass one `Generator` around or give each its own node,
because two generators with the same `ENTITY_NODE_ID` can repeat IDs.

Secrets come from `getentropy(3)` where it exists (Linux, macOS, the BSDs), else from
`std::random_device`, one per thread. With MSVC that is `rand_s`.

## Install

### CMake FetchContent (CMake 3.18+)

```cmake
include(FetchContent)
FetchContent_Declare(entity
  GIT_REPOSITORY https://github.com/deliberatelygeneric/entity.git
  GIT_TAG        v1.2.1
  SOURCE_SUBDIR  cpp)
FetchContent_MakeAvailable(entity)

target_link_libraries(my_app PRIVATE entity::entity)
```

`add_subdirectory(path/to/entity/cpp)` works the same way.

### System install

```sh
cmake -S cpp -B build && cmake --install build --prefix /usr/local
```

```cmake
find_package(entity 1 REQUIRED)
target_link_libraries(my_app PRIVATE entity::entity)
```

You can also copy `include/entity/entity.hpp` into your project.

## Development

```sh
cmake -S cpp -B build && cmake --build build && ctest --test-dir build
./build/entity_bench
```

Tests and the benchmark are built by default when this is the top-level project (`ENTITY_BUILD_TESTS`).

Licensed under Apache-2.0.
