// Entity: pragmatic, friendly and efficient unique identifiers.
//
//   #include <entity/entity.hpp>
//   std::string id = entity::generate("user");   // "user_0JEZkG9znAe"
//
// Header-only, C++17, no dependencies. See CONTRIBUTING.md ("The Entity standard") in the repository root for
// the format: https://github.com/deliberatelygeneric/entity
//
// SPDX-License-Identifier: Apache-2.0
#ifndef ENTITY_ENTITY_HPP
#define ENTITY_ENTITY_HPP

#include <algorithm>
#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <random>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>

// getentropy(3): glibc >= 2.25, musl, macOS >= 10.12, the BSDs.
#if !defined(ENTITY_HAS_GETENTROPY)
#if (defined(__linux__) || defined(__APPLE__) || defined(__FreeBSD__) || defined(__OpenBSD__)) && \
    defined(__has_include)
#if __has_include(<sys/random.h>) && __has_include(<unistd.h>) && \
    (!defined(__GLIBC__) || __GLIBC__ > 2 || (__GLIBC__ == 2 && __GLIBC_MINOR__ >= 25))
#include <sys/random.h>
#include <unistd.h>
#define ENTITY_HAS_GETENTROPY 1
#endif
#endif
#endif
#ifndef ENTITY_HAS_GETENTROPY
#define ENTITY_HAS_GETENTROPY 0
#endif

// Keeps one default generator per process, even across shared libraries built
// with -fvisibility=hidden: two of them would repeat IDs under one node.
#if defined(__GNUC__) && !defined(_WIN32)
#define ENTITY_SHARED __attribute__((visibility("default")))
#else
#define ENTITY_SHARED
#endif

#define ENTITY_VERSION_MAJOR 1
#define ENTITY_VERSION_MINOR 3
#define ENTITY_VERSION_PATCH 0
#define ENTITY_VERSION_STRING "1.3.0"

namespace entity {

// --------------------------------------------------------------------------
// Constants
// --------------------------------------------------------------------------

/// Base62 alphabet in ASCII order, so string order equals numeric order.
inline constexpr std::string_view ALPHABET =
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// 2025-01-01T00:00:00Z in Unix milliseconds.
inline constexpr std::int64_t DEFAULT_EPOCH = 1735689600000;

inline constexpr int TIMESTAMP_BITS = 41;
inline constexpr int NODE_BITS = 10;
inline constexpr int SEQUENCE_BITS = 12;

inline constexpr std::int64_t MAX_TIMESTAMP = (std::int64_t{1} << TIMESTAMP_BITS) - 1;
inline constexpr int MAX_NODE = (1 << NODE_BITS) - 1;
inline constexpr int MAX_SEQUENCE = (1 << SEQUENCE_BITS) - 1;
inline constexpr std::int64_t MAX_VALUE = (std::numeric_limits<std::int64_t>::max)();

/// Largest accepted epoch: keeps `timestamp + epoch` inside int64.
inline constexpr std::int64_t MAX_EPOCH = MAX_VALUE - MAX_TIMESTAMP;

inline constexpr std::size_t BODY_LENGTH = 11;
inline constexpr std::size_t SECRET_LENGTH = 22;
inline constexpr std::size_t MAX_PREFIX_LENGTH = 32;

// --------------------------------------------------------------------------
// Errors
// --------------------------------------------------------------------------

/// Thrown for invalid input and generator failures. Never a partial result.
class Error : public std::invalid_argument {
 public:
  enum class Code {
    InvalidPrefix,     ///< prefix does not match ^[a-z][a-z0-9]*(_[a-z0-9]+)*$ (1-32 chars)
    InvalidId,         ///< malformed ID, base62 overflow, or value out of range
    InvalidNode,       ///< node outside 0-1023, or a bad ENTITY_NODE_ID
    InvalidEpoch,      ///< epoch negative or too large
    ClockBeforeEpoch,  ///< the clock reports a time before the epoch
    Exhausted,         ///< the 41-bit timestamp space is used up
  };

  Error(Code code, const std::string& message) : std::invalid_argument(message), code_(code) {}

  Code code() const noexcept { return code_; }

