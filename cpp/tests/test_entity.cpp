#include <algorithm>
#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <limits>
#include <mutex>
#include <optional>
#include <random>
#include <stdexcept>
#include <string>
#include <string_view>

// As <windows.h> does without NOMINMAX: the header must still compile. The
// standard headers come first because some of them undefine these macros.
#define min(a, b) (((a) < (b)) ? (a) : (b))
#define max(a, b) (((a) > (b)) ? (a) : (b))
#include <entity/entity.hpp>
#undef min
#undef max

#include <algorithm>
#include <climits>
#include <fstream>
#include <map>
#include <memory>
#include <set>
#include <sstream>
#include <thread>
#include <type_traits>

#if defined(__unix__) || defined(__APPLE__)
#include <sys/wait.h>
#include <unistd.h>
#endif

#include "harness.hpp"
#include "json.hpp"

#ifndef ENTITY_VECTORS_PATH
#error "ENTITY_VECTORS_PATH must point at spec/vectors.json"
#endif

using entity::Error;
using Code = entity::Error::Code;

namespace {

const json::Value& vectors() {
  static const json::Value v = [] {
    std::ifstream in(ENTITY_VECTORS_PATH, std::ios::binary);
    if (!in) throw std::runtime_error("cannot open " ENTITY_VECTORS_PATH);
    std::ostringstream ss;
    ss << in.rdbuf();
    return json::parse(ss.str());
  }();
  return v;
}

std::function<std::int64_t()> fixed(std::int64_t ms) {
  return [ms] { return ms; };
}

entity::Generator::Options opts(std::optional<int> node, std::function<std::int64_t()> clock = {},
                                std::int64_t epoch = entity::DEFAULT_EPOCH) {
  entity::Generator::Options o;
  o.node = node;
  o.clock = std::move(clock);
  o.epoch = epoch;
  return o;
}

std::uint32_t zero() { return 0; }

// Starts every new millisecond's sequence at 0, for tests that predate random starts.
entity::Generator::Options zero_start(entity::Generator::Options o) {
  o.sequence_start = zero;
  return o;
}

// Returns DEFAULT_EPOCH + 1, + 2, ... so every call is a new millisecond.
std::function<std::int64_t()> stepping_clock() {
  auto t = std::make_shared<std::int64_t>(entity::DEFAULT_EPOCH);
  return [t] { return ++*t; };
}

void set_env(const char* name, const char* value) {
#if defined(_WIN32)
  _putenv_s(name, value ? value : "");
#else
  if (value) setenv(name, value, 1);
  else unsetenv(name);
#endif
}

// Restores ENTITY_NODE_ID when a test ends.
struct EnvGuard {
  EnvGuard() {
    const char* v = std::getenv("ENTITY_NODE_ID");
    if (v) saved = v;
  }
  ~EnvGuard() { set_env("ENTITY_NODE_ID", saved ? saved->c_str() : nullptr); }
  EnvGuard(const EnvGuard&) = delete;
  EnvGuard& operator=(const EnvGuard&) = delete;
  std::optional<std::string> saved;
};

bool all_in_alphabet(std::string_view s) {
  return std::all_of(s.begin(), s.end(), [](char c) { return entity::ALPHABET.find(c) != std::string_view::npos; });
}

}  // namespace

// ---------------------------------------------------------------------------
// Shared cross-language vectors
// ---------------------------------------------------------------------------

TEST(vectors_header) {
  CHECK_EQ(vectors()["version"].as_int(), 1);
  CHECK_EQ(vectors()["epoch"].as_int(), entity::DEFAULT_EPOCH);
  CHECK_EQ(vectors()["max_value"].as_int(), entity::MAX_VALUE);
}

