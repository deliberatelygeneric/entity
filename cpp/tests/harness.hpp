// A tiny, dependency-free test harness.
#ifndef ENTITY_TESTS_HARNESS_HPP
#define ENTITY_TESTS_HARNESS_HPP

#include <cstring>
#include <exception>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

namespace harness {

struct Case {
  const char* name;
  void (*fn)();
};

inline std::vector<Case>& registry() {
  static std::vector<Case> cases;
  return cases;
}

struct State {
  int failures = 0;
  int checks = 0;
  std::string context;
  const char* current = "";
};

inline State& state() {
  static State s;
  return s;
}

struct Registrar {
  Registrar(const char* name, void (*fn)()) { registry().push_back({name, fn}); }
};

/// Labels failures inside a loop, e.g. with the vector being checked.
struct Context {
  explicit Context(std::string label) : saved(state().context) { state().context = std::move(label); }
  ~Context() { state().context = saved; }
  Context(const Context&) = delete;
  Context& operator=(const Context&) = delete;
  std::string saved;
};

inline void fail(const char* file, int line, const std::string& what) {
  State& s = state();
  ++s.failures;
  std::cerr << "  FAIL " << s.current << " (" << file << ":" << line << ")";
  if (!s.context.empty()) std::cerr << " [" << s.context << "]";
  std::cerr << "\n    " << what << "\n";
}

template <typename A, typename B>
void check_eq(const A& a, const B& b, const char* ea, const char* eb, const char* file, int line) {
  ++state().checks;
  if (!(a == b)) {
    std::ostringstream os;
    os << ea << " == " << eb << "\n    left:  " << a << "\n    right: " << b;
    fail(file, line, os.str());
  }
}

inline int run(int argc, char** argv) {
  const char* filter = argc > 1 ? argv[1] : nullptr;
  int ran = 0;
  for (const Case& c : registry()) {
    if (filter && std::strstr(c.name, filter) == nullptr) continue;
    State& s = state();
    s.current = c.name;
    const int before = s.failures;
    try {
      c.fn();
    } catch (const std::exception& e) {
      fail(__FILE__, __LINE__, std::string("unexpected exception: ") + e.what());
    } catch (...) {
      fail(__FILE__, __LINE__, "unexpected non-std exception");
    }
    ++ran;
    std::cout << (s.failures == before ? "ok   " : "FAIL ") << c.name << "\n";
  }
  const State& s = state();
  std::cout << "\n" << ran << " tests, " << s.checks << " checks, " << s.failures << " failures\n";
  return (s.failures == 0 && ran > 0) ? 0 : 1;
}

}  // namespace harness

#define TEST(name)                                                    \
  static void name();                                                 \
  static const ::harness::Registrar name##_registrar{#name, &name};   \
  static void name()

#define CHECK(cond)                                                          \
  do {                                                                       \
    ++::harness::state().checks;                                             \
    if (!(cond)) ::harness::fail(__FILE__, __LINE__, "CHECK(" #cond ")");    \
  } while (0)

#define CHECK_EQ(a, b) ::harness::check_eq((a), (b), #a, #b, __FILE__, __LINE__)

// Asserts that `expr` throws entity::Error with the given code.
#define CHECK_THROWS_CODE(expr, expected)                                              \
  do {                                                                                 \
    ++::harness::state().checks;                                                       \
    bool threw_ = false;                                                               \
    try {                                                                              \
      (void)(expr);                                                                    \
    } catch (const ::entity::Error& e_) {                                              \
      threw_ = true;                                                                   \
      if (e_.code() != (expected))                                                     \
        ::harness::fail(__FILE__, __LINE__, "wrong error code from " #expr ": " +      \
                                                std::string(e_.what()));               \
    } catch (...) {                                                                    \
      threw_ = true;                                                                   \
      ::harness::fail(__FILE__, __LINE__, "non-entity exception from " #expr);         \
    }                                                                                  \
    if (!threw_) ::harness::fail(__FILE__, __LINE__, "expected throw from " #expr);    \
  } while (0)

#endif  // ENTITY_TESTS_HARNESS_HPP