 private:
  Code code_;
};

// --------------------------------------------------------------------------
// Parsed
// --------------------------------------------------------------------------

/// The decoded parts of an Entity ID.
struct Parsed {
  std::string prefix;
  std::int64_t value = 0;
  std::int64_t timestamp = 0;  ///< Unix milliseconds
  int node = 0;
  int sequence = 0;
  bool secret = false;

  friend bool operator==(const Parsed& a, const Parsed& b) noexcept {
    return a.prefix == b.prefix && a.value == b.value && a.timestamp == b.timestamp &&
           a.node == b.node && a.sequence == b.sequence && a.secret == b.secret;
  }
  friend bool operator!=(const Parsed& a, const Parsed& b) noexcept { return !(a == b); }

  /// Creation time as a system_clock time point. Throws Error(InvalidEpoch) if
  /// a custom epoch puts it past the clock's range (year 2262 with libstdc++).
  std::chrono::system_clock::time_point time_point() const {
    using std::chrono::milliseconds;
    using clock = std::chrono::system_clock;
    if (timestamp > std::chrono::duration_cast<milliseconds>((clock::duration::max)()).count()) {
      throw Error(Error::Code::InvalidEpoch, "timestamp is out of range for system_clock");
    }
    return clock::time_point(std::chrono::duration_cast<clock::duration>(milliseconds(timestamp)));
  }
};

// --------------------------------------------------------------------------
// Internals
// --------------------------------------------------------------------------

namespace detail {

struct DecodeTable {
  std::int8_t digit[256];
};

constexpr DecodeTable make_decode_table() noexcept {
  DecodeTable t{};
  for (int i = 0; i < 256; ++i) t.digit[i] = -1;
  for (std::size_t i = 0; i < ALPHABET.size(); ++i) {
    t.digit[static_cast<unsigned char>(ALPHABET[i])] = static_cast<std::int8_t>(i);
  }
  return t;
}

inline constexpr DecodeTable DECODE = make_decode_table();

constexpr bool is_lower(char c) noexcept { return c >= 'a' && c <= 'z'; }
constexpr bool is_digit(char c) noexcept { return c >= '0' && c <= '9'; }

constexpr bool valid_prefix(std::string_view p) noexcept {
  const std::size_t n = p.size();
  if (n == 0 || n > MAX_PREFIX_LENGTH || !is_lower(p[0])) return false;
  bool after_underscore = false;
  for (std::size_t i = 1; i < n; ++i) {
    const char c = p[i];
    if (is_lower(c) || is_digit(c)) {
      after_underscore = false;
    } else if (c == '_' && !after_underscore) {
      after_underscore = true;
    } else {
      return false;
    }
  }
  return !after_underscore;
}

/// Writes exactly BODY_LENGTH characters. `value` must be in [0, MAX_VALUE].
inline void encode62(std::uint64_t value, char* out) noexcept {
  for (std::size_t i = BODY_LENGTH; i-- > 0;) {
    out[i] = ALPHABET[static_cast<std::size_t>(value % 62)];
    value /= 62;
  }
}

enum class Status { Ok, NoSeparator, BadPrefix, BadLength, BadChar, Overflow, BadSecret };

inline const char* status_message(Status s) noexcept {
  switch (s) {
    case Status::NoSeparator: return "missing prefix separator in ID";
    case Status::BadPrefix: return "invalid prefix in ID";
    case Status::BadLength: return "invalid ID length";
    case Status::BadChar: return "invalid character in ID";
    case Status::Overflow: return "ID value overflows 63 bits";
    case Status::BadSecret: return "invalid secret part in ID";
    case Status::Ok: break;
  }
  return "ok";
}

struct View {
  std::string_view prefix;
  std::int64_t value = 0;
  bool secret = false;
};

/// Allocation-free, exception-free parse shared by parse() and is_valid().
inline Status parse_view(std::string_view id, View& out) noexcept {
  const std::size_t sep = id.rfind('_');
  if (sep == std::string_view::npos) return Status::NoSeparator;
  const std::string_view prefix = id.substr(0, sep);
  if (!valid_prefix(prefix)) return Status::BadPrefix;
  out.prefix = prefix;
  const std::string_view body = id.substr(sep + 1);

  bool secret = false;
  if (body.size() == BODY_LENGTH + SECRET_LENGTH) {
    secret = true;
    for (std::size_t i = BODY_LENGTH; i < body.size(); ++i) {
      if (DECODE.digit[static_cast<unsigned char>(body[i])] < 0) return Status::BadSecret;
    }
  } else if (body.size() != BODY_LENGTH) {
    return Status::BadLength;
  }

  constexpr std::uint64_t max = static_cast<std::uint64_t>(MAX_VALUE);
  std::uint64_t value = 0;
  for (std::size_t i = 0; i < BODY_LENGTH; ++i) {
    const int d = DECODE.digit[static_cast<unsigned char>(body[i])];
    if (d < 0) return Status::BadChar;
    const auto digit = static_cast<std::uint64_t>(d);
    if (value > (max - digit) / 62) return Status::Overflow;
    value = value * 62 + digit;
  }

  out.value = static_cast<std::int64_t>(value);
  out.secret = secret;
  return Status::Ok;
}

inline Parsed parse(std::string_view id, std::int64_t epoch) {
  View v;
  const Status s = parse_view(id, v);
  // Never echo any of the ID: a rejected secret must not leak into logs.
  if (s != Status::Ok) throw Error(Error::Code::InvalidId, std::string(status_message(s)));
  Parsed p;
  p.prefix.assign(v.prefix.data(), v.prefix.size());
  p.value = v.value;
  p.timestamp = (v.value >> (NODE_BITS + SEQUENCE_BITS)) + epoch;
  p.node = static_cast<int>((v.value >> SEQUENCE_BITS) & MAX_NODE);
  p.sequence = static_cast<int>(v.value & MAX_SEQUENCE);
  p.secret = v.secret;
  return p;
}

inline bool is_valid(std::string_view id, std::optional<std::string_view> prefix) noexcept {
  View v;
  if (parse_view(id, v) != Status::Ok) return false;
  return !prefix || v.prefix == *prefix;
}

/// Quotes a value for an error message, as printable ASCII, so it can't forge log lines.
inline std::string quote(std::string_view value) {
  std::string out("\"");
  for (const char c : value) {
    const auto byte = static_cast<unsigned char>(c);
    out += byte < 0x20 || byte >= 0x7F ? '?' : c;
  }
  return out += '"';
}

inline void check_prefix(std::string_view prefix) {
  if (!valid_prefix(prefix)) {
    throw Error(Error::Code::InvalidPrefix, "invalid prefix: " + quote(prefix));
  }
}

/// Builds "prefix_" + body (+ `extra` uninitialised characters for the caller to fill).
inline std::string build(std::string_view prefix, std::int64_t value, std::size_t extra = 0) {
  char body[BODY_LENGTH];
  encode62(static_cast<std::uint64_t>(value), body);
  std::string out;
  out.reserve(prefix.size() + 1 + BODY_LENGTH + extra);
  out.append(prefix.data(), prefix.size());
  out.push_back('_');
  out.append(body, BODY_LENGTH);
  return out;
}

// Cryptographically secure randomness. Secrets use getentropy(3) where
// available (Linux: the getrandom(2) kernel CSPRNG). Everywhere else
// std::random_device is used, one instance per thread. With
// libstdc++ on POSIX we explicitly request "/dev/urandom" (the same kernel
// CSPRNG) instead of the implementation-defined default. libc++ uses
// /dev/urandom (Linux) or arc4random (Apple/BSD); MSVC uses rand_s
// (RtlGenRandom). Define ENTITY_HAS_GETENTROPY=0 to force std::random_device.
inline std::random_device& random_source() {
#if defined(__GLIBCXX__) && !defined(_WIN32)
  thread_local std::random_device rd("/dev/urandom");
#else
  thread_local std::random_device rd;
#endif
  return rd;
}

static_assert(std::numeric_limits<std::random_device::result_type>::digits >= 32,
              "random_device must yield at least 32 bits");

/// Fills `buf` with `n` (<= 256) cryptographically secure random bytes.
inline void random_bytes(unsigned char* buf, std::size_t n) {
#if ENTITY_HAS_GETENTROPY
  // One syscall per batch (getrandom(2) on Linux) instead of one per 4 bytes.
  if (::getentropy(buf, n) == 0) return;
#endif
  std::random_device& rd = random_source();
  for (std::size_t i = 0; i < n; i += 4) {
    const auto word = static_cast<std::uint32_t>(rd());
    for (std::size_t k = 0; k < 4 && i + k < n; ++k) {
      buf[i + k] = static_cast<unsigned char>(word >> (8 * k));
    }
  }
}

/// Fills `n` uniformly random base62 characters (rejection sampling, no modulo bias).
inline void random62(char* out, std::size_t n) {
  unsigned char buf[64];
  std::size_t i = 0;
  while (i < n) {
    // 248/256 of bytes are accepted, so n + n/8 + 4 bytes almost always suffice.
    const std::size_t want = (std::min)(sizeof(buf), (n - i) + (n - i) / 8 + 4);
    random_bytes(buf, want);
    for (std::size_t k = 0; k < want && i < n; ++k) {
      if (buf[k] < 248) out[i++] = ALPHABET[buf[k] % 62];  // 248 = 62 * 4
    }
  }
}

/// 16 bits from the secure random source.
inline std::uint32_t random_bits() {
  unsigned char buf[2];
  random_bytes(buf, sizeof(buf));
  return static_cast<std::uint32_t>(buf[0]) << 8 | buf[1];
}

inline int random_node() { return static_cast<int>(random_bits() & static_cast<std::uint32_t>(MAX_NODE)); }

/// The last timestamp and sequence issued for one node.
struct Counter {
  std::mutex mutex;
  std::int64_t last = -1;
  int sequence = 0;
};

/// The counter for a node and epoch. Generators that share a node share its counter as well, so
/// they never repeat each other's IDs. The counters are never freed: a generator created later,
/// or used while the program exits, must carry on from where the last one stopped.
ENTITY_SHARED inline std::shared_ptr<Counter> shared_counter(int node, std::int64_t epoch) {
  static auto& mutex = *new std::mutex;
  static auto& counters = *new std::map<std::pair<int, std::int64_t>, std::shared_ptr<Counter>>;
  std::lock_guard<std::mutex> lock(mutex);
  std::shared_ptr<Counter>& counter = counters[{node, epoch}];
  if (!counter) counter = std::make_shared<Counter>();
  return counter;
}

/// Reads ENTITY_NODE_ID. Unset or empty: nullopt. Otherwise 1-4 ASCII digits <= 1023, or throws.
inline std::optional<int> node_from_env() {
#if defined(_MSC_VER)
#pragma warning(push)
#pragma warning(disable : 4996)
#endif
  const char* raw = std::getenv("ENTITY_NODE_ID");
#if defined(_MSC_VER)
#pragma warning(pop)
#endif
  if (raw == nullptr || *raw == '\0') return std::nullopt;
  const std::string_view s(raw);
  int value = 0;
  bool ok = s.size() <= 4;
  for (std::size_t i = 0; ok && i < s.size(); ++i) {
    if (!is_digit(s[i])) ok = false;
    else value = value * 10 + (s[i] - '0');
  }
  if (!ok || value > MAX_NODE) {
    throw Error(Error::Code::InvalidNode, "ENTITY_NODE_ID must be an integer 0-1023, got " + quote(s));
  }
  return value;
}

inline std::int64_t system_clock_ms() {
  using namespace std::chrono;
  return duration_cast<milliseconds>(system_clock::now().time_since_epoch()).count();
}

inline std::int64_t first_id_at(std::int64_t unix_ms, std::int64_t epoch) {
  if (unix_ms < epoch || unix_ms - epoch > MAX_TIMESTAMP) {  // epoch >= 0, so no overflow
    throw Error(Error::Code::InvalidId, "time out of range for this epoch: " + std::to_string(unix_ms));
  }
  return (unix_ms - epoch) << (NODE_BITS + SEQUENCE_BITS);
}

inline std::int64_t to_unix_ms(std::chrono::system_clock::time_point when) {
  return std::chrono::floor<std::chrono::milliseconds>(when.time_since_epoch()).count();
}

}  // namespace detail

// --------------------------------------------------------------------------
// Free helpers that need no generator
// --------------------------------------------------------------------------

/// True if `prefix` is a valid Entity prefix.
constexpr bool is_valid_prefix(std::string_view prefix) noexcept { return detail::valid_prefix(prefix); }

/// Render a stored 63-bit integer as an ID string, e.g. encode("user", 42).
inline std::string encode(std::string_view prefix, std::int64_t value) {
  detail::check_prefix(prefix);
  if (value < 0) {
    throw Error(Error::Code::InvalidId, "value out of range: " + std::to_string(value));
  }
  return detail::build(prefix, value);
}

/// The integer inside an ID of the type `prefix`: the inverse of encode(). Use it for
/// an ID you were sent. Another type, a malformed ID and a secret ID are all
/// Error(InvalidId), so each integer has exactly one accepted text. Throws
/// Error(InvalidPrefix) only if the `prefix` argument itself is not a valid prefix.
inline std::int64_t decode(std::string_view prefix, std::string_view id) {
  if (!detail::valid_prefix(prefix)) {
    // Not echoed: with the arguments swapped, this is the ID.
    throw Error(Error::Code::InvalidPrefix, "invalid prefix, expected decode(prefix, id)");
  }
  detail::View v;
  const detail::Status s = detail::parse_view(id, v);
  if (s != detail::Status::Ok) throw Error(Error::Code::InvalidId, detail::status_message(s));
  if (v.prefix != prefix) throw Error(Error::Code::InvalidId, "ID has a different prefix");
  if (v.secret) throw Error(Error::Code::InvalidId, "expected a normal ID, got a secret ID");
  return v.value;
}

/// The smallest raw integer an ID created at `unix_ms` could have, for querying a
/// time range on the primary key: id >= first_id_at(start) AND id < first_id_at(end).
/// Throws Error(InvalidId) for a time the default epoch can't represent.
inline std::int64_t first_id_at(std::int64_t unix_ms) { return detail::first_id_at(unix_ms, DEFAULT_EPOCH); }

/// As above, for a system_clock time point (floored to the millisecond).
inline std::int64_t first_id_at(std::chrono::system_clock::time_point when) {
  return first_id_at(detail::to_unix_ms(when));
}

/// Decode an ID using the default epoch. Throws Error(InvalidId) if malformed.
inline Parsed parse(std::string_view id) { return detail::parse(id, DEFAULT_EPOCH); }

/// Whether `id` is well-formed (and carries `prefix`, if given). Never throws.
inline bool is_valid(std::string_view id, std::optional<std::string_view> prefix = std::nullopt) noexcept {
  return detail::is_valid(id, prefix);
}

// --------------------------------------------------------------------------
// Generator
// --------------------------------------------------------------------------

/// A thread-safe Entity ID generator. Never blocks: on sequence overflow (or a
/// clock that moves backwards) it borrows the next millisecond. Each new
/// millisecond starts its sequence at a random value (0-4095), so generators
/// that share a node rarely collide; a borrowed millisecond starts at 0.
class Generator {
 public:
  struct Options {
    /// 0-1023. Defaults to $ENTITY_NODE_ID, else a random value.
    std::optional<int> node;
    /// Custom epoch in Unix milliseconds (0 to MAX_EPOCH).
    std::int64_t epoch = DEFAULT_EPOCH;
    /// Returns the current Unix time in milliseconds. Defaults to system_clock.
    std::function<std::int64_t()> clock;
    /// Where the sequence starts in each new millisecond; only the low 12 bits
    /// are used. Defaults to random bytes from the OS. Mainly for tests.
    std::function<std::uint32_t()> sequence_start;
  };