TEST(valid_vectors_parse) {
  entity::Generator g(opts(0));
  int n = 0;
  for (const auto& v : vectors()["valid"].items) {
    const std::string& id = v["id"].str();
    harness::Context ctx(id);
    for (const entity::Parsed& p : {entity::parse(id), g.parse(id)}) {
      CHECK_EQ(p.prefix, v["prefix"].str());
      CHECK_EQ(p.value, v["value"].as_int());
      CHECK_EQ(p.timestamp, v["timestamp"].as_int());
      CHECK_EQ(p.node, v["node"].as_int());
      CHECK_EQ(p.sequence, v["sequence"].as_int());
      CHECK_EQ(p.secret, v["secret"].as_bool());
    }
    CHECK(entity::is_valid(id));
    CHECK(entity::is_valid(id, v["prefix"].str()));
    CHECK(!entity::is_valid(id, "other"));
    CHECK(g.is_valid(id, std::string_view(v["prefix"].str())));
    ++n;
  }
  CHECK(n >= 16);
}

TEST(valid_vectors_encode) {
  for (const auto& v : vectors()["valid"].items) {
    if (v["secret"].as_bool()) continue;
    harness::Context ctx(v["id"].str());
    CHECK_EQ(entity::encode(v["prefix"].str(), v["value"].as_int()), v["id"].str());
  }
}

TEST(decode_vectors) {
  for (const auto& v : vectors()["valid"].items) {
    if (v["secret"].as_bool()) continue;
    harness::Context ctx(v["id"].str());
    CHECK_EQ(entity::decode(v["prefix"].str(), v["id"].str()), v["value"].as_int());
  }
  int n = 0;
  for (const auto& v : vectors()["decode_errors"].items) {
    const std::string& prefix = v["prefix"].str();
    const std::string& id = v["id"].str();
    harness::Context ctx(v["reason"].str());
    CHECK_THROWS_CODE(entity::decode(prefix, id),
                      v["error"].str() == "invalid_prefix" ? Code::InvalidPrefix : Code::InvalidId);
    try {
      entity::decode(prefix, id);
    } catch (const Error& e) {
      CHECK(std::string(e.what()).find("0JEZkG9znA") == std::string::npos);
    }
    ++n;
  }
  CHECK(n >= 15);
}

TEST(invalid_vectors) {
  int n = 0;
  for (const auto& v : vectors()["invalid"].items) {
    const std::string& s = v.str();
    harness::Context ctx("\"" + s + "\"");
    CHECK_THROWS_CODE(entity::parse(s), Code::InvalidId);
    try {
      entity::parse(s);
    } catch (const Error& e) {
      CHECK(std::string(e.what()).find("0123456789ABCDEFGHIJ") == std::string::npos);
    }
    CHECK(!entity::is_valid(s));
    CHECK(!entity::is_valid(s, "user"));
    ++n;
  }
  CHECK(n >= 25);
}

TEST(invalid_prefixes) {
  entity::Generator g(opts(0));
  for (const auto& v : vectors()["invalid_prefixes"].items) {
    const std::string& prefix = v.str();
    harness::Context ctx("\"" + prefix + "\"");
    CHECK_THROWS_CODE(g.generate(prefix), Code::InvalidPrefix);
    CHECK_THROWS_CODE(g.secret(prefix), Code::InvalidPrefix);
    CHECK_THROWS_CODE(entity::encode(prefix, 1), Code::InvalidPrefix);
    CHECK(!entity::is_valid_prefix(prefix));
  }
  // A rejected prefix must not consume a sequence number.
  entity::Generator h(zero_start(opts(0, fixed(entity::DEFAULT_EPOCH))));
  CHECK_THROWS_CODE(h.generate("Bad"), Code::InvalidPrefix);
  CHECK_EQ(h.next_id(), 0);
}

TEST(base62_vectors) {
  for (const auto& v : vectors()["base62"].items) {
    harness::Context ctx(v["value"].str());
    CHECK_EQ(entity::encode("x", v["value"].as_int()), "x_" + v["encoded"].str());
    CHECK_EQ(entity::parse("x_" + v["encoded"].str()).value, v["value"].as_int());
  }
}

