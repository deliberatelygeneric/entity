cmake_minimum_required(VERSION 3.16)

project(entity
  VERSION 1.2.1
  DESCRIPTION "Pragmatic, friendly and efficient unique identifiers"
  HOMEPAGE_URL "https://github.com/deliberatelygeneric/entity"
  LANGUAGES CXX)

if(CMAKE_SOURCE_DIR STREQUAL PROJECT_SOURCE_DIR)
  set(ENTITY_IS_TOP_LEVEL ON)
else()
  set(ENTITY_IS_TOP_LEVEL OFF)
endif()

option(ENTITY_BUILD_TESTS "Build the Entity tests and benchmark" ${ENTITY_IS_TOP_LEVEL})
option(ENTITY_INSTALL "Generate install rules for Entity" ${ENTITY_IS_TOP_LEVEL})

include(GNUInstallDirs)

find_package(Threads REQUIRED)

add_library(entity INTERFACE)
add_library(entity::entity ALIAS entity)
target_include_directories(entity INTERFACE
  $<BUILD_INTERFACE:${CMAKE_CURRENT_SOURCE_DIR}/include>
  $<INSTALL_INTERFACE:${CMAKE_INSTALL_INCLUDEDIR}>)
target_compile_features(entity INTERFACE cxx_std_17)
target_link_libraries(entity INTERFACE Threads::Threads)

if(ENTITY_INSTALL)
  include(CMakePackageConfigHelpers)
  set(ENTITY_CMAKE_DIR "${CMAKE_INSTALL_DATADIR}/cmake/entity")

  install(TARGETS entity EXPORT entityTargets)
  install(DIRECTORY include/ DESTINATION "${CMAKE_INSTALL_INCLUDEDIR}")
  install(EXPORT entityTargets NAMESPACE entity:: DESTINATION "${ENTITY_CMAKE_DIR}")

  configure_package_config_file(cmake/entityConfig.cmake.in
    "${CMAKE_CURRENT_BINARY_DIR}/entityConfig.cmake"
    INSTALL_DESTINATION "${ENTITY_CMAKE_DIR}")
  write_basic_package_version_file("${CMAKE_CURRENT_BINARY_DIR}/entityConfigVersion.cmake"
    COMPATIBILITY SameMajorVersion
    ARCH_INDEPENDENT)
  install(FILES
    "${CMAKE_CURRENT_BINARY_DIR}/entityConfig.cmake"
    "${CMAKE_CURRENT_BINARY_DIR}/entityConfigVersion.cmake"
    DESTINATION "${ENTITY_CMAKE_DIR}")
  install(FILES LICENSE DESTINATION "${CMAKE_INSTALL_DATADIR}/licenses/entity")
endif()

if(ENTITY_BUILD_TESTS)
  enable_testing()

  set(ENTITY_VECTORS_FILE "${CMAKE_CURRENT_SOURCE_DIR}/../spec/vectors.json"
    CACHE FILEPATH "Path to the shared spec/vectors.json")
  if(NOT EXISTS "${ENTITY_VECTORS_FILE}")
    message(FATAL_ERROR "Test vectors not found at ${ENTITY_VECTORS_FILE}; set ENTITY_VECTORS_FILE")
  endif()

  if(MSVC)
    set(ENTITY_WARNINGS /W4 /WX /permissive-)
  else()
    set(ENTITY_WARNINGS -Wall -Wextra -Wpedantic -Werror -Wshadow -Wconversion -Wsign-conversion)
  endif()

  add_executable(entity_tests tests/test_entity.cpp)
  target_link_libraries(entity_tests PRIVATE entity::entity)
  target_compile_options(entity_tests PRIVATE ${ENTITY_WARNINGS})
  target_compile_definitions(entity_tests PRIVATE ENTITY_VECTORS_PATH="${ENTITY_VECTORS_FILE}")
  add_test(NAME entity_tests COMMAND entity_tests)

  # Same suite with the portable std::random_device path forced.
  add_executable(entity_tests_random_device tests/test_entity.cpp)
  target_link_libraries(entity_tests_random_device PRIVATE entity::entity)
  target_compile_options(entity_tests_random_device PRIVATE ${ENTITY_WARNINGS})
  target_compile_definitions(entity_tests_random_device PRIVATE
    ENTITY_VECTORS_PATH="${ENTITY_VECTORS_FILE}" ENTITY_HAS_GETENTROPY=0)
  add_test(NAME entity_tests_random_device COMMAND entity_tests_random_device)

  if(NOT WIN32)
    foreach(name a b)
      add_library(entity_shared_${name} SHARED tests/shared_library.cpp)
      target_link_libraries(entity_shared_${name} PRIVATE entity::entity)
      target_compile_definitions(entity_shared_${name} PRIVATE LIBRARY_FUNCTION=generator_in_${name}
        LIBRARY_NEXT_ID=next_id_in_${name})
      set_target_properties(entity_shared_${name} PROPERTIES
        CXX_VISIBILITY_PRESET hidden VISIBILITY_INLINES_HIDDEN ON)
    endforeach()
    add_executable(entity_tests_shared_libraries tests/test_shared_libraries.cpp)
    target_link_libraries(entity_tests_shared_libraries PRIVATE entity_shared_a entity_shared_b)
    add_test(NAME entity_tests_shared_libraries COMMAND entity_tests_shared_libraries)
  endif()

  add_executable(entity_bench bench/bench.cpp)
  target_link_libraries(entity_bench PRIVATE entity::entity)
  target_compile_options(entity_bench PRIVATE ${ENTITY_WARNINGS} $<$<NOT:$<CXX_COMPILER_ID:MSVC>>:-O2>)
endif()
