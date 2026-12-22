// Built twice, as two shared libraries with hidden visibility.
#include <entity/entity.hpp>

__attribute__((visibility("default"))) const void* LIBRARY_FUNCTION() { return &entity::default_generator(); }