TEST(first_id_vectors) {
  using std::chrono::microseconds;
  using std::chrono::milliseconds;
  using std::chrono::system_clock;
  int n = 0;
  for (const auto& v : vectors()["first_ids"].items) {
    const std::int64_t ms = v["timestamp"].as_int();
    harness::Context ctx(std::to_string(ms));
    const std::int64_t value = entity::first_id_at(ms);
    CHECK_EQ(value, v["value"].as_int());
    const entity::Parsed p = entity::parse(entity::encode("x", value));
    CHECK_EQ(p.timestamp, ms);
    CHECK_EQ(p.node, 0);
    CHECK_EQ(p.sequence, 0);
    const system_clock::time_point tp(milliseconds{ms} + microseconds{999});  // floored
    CHECK_EQ(entity::first_id_at(tp), value);
    ++n;
  }
  CHECK(n >= 4);
  n = 0;
  for (const auto& v : vectors()["invalid_timestamps"].items) {
    harness::Context ctx(std::to_string(v.as_int()));
    CHECK_THROWS_CODE(entity::first_id_at(v.as_int()), Code::InvalidId);
    ++n;
  }
  CHECK(n >= 4);
  CHECK_THROWS_CODE(entity::first_id_at(std::int64_t{INT64_MIN}), Code::InvalidId);
  CHECK_THROWS_CODE(entity::first_id_at(std::int64_t{INT64_MAX}), Code::InvalidId);
}

TEST(first_id_at_uses_the_generators_epoch) {
  entity::Generator g(zero_start(opts(1, fixed(1005), 1000)));
  CHECK_EQ(g.first_id_at(1005), std::int64_t{5} << 22);
  const std::int64_t id = g.next_id();
  CHECK(g.first_id_at(1005) <= id);
  CHECK(id < g.first_id_at(1006));
  CHECK_THROWS_CODE(g.first_id_at(999), Code::InvalidId);
}

TEST(generation_vector) {
  const auto& gen = vectors()["generation"];
  std::vector<std::int64_t> ticks;
  for (const auto& t : gen["clock"].items) ticks.push_back(t.as_int());
  std::vector<std::uint32_t> starts;
  for (const auto& s : gen["sequence_starts"].items) starts.push_back(static_cast<std::uint32_t>(s.as_int()));
  std::size_t i = 0, j = 0;
  entity::Generator::Options o = opts(static_cast<int>(gen["node"].as_int()), [&] { return ticks.at(i++); });
  o.sequence_start = [&] { return starts.at(j++); };
  entity::Generator g(o);
  std::vector<std::string> got;
  for (std::size_t k = 0; k < ticks.size(); ++k) got.push_back(std::to_string(g.next_id()));
  CHECK_EQ(j, starts.size());  // each start drawn exactly once per new millisecond
  CHECK_EQ(got.size(), gen["values"].items.size());
  for (std::size_t k = 0; k < got.size(); ++k) {
    harness::Context ctx("step " + std::to_string(k));
    CHECK_EQ(got[k], gen["values"].items[k].str());
  }
}

// ---------------------------------------------------------------------------
// Generator behaviour
// ---------------------------------------------------------------------------

TEST(generate_shape) {
  const std::string id = entity::generate("user");
  const std::size_t sep = id.rfind('_');
  CHECK_EQ(id.substr(0, sep), "user");
  CHECK_EQ(id.size() - sep - 1, entity::BODY_LENGTH);
  CHECK(all_in_alphabet(id.substr(sep + 1)));
  CHECK(entity::is_valid(id, "user"));
}

TEST(secret_shape_and_randomness) {
  const std::string a = entity::secret("api_key");
  const std::string b = entity::secret("api_key");
  CHECK(a != b);
  CHECK_EQ(a.size(), std::string("api_key_").size() + 33);
  const entity::Parsed p = entity::parse(a);
  CHECK_EQ(p.prefix, "api_key");
  CHECK(p.secret);
  CHECK(a.substr(a.size() - 22) != b.substr(b.size() - 22));
  CHECK(all_in_alphabet(a.substr(8)));
}