  Generator() : Generator(Options{}) {}

  explicit Generator(Options options)
      : epoch_(options.epoch), clock_(std::move(options.clock)), start_(std::move(options.sequence_start)) {
    std::optional<int> node = options.node;
    if (!node) node = detail::node_from_env();
    if (!node) node = detail::random_node();
    if (*node < 0 || *node > MAX_NODE) {
      throw Error(Error::Code::InvalidNode,
                  "node must be an integer 0-1023, got " + std::to_string(*node));
    }
    if (epoch_ < 0 || epoch_ > MAX_EPOCH) {
      throw Error(Error::Code::InvalidEpoch,
                  "epoch must be between 0 and " + std::to_string(MAX_EPOCH) + ", got " +
                      std::to_string(epoch_));
    }
    node_ = *node;
    node_bits_ = static_cast<std::int64_t>(node_) << SEQUENCE_BITS;
    // With its own clock or start, a generator keeps to itself, so tests stay predictable.
    counter_ = clock_ || start_ ? std::make_shared<detail::Counter>() : detail::shared_counter(node_, epoch_);
  }

  Generator(const Generator&) = delete;
  Generator& operator=(const Generator&) = delete;

  /// The next raw 63-bit integer (ideal for a BIGINT primary key).
  std::int64_t next_id() {
    std::lock_guard<std::mutex> lock(counter_->mutex);
    const std::int64_t ms = clock_ ? clock_() : detail::system_clock_ms();
    if (ms < epoch_) throw Error(Error::Code::ClockBeforeEpoch, "clock is before the epoch");
    const std::int64_t now = ms - epoch_;

    std::int64_t ts = counter_->last;
    int seq = counter_->sequence + 1;
    if (now > ts) {
      ts = now;
      // Called exactly once per new millisecond, and never otherwise. Random bytes are read each
      // time: copies of one process would all repeat the output of a generator kept in memory.
      const std::uint32_t start = start_ ? start_() : detail::random_bits();
      seq = static_cast<int>(start & static_cast<std::uint32_t>(MAX_SEQUENCE));
    } else if (seq > MAX_SEQUENCE) {
      ++ts;
      seq = 0;
    }
    // Checked before committing, so a failed call leaves the state untouched.
    if (ts > MAX_TIMESTAMP) {
      throw Error(Error::Code::Exhausted, "timestamp space exhausted for this epoch");
    }
    counter_->last = ts;
    counter_->sequence = seq;
    return (ts << (NODE_BITS + SEQUENCE_BITS)) | node_bits_ | seq;
  }

