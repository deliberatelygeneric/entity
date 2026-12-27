// Built twice, as two shared libraries with hidden visibility.
#include <entity/entity.hpp>

__attribute__((visibility("default"))) const void* LIBRARY_FUNCTION() { return &entity::default_generator(); }

__attribute__((visibility("default"))) std::int64_t LIBRARY_NEXT_ID() {
  static entity::Generator generator([] {
    entity::Generator::Options options;
    options.node = 7;
    return options;
  }());
  return generator.next_id();
}
