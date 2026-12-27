// Two libraries in one process must share a default generator, or they repeat
// each other's IDs whenever ENTITY_NODE_ID is set. The same goes for the
// counters of generators they create with one node.
#include <cstdint>
#include <cstdio>

const void* generator_in_a();
const void* generator_in_b();
std::int64_t next_id_in_a();
std::int64_t next_id_in_b();

int main() {
  if (generator_in_a() != generator_in_b()) {
    std::puts("each shared library has its own default generator");
    return 1;
  }
  std::int64_t last = -1;
  for (int i = 0; i < 40000; ++i) {
    const std::int64_t id = i % 2 ? next_id_in_b() : next_id_in_a();
    if (id <= last) {
      std::puts("each shared library has its own counters");
      return 1;
    }
    last = id;
  }
  return 0;
}