  /// A new ID such as "user_0JEZkG9znAe".
  std::string generate(std::string_view prefix) {
    detail::check_prefix(prefix);
    return detail::build(prefix, next_id());
  }

  /// A new ID with 22 extra random characters (~131 bits), for API keys and tokens.
  std::string secret(std::string_view prefix) {
    detail::check_prefix(prefix);
    std::string out = detail::build(prefix, next_id(), SECRET_LENGTH);
    char tail[SECRET_LENGTH];
    detail::random62(tail, SECRET_LENGTH);
    out.append(tail, SECRET_LENGTH);
    return out;
  }

  /// Decode an ID using this generator's epoch. Throws Error(InvalidId) if malformed.
  Parsed parse(std::string_view id) const { return detail::parse(id, epoch_); }

  /// Whether `id` is well-formed (and carries `prefix`, if given). Never throws.
  bool is_valid(std::string_view id, std::optional<std::string_view> prefix = std::nullopt) const noexcept {
    return detail::is_valid(id, prefix);
  }

  /// Like entity::first_id_at, using this generator's epoch.
  std::int64_t first_id_at(std::int64_t unix_ms) const { return detail::first_id_at(unix_ms, epoch_); }
  std::int64_t first_id_at(std::chrono::system_clock::time_point when) const {
    return first_id_at(detail::to_unix_ms(when));
  }

  int node() const noexcept { return node_; }
  std::int64_t epoch() const noexcept { return epoch_; }

 private:
  int node_ = 0;
  std::int64_t node_bits_ = 0;
  std::int64_t epoch_;
  std::function<std::int64_t()> clock_;
  std::function<std::uint32_t()> start_;
  std::shared_ptr<detail::Counter> counter_;
};

// --------------------------------------------------------------------------
// Default generator helpers
// --------------------------------------------------------------------------

/// The lazily created process-wide generator (default epoch, node from
/// $ENTITY_NODE_ID or random). Throws Error(InvalidNode) on a bad
/// ENTITY_NODE_ID; construction is retried on the next call.
ENTITY_SHARED inline Generator& default_generator() {
  static Generator instance;
  return instance;
}

/// A new ID from the default generator.
inline std::string generate(std::string_view prefix) { return default_generator().generate(prefix); }

/// A new secret ID from the default generator.
inline std::string secret(std::string_view prefix) { return default_generator().secret(prefix); }

/// A new raw integer from the default generator.
inline std::int64_t next_id() { return default_generator().next_id(); }

}  // namespace entity

#endif  // ENTITY_ENTITY_HPP
