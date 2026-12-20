// Micro-benchmarks: prints operations per second for the hot paths.
#include <entity/entity.hpp>

#include <chrono>
#include <cstdio>
#include <string>
#include <vector>

namespace {

volatile std::size_t sink = 0;

template <typename F>
void bench(const char* name, int iterations, F&& fn) {
  for (int i = 0; i < iterations / 10; ++i) fn(i);  // warm up
  const auto start = std::chrono::steady_clock::now();
  for (int i = 0; i < iterations; ++i) fn(i);
  const std::chrono::duration<double> elapsed = std::chrono::steady_clock::now() - start;
  const double secs = elapsed.count();
  std::printf("%-22s %12.0f ops/sec  (%6.1f ns/op)\n", name, iterations / secs, secs * 1e9 / iterations);
}

}  // namespace

int main() {
  entity::Generator::Options options;
  options.node = 1;
  entity::Generator g(options);
  constexpr int n = 2'000'000;

  std::vector<std::string> ids;
  ids.reserve(1024);
  for (int i = 0; i < 1024; ++i) ids.push_back(g.generate("user"));
  const std::string secret_id = g.secret("sk_live");

  bench("next_id", n, [&](int) { sink = sink + static_cast<std::size_t>(g.next_id()); });
  bench("generate", n, [&](int) { sink = sink + g.generate("user").size(); });
  bench("secret", n / 4, [&](int) { sink = sink + g.secret("sk_live").size(); });
  bench("parse", n, [&](int i) { sink = sink + static_cast<std::size_t>(entity::parse(ids[static_cast<std::size_t>(i & 1023)]).value); });
  bench("parse (secret)", n, [&](int) { sink = sink + static_cast<std::size_t>(entity::parse(secret_id).node); });
  bench("is_valid", n, [&](int i) { sink = sink + entity::is_valid(ids[static_cast<std::size_t>(i & 1023)], "user"); });
  bench("encode", n, [&](int i) { sink = sink + entity::encode("user", i).size(); });
  return 0;
}