TEST(secret_alphabet_is_uniformish) {
  std::map<char, int> counts;
  for (char c : entity::ALPHABET) counts[c] = 0;
  const int rounds = 3000;
  for (int r = 0; r < rounds; ++r) {
    const std::string s = entity::secret("k");
    for (std::size_t i = s.size() - 22; i < s.size(); ++i) ++counts[s[i]];
  }
  CHECK_EQ(counts.size(), std::size_t{62});
  const double expected = rounds * 22.0 / 62.0;
  for (const auto& kv : counts) {
    harness::Context ctx(std::string(1, kv.first));
    CHECK(kv.second > 0.8 * expected && kv.second < 1.2 * expected);
  }
}

TEST(parse_fields_roundtrip) {
  const std::int64_t now = entity::DEFAULT_EPOCH + 1234567;
  entity::Generator g(zero_start(opts(77, fixed(now))));
  const entity::Parsed p = g.parse(g.generate("order"));
  CHECK_EQ(p.prefix, "order");
  CHECK_EQ(p.timestamp, now);
  CHECK_EQ(p.node, 77);
  CHECK_EQ(p.sequence, 0);
  CHECK(!p.secret);
  using namespace std::chrono;
  CHECK(p.time_point() == system_clock::time_point(milliseconds(now)));
  CHECK_EQ(duration_cast<milliseconds>(p.time_point().time_since_epoch()).count(), now);
}

TEST(sequence_increments_within_millisecond) {
  entity::Generator g(zero_start(opts(1, fixed(entity::DEFAULT_EPOCH + 5))));
  for (int i = 0; i < 10; ++i) CHECK_EQ(g.next_id() & 4095, i);
}

TEST(sequence_overflow_borrows_next_millisecond_without_blocking) {
  // A fixed clock would hang forever if the generator waited for the next ms.
  entity::Generator g(zero_start(opts(1, fixed(entity::DEFAULT_EPOCH + 5))));
  std::vector<std::int64_t> ids;
  for (int i = 0; i < 4096 * 3 + 1; ++i) ids.push_back(g.next_id());
  CHECK(std::is_sorted(ids.begin(), ids.end()));
  CHECK(std::adjacent_find(ids.begin(), ids.end()) == ids.end());
  const entity::Parsed last = g.parse(entity::encode("x", ids.back()));
  CHECK_EQ(last.timestamp, entity::DEFAULT_EPOCH + 8);
  CHECK_EQ(last.sequence, 0);
}

TEST(sequence_starts_randomly_in_each_new_millisecond) {
  entity::Generator g(opts(1, stepping_clock()));
  std::vector<int> starts;
  for (int i = 0; i < 4000; ++i) starts.push_back(static_cast<int>(g.next_id() & 4095));
  CHECK(std::set<int>(starts.begin(), starts.end()).size() > 2000);  // ~2,500 expected of 4,096
  CHECK(*std::min_element(starts.begin(), starts.end()) < 200);
  CHECK(*std::max_element(starts.begin(), starts.end()) > 3900);
}

TEST(sequence_start_is_drawn_only_when_the_clock_moves_on) {
  int calls = 0;
  std::int64_t ms = entity::DEFAULT_EPOCH + 1;
  entity::Generator::Options o = opts(1, [&] { return ms; });
  o.sequence_start = [&] {
    ++calls;
    return std::uint32_t{100};
  };
  entity::Generator g(o);
  for (int i = 0; i < 3; ++i) CHECK_EQ(g.next_id() & 4095, 100 + i);
  ms -= 1;  // clock goes backwards: no new draw
  g.next_id();
  ms += 2;  // new millisecond: one new draw
  g.next_id();
  CHECK_EQ(calls, 2);
}

