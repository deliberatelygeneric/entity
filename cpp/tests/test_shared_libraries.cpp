// Two libraries in one process must share a default generator, or they repeat
// each other's IDs whenever ENTITY_NODE_ID is set.
#include <cstdio>

const void* generator_in_a();
const void* generator_in_b();

int main() {
  if (generator_in_a() == generator_in_b()) return 0;
  std::puts("each shared library has its own default generator");
  return 1;
}