TEST(borrowed_millisecond_starts_at_zero) {
  entity::Generator::Options o = opts(1, fixed(entity::DEFAULT_EPOCH + 5));
  o.sequence_start = [] { return std::uint32_t{4095}; };
  entity::Generator g(o);
  const std::int64_t first = g.next_id();
  const std::int64_t borrowed = g.next_id();
  CHECK_EQ(first & 4095, 4095);
  CHECK_EQ(borrowed >> 22, 6);
  CHECK_EQ(borrowed & 4095, 0);
}

TEST(sequence_start_uses_low_12_bits) {
  entity::Generator::Options o = opts(1, fixed(entity::DEFAULT_EPOCH + 5));
  o.sequence_start = [] { return std::uint32_t{4096 * 3 + 42}; };
  entity::Generator g(o);
  CHECK_EQ(g.next_id() & 4095, 42);
  entity::Generator::Options all_bits = opts(1, fixed(entity::DEFAULT_EPOCH + 5));
  all_bits.sequence_start = [] { return UINT32_MAX; };
  CHECK_EQ(entity::Generator(all_bits).next_id() & 4095, 4095);
}

TEST(generators_sharing_a_node_rarely_collide) {
  entity::Generator a(opts(5, stepping_clock()));
  entity::Generator b(opts(5, stepping_clock()));
  int same = 0;
  for (int i = 0; i < 4096 * 5; ++i) same += a.next_id() == b.next_id();
  CHECK(same < 30);  // ~5 expected; without random starts all 20,480 would collide
}

TEST(generators_with_one_node_never_repeat_each_other) {
  entity::Generator a(opts(7)), b(opts(7));
  std::int64_t last = -1;
  bool increasing = true;
  for (int i = 0; i < 40000; ++i) {
    const std::int64_t id = (i % 2 ? b : a).next_id();
    increasing = increasing && id > last;
    last = id;
  }
  CHECK(increasing);
  // A generator with its own clock or start keeps to itself, so tests stay predictable.
  for (int i = 0; i < 2; ++i) {
    CHECK_EQ(entity::Generator(zero_start(opts(7, fixed(entity::DEFAULT_EPOCH)))).next_id(), 7 << 12);
  }
}

TEST(threads_with_their_own_generators_never_share_an_id) {
  std::vector<std::vector<std::int64_t>> found(8);
  std::vector<std::thread> threads;
  for (auto& ids : found) {
    threads.emplace_back([&ids] {
      entity::Generator g(opts(8));
      for (int i = 0; i < 5000; ++i) ids.push_back(g.next_id());
    });
  }
  for (auto& t : threads) t.join();
  std::set<std::int64_t> all;
  for (const auto& ids : found) all.insert(ids.begin(), ids.end());
  CHECK_EQ(all.size(), std::size_t{40000});
}

#if defined(__unix__) || defined(__APPLE__)
// A forked process has the same memory, as does one restored from a snapshot.
TEST(copied_processes_draw_different_starts) {
  int same = 0;
  for (int i = 0; i < 4; ++i) {
    entity::Generator g(opts(1, stepping_clock()));
    g.next_id();
    std::int64_t ids[2] = {};
    for (std::int64_t& id : ids) {
      int fds[2];
      if (pipe(fds) != 0) throw std::runtime_error("pipe failed");
      const pid_t child = fork();
      if (child == 0) {
        const std::int64_t mine = g.next_id();
        _exit(write(fds[1], &mine, sizeof mine) == sizeof mine ? 0 : 1);
      }
      CHECK(read(fds[0], &id, sizeof id) == sizeof id);
      waitpid(child, nullptr, 0);
      close(fds[0]);
      close(fds[1]);
    }
    same += ids[0] == ids[1];
  }
  CHECK(same < 3);  // 1 in 4,096 each; without fresh randomness all 4 would match
}
#endif

TEST(each_generator_has_its_own_random_stream) {
  entity::Generator a(opts(1, stepping_clock()));
  entity::Generator b(opts(1, stepping_clock()));
  std::vector<std::int64_t> va, vb;
  for (int i = 0; i < 50; ++i) {
    va.push_back(a.next_id());
    vb.push_back(b.next_id());
  }
  CHECK(va != vb);
}

TEST(clock_moving_backwards_stays_monotonic) {
  std::int64_t t = entity::DEFAULT_EPOCH + 1000;
  entity::Generator g(zero_start(opts(2, [&] { return t; })));
  const std::int64_t a = g.next_id();
  t -= 500;
  const std::int64_t b = g.next_id();
  CHECK(b > a);
  CHECK_EQ(b >> 22, a >> 22);
}

TEST(strictly_monotonic_and_sortable_strings) {
  entity::Generator g(opts(3));
  std::vector<std::string> ids;
  for (int i = 0; i < 20000; ++i) ids.push_back(g.generate("evt"));
  CHECK(std::is_sorted(ids.begin(), ids.end()));
  CHECK_EQ(std::set<std::string>(ids.begin(), ids.end()).size(), ids.size());
}

TEST(thread_safety) {
  entity::Generator g(opts(9));
  constexpr int threads = 8, per_thread = 5000;
  std::vector<std::vector<std::int64_t>> out(threads);
  std::vector<std::thread> pool;
  for (int t = 0; t < threads; ++t) {
    pool.emplace_back([&g, &out, t] {
      out[static_cast<std::size_t>(t)].reserve(per_thread);
      for (int i = 0; i < per_thread; ++i) out[static_cast<std::size_t>(t)].push_back(g.next_id());
    });
  }
  for (auto& th : pool) th.join();
  std::set<std::int64_t> all;
  for (const auto& v : out) {
    CHECK(std::is_sorted(v.begin(), v.end()));  // each thread sees increasing IDs
    all.insert(v.begin(), v.end());
  }
  CHECK_EQ(all.size(), std::size_t{threads * per_thread});
}

TEST(thread_safety_strings_and_secrets) {
  entity::Generator g(opts(10));
  std::vector<std::vector<std::string>> out(4);
  std::vector<std::thread> pool;
  for (std::size_t t = 0; t < out.size(); ++t) {
    pool.emplace_back([&g, &out, t] {
      for (int i = 0; i < 2000; ++i) out[t].push_back(i % 2 ? g.secret("sk") : g.generate("u"));
    });
  }
  for (auto& th : pool) th.join();
  std::set<std::string> all;
  for (const auto& v : out) all.insert(v.begin(), v.end());
  CHECK_EQ(all.size(), std::size_t{8000});
  for (const auto& s : all) CHECK(entity::is_valid(s));
}

TEST(custom_epoch) {
  const std::int64_t epoch = 1600000000000;
  entity::Generator g(opts(0, fixed(epoch + 42), epoch));
  CHECK_EQ(g.epoch(), epoch);
  const std::string id = g.generate("u");
  CHECK_EQ(g.parse(id).timestamp, epoch + 42);
  CHECK_EQ(entity::parse(id).timestamp, entity::DEFAULT_EPOCH + 42);  // default epoch differs

  entity::Generator zero(opts(0, fixed(5), 0));
  CHECK_EQ(zero.parse(zero.generate("u")).timestamp, 5);
}

TEST(clock_before_epoch) {
  entity::Generator g(opts(0, fixed(entity::DEFAULT_EPOCH - 1)));
  CHECK_THROWS_CODE(g.next_id(), Code::ClockBeforeEpoch);
  CHECK_THROWS_CODE(g.generate("u"), Code::ClockBeforeEpoch);
  entity::Generator h(opts(0, fixed(INT64_MIN)));
  CHECK_THROWS_CODE(h.next_id(), Code::ClockBeforeEpoch);
}

TEST(timestamp_exhaustion) {
  const std::int64_t limit = std::int64_t{1} << 41;
  entity::Generator g(opts(0, fixed(entity::DEFAULT_EPOCH + limit)));
  CHECK_THROWS_CODE(g.next_id(), Code::Exhausted);
  entity::Generator huge(opts(0, fixed(INT64_MAX)));
  CHECK_THROWS_CODE(huge.next_id(), Code::Exhausted);
  CHECK_THROWS_CODE(huge.next_id(), Code::Exhausted);

  entity::Generator ok(zero_start(opts(0, fixed(entity::DEFAULT_EPOCH + limit - 1))));
  CHECK_EQ(ok.next_id() >> 22, limit - 1);
  // Borrowing past the last millisecond is also exhaustion, never a wrap.
  for (int i = 1; i <= 4095; ++i) ok.next_id();
  CHECK_THROWS_CODE(ok.next_id(), Code::Exhausted);
  CHECK_THROWS_CODE(ok.next_id(), Code::Exhausted);
}

TEST(bad_node) {
  for (int node : {-1, 1024, INT_MIN, INT_MAX}) {
    harness::Context ctx(std::to_string(node));
    CHECK_THROWS_CODE(entity::Generator(opts(node)), Code::InvalidNode);
  }
  CHECK_EQ(entity::Generator(opts(0)).node(), 0);
  CHECK_EQ(entity::Generator(opts(1023)).node(), 1023);
}

TEST(bad_epoch) {
  for (std::int64_t epoch : {std::int64_t{-1}, std::int64_t{INT64_MIN}, entity::MAX_EPOCH + 1, std::int64_t{INT64_MAX}}) {
    harness::Context ctx(std::to_string(epoch));
    CHECK_THROWS_CODE(entity::Generator(opts(0, {}, epoch)), Code::InvalidEpoch);
  }
  CHECK_EQ(entity::Generator(opts(0, {}, entity::MAX_EPOCH)).epoch(), entity::MAX_EPOCH);
}

TEST(node_from_env) {
  EnvGuard guard;
  set_env("ENTITY_NODE_ID", "321");
  CHECK_EQ(entity::Generator().node(), 321);
  CHECK_EQ(entity::Generator(opts(4)).node(), 4);  // explicit wins
  for (const char* raw : {"0", "1023", "0007"}) {
    harness::Context ctx(raw);
    set_env("ENTITY_NODE_ID", raw);
    CHECK_EQ(entity::Generator().node(), std::stoi(raw));
  }
  set_env("ENTITY_NODE_ID", "");  // empty means unset
  const int n = entity::Generator().node();
  CHECK(n >= 0 && n <= 1023);
}

TEST(bad_node_env) {
  EnvGuard guard;
  for (const char* raw : {"1024", "-1", "abc", "1.5", "\xc2\xb2", " 1", "1 ", "+1", "12345", "00000", "0x10"}) {
    harness::Context ctx(std::string("\"") + raw + "\"");
    set_env("ENTITY_NODE_ID", raw);
    CHECK_THROWS_CODE(entity::Generator(), Code::InvalidNode);
    CHECK_EQ(entity::Generator(opts(5)).node(), 5);  // explicit node skips the env var
  }
}

TEST(random_node_in_range) {
  EnvGuard guard;
  set_env("ENTITY_NODE_ID", nullptr);
  std::set<int> seen;
  for (int i = 0; i < 100; ++i) {
    const int n = entity::Generator().node();
    CHECK(n >= 0 && n <= 1023);
    seen.insert(n);
  }
  CHECK(seen.size() > 50);
}

TEST(encode_rejects_bad_values) {
  CHECK_THROWS_CODE(entity::encode("x", -1), Code::InvalidId);
  CHECK_THROWS_CODE(entity::encode("x", INT64_MIN), Code::InvalidId);
  CHECK_EQ(entity::encode("x", INT64_MAX), "x_AzL8n0Y58m7");
}

TEST(parse_respects_string_view_bounds) {
  const std::string buf = "user_0000000Hb84XYZ";
  const std::string_view view(buf.data(), 16);
  CHECK_EQ(entity::parse(view).value, 4194304);
  CHECK(entity::is_valid(view, "user"));
  const std::string nul("user_0000000000\0", 16);
  CHECK(!entity::is_valid(nul));
  CHECK_THROWS_CODE(entity::parse(nul), Code::InvalidId);
}

TEST(next_id_fits_signed_bigint) {
  const std::int64_t v = entity::next_id();
  CHECK(v > 0);
  CHECK(v <= entity::MAX_VALUE);
  CHECK(entity::next_id() > v);
}

TEST(error_type) {
  static_assert(std::is_base_of<std::invalid_argument, Error>::value, "Error is an invalid_argument");
  static_assert(noexcept(entity::is_valid(std::string_view{})), "is_valid never throws");
  try {
    entity::parse("nope");
    CHECK(false);
  } catch (const std::invalid_argument& e) {
    CHECK(std::string(e.what()).find("separator") != std::string::npos);
  }
}

TEST(parsed_equality) {
  CHECK(entity::parse("user_00000000001") == entity::parse("user_00000000001"));
  CHECK(entity::parse("user_00000000001") != entity::parse("user_00000000002"));
  CHECK(entity::parse("user_00000000001") != entity::parse("org_00000000001"));
  entity::Parsed other = entity::parse("user_00000000001");
  other.node = 5;
  CHECK(other != entity::parse("user_00000000001"));
}

TEST(messages_have_no_control_characters) {
  try {
    entity::encode("user\nFAKE\xC2\x9BLOG LINE", 1);
    CHECK(false);
  } catch (const Error& e) {
    CHECK_EQ(std::string(e.what()), std::string("invalid prefix: \"user?FAKE??LOG LINE\""));
  }
}

TEST(errors_never_leak_the_id) {
  const std::string good = entity::secret("api_key");
  const std::string random_part = good.substr(good.size() - 22);
  const std::string body = good.substr(8);
  // Corrupt the secret in several ways; none of the messages may echo it.
  const std::vector<std::string> rejected = {
      good + "x",                                   // bad length
      good.substr(0, good.size() - 1) + "-",        // bad secret character
      "api_key_-" + good.substr(9),                 // bad body character
      "api_key_zzzzzzzzzzz" + random_part,          // overflow
      "Sk_live_" + body,                            // bad prefix
      "sklive" + body,                              // no separator
  };
  for (const std::string& id : rejected) {
    harness::Context ctx(id);
    bool threw = false;
    try {
      entity::parse(id);
    } catch (const Error& e) {
      threw = true;
      const std::string what = e.what();
      CHECK(what.find(random_part) == std::string::npos);
      CHECK(what.find(random_part.substr(0, 8)) == std::string::npos);
      CHECK(what.find(body.substr(0, 11)) == std::string::npos);
      CHECK(!what.empty());
    }
    CHECK(threw);
  }
  try {
    entity::parse(good + "x");
  } catch (const Error& e) {
    CHECK_EQ(std::string(e.what()), "invalid ID length");
  }
}

TEST(time_point_out_of_range_is_an_error) {
  entity::Parsed p;
  p.timestamp = entity::MAX_EPOCH;
  bool threw = false;
  try {
    p.time_point();
  } catch (const Error& e) {
    threw = e.code() == Error::Code::InvalidEpoch;
  }
  CHECK(threw);
}

TEST(valid_prefix_edges) {
  CHECK(entity::is_valid_prefix("a"));
  CHECK(entity::is_valid_prefix("api_key"));
  CHECK(entity::is_valid_prefix("a1_b2_c3"));
  CHECK(entity::is_valid_prefix(std::string(32, 'a')));
  CHECK(!entity::is_valid_prefix(std::string(33, 'a')));
  CHECK(!entity::is_valid_prefix("a_"));
  static_assert(entity::is_valid_prefix("user"), "constexpr prefix check");
}

int main(int argc, char** argv) { return harness::run(argc, argv); }
