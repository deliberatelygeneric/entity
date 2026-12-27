//! # Entity
//!
//! A pragmatic, friendly and efficient unique identifier.
//!
//! ```text
//! user_0JEZkG9znAe
//! └──┘ └─────────┘
//! prefix   body (11 base62 characters)
//! ```
//!
//! An Entity ID is a readable prefix followed by an 11 character base62 body
//! that encodes a 63-bit integer:
//!
//! ```text
//!  bit 63   62 ........ 22   21 ..... 12   11 ...... 0
//!  ┌───┬──────────────────┬──────────────┬─────────────┐
//!  │ 0 │ timestamp (41)   │  node (10)   │ sequence (12)│
//!  └───┴──────────────────┴──────────────┴─────────────┘
//! ```
//!
//! * **Typed**: the prefix tells you what an ID refers to (`user_`, `org_`, `api_key_`).
//! * **Sortable**: IDs with the same prefix sort by creation time, as strings *and* as integers.
//! * **Database friendly**: the raw value fits a signed 64-bit integer (`BIGINT`).
//! * **Fast and non-blocking**: generation never sleeps and is lock-free.
//! * **Secrets**: [`secret`] appends 22 random characters (~131 bits) for API keys and tokens.
//!
//! ## Quick start
//!
//! ```
//! let id = entityid::generate("user")?;
//! assert!(id.starts_with("user_"));
//! assert_eq!(id.len(), "user_".len() + 11);
//!
//! let parsed = entityid::parse(&id)?;
//! assert_eq!(parsed.prefix, "user");
//! assert!(!parsed.secret);
//!
//! assert!(entityid::is_valid(&id, Some("user")));
//! assert!(!entityid::is_valid(&id, Some("org")));
//! # Ok::<(), entityid::Error>(())
//! ```
//!
//! ## Raw integers for primary keys
//!
//! Store the integer and render it with a prefix when it leaves your system:
//!
//! ```
//! let value: i64 = entityid::next_id()?;
//! let id = entityid::encode("order", value)?;
//! assert_eq!(entityid::parse(&id)?.value, value);
//! # Ok::<(), entityid::Error>(())
//! ```
//!
//! ## Your own generator
//!
//! The free functions use a lazily created default generator. For a fixed
//! node ID, a custom epoch, a test clock or a scripted sequence start, build
//! an [`Entity`]:
//!
//! ```
//! use entityid::Entity;
//!
//! let ids = Entity::builder().node(5).build()?;
//! let id = ids.generate("invoice")?;
//! assert_eq!(ids.parse(&id)?.node, 5);
//! # Ok::<(), entityid::Error>(())
//! ```
//!
//! ## Node selection
//!
//! In order of precedence: an explicit [`EntityBuilder::node`], the
//! `ENTITY_NODE_ID` environment variable (an invalid value is an error), or a
//! cryptographically random node chosen once per generator.
//!
//! ## Random sequence start
//!
//! Each time the clock moves on to a new millisecond, the 12-bit sequence
//! starts at a random value (0-4095) instead of 0. Two generators that share
//! a node number then collide only if they also draw the same start in the
//! same millisecond (about 1 in 4,096), and outsiders cannot read how many
//! IDs were made in each millisecond. When a millisecond's sequence
//! overflows, the borrowed next millisecond starts at 0, so peak throughput
//! stays at 4,096 IDs per millisecond. Use [`EntityBuilder::sequence_start`]
//! to make the start deterministic in tests.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The base62 alphabet, in ASCII order so string order equals numeric order.
pub const ALPHABET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// The default epoch: `2025-01-01T00:00:00Z` in Unix milliseconds.
pub const DEFAULT_EPOCH: i64 = 1_735_689_600_000;

/// The largest value an ID can hold (`2^63 - 1`).
pub const MAX_VALUE: i64 = i64::MAX;

/// The largest node ID (`1023`).
pub const MAX_NODE: u16 = (1 << NODE_BITS) - 1;

/// The largest sequence number within one millisecond (`4095`).
pub const MAX_SEQUENCE: u16 = (1 << SEQUENCE_BITS) - 1;

/// The largest timestamp offset from the epoch, in milliseconds (`2^41 - 1`).
pub const MAX_TIMESTAMP: i64 = (1 << TIMESTAMP_BITS) - 1;

/// Length of the standard body.
pub const BODY_LENGTH: usize = 11;

/// Length of the random part of a secret ID.
pub const SECRET_LENGTH: usize = 22;

/// Maximum prefix length.
pub const MAX_PREFIX_LENGTH: usize = 32;

/// The largest accepted epoch: keeps `epoch + timestamp` inside an `i64`.
const MAX_EPOCH: i64 = MAX_VALUE - MAX_TIMESTAMP;

const TIMESTAMP_BITS: u32 = 41;
const NODE_BITS: u32 = 10;
const SEQUENCE_BITS: u32 = 12;
const ALPHA: &[u8; 62] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const INVALID: u8 = 0xFF;
const ENV_NODE: &str = "ENTITY_NODE_ID";

/// Reverse lookup table: byte -> base62 digit, or [`INVALID`].
const INDEX: [u8; 256] = {
    let mut table = [INVALID; 256];
    let mut i = 0;
    while i < 62 {
        table[ALPHA[i] as usize] = i as u8;
        i += 1;
    }
    table
};

// ------------------------------------------------------------------------- //
// Errors
// ------------------------------------------------------------------------- //

/// Everything that can go wrong in Entity.
///
/// Errors never contain the full ID, so a rejected secret is not leaked into
/// logs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The prefix is empty, too long, or not `[a-z][a-z0-9]*(_[a-z0-9]+)*`.
    /// Holds the prefix given to `generate`, `secret` or [`encode`]. From
    /// [`parse`] it holds `"<redacted>"`, because the text before the last
    /// underscore of a malformed ID can contain a secret. So it does from
    /// [`decode`], because with the arguments swapped the prefix is the ID.
    InvalidPrefix(String),
    /// The string is not a well-formed Entity ID. Holds the reason.
    InvalidId(&'static str),
    /// [`encode`] was given a negative value, or [`first_id_at`] a time its
    /// epoch can't represent. Holds that input.
    InvalidValue(i64),
    /// The node ID is outside `0..=1023` (from the builder or `ENTITY_NODE_ID`).
    InvalidNode(String),
    /// The epoch is negative or above `2^63 - 2^41`.
    InvalidEpoch(i64),
    /// The clock reports a time before the generator's epoch.
    ClockBeforeEpoch,
    /// The 41-bit timestamp space for this epoch has run out.
    Exhausted,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidPrefix(p) => write!(
                f,
                "invalid prefix {p:?}: expected 1-{MAX_PREFIX_LENGTH} characters matching [a-z][a-z0-9]*(_[a-z0-9]+)*"
            ),
            Error::InvalidId(reason) => write!(f, "invalid ID: {reason}"),
            Error::InvalidValue(v) => write!(f, "value out of range: {v}"),
            Error::InvalidNode(n) => write!(f, "node must be an integer 0-{MAX_NODE}, got {n:?}"),
            Error::InvalidEpoch(e) => write!(f, "epoch must be 0-{MAX_EPOCH}, got {e}"),
            Error::ClockBeforeEpoch => f.write_str("clock is before the epoch"),
            Error::Exhausted => f.write_str("timestamp space exhausted for this epoch"),
        }
    }
}

impl std::error::Error for Error {}

// ------------------------------------------------------------------------- //
// Parsed
// ------------------------------------------------------------------------- //

/// The decoded parts of an Entity ID.
///
/// ```
/// let p = entityid::parse("org_09lnvBHUweI")?;
/// assert_eq!(p.prefix, "org");
/// assert_eq!(p.value, 132271570944028714);
/// assert_eq!(p.timestamp, 1767225600000); // 2026-01-01T00:00:00Z
/// assert_eq!(p.node, 7);
/// assert_eq!(p.sequence, 42);
/// assert!(!p.secret);
/// # Ok::<(), entityid::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Parsed {
    /// The prefix, e.g. `"user"` or `"api_key"`.
    pub prefix: String,
    /// The raw 63-bit integer.
    pub value: i64,
    /// Creation time in Unix milliseconds.
    pub timestamp: i64,
    /// The node that generated the ID (`0..=1023`).
    pub node: u16,
    /// The sequence number within its millisecond (`0..=4095`).
    pub sequence: u16,
    /// Whether the ID carries a 22 character random secret.
    pub secret: bool,
}

impl Parsed {
    /// The creation time as a [`SystemTime`].
    ///
    /// ```
    /// use std::time::{Duration, UNIX_EPOCH};
    /// let p = entityid::parse("user_00000000000")?;
    /// assert_eq!(p.system_time(), UNIX_EPOCH + Duration::from_millis(1735689600000));
    /// # Ok::<(), entityid::Error>(())
    /// ```
    pub fn system_time(&self) -> SystemTime {
        // Timestamps are never negative: epochs are non-negative.
        UNIX_EPOCH + Duration::from_millis(self.timestamp.max(0) as u64)
    }
}

// ------------------------------------------------------------------------- //
// Encoding helpers
// ------------------------------------------------------------------------- //

/// Hand-written check for `^[a-z][a-z0-9]*(_[a-z0-9]+)*$` with length 1-32.
#[inline]
fn valid_prefix(p: &[u8]) -> bool {
    if p.is_empty() || p.len() > MAX_PREFIX_LENGTH || !p[0].is_ascii_lowercase() {
        return false;
    }
    let mut after_underscore = false;
    for &b in &p[1..] {
        match b {
            b'a'..=b'z' | b'0'..=b'9' => after_underscore = false,
            b'_' if !after_underscore => after_underscore = true,
            _ => return false,
        }
    }
    !after_underscore
}

#[inline]
fn check_prefix(prefix: &str) -> Result<(), Error> {
    if valid_prefix(prefix.as_bytes()) {
        Ok(())
    } else {
        Err(Error::InvalidPrefix(prefix.to_owned()))
    }
}

#[inline]
fn encode62(mut value: u64) -> [u8; BODY_LENGTH] {
    let mut buf = [b'0'; BODY_LENGTH];
    let mut i = BODY_LENGTH;
    while value != 0 {
        i -= 1;
        buf[i] = ALPHA[(value % 62) as usize];
        value /= 62;
    }
    buf
}

#[inline]
fn decode62(body: &[u8]) -> Result<i64, Error> {
    let mut value: u64 = 0;
    for &b in body {
        let digit = INDEX[b as usize];
        if digit == INVALID {
            return Err(Error::InvalidId("character outside the base62 alphabet"));
        }
        value = value
            .checked_mul(62)
            .and_then(|v| v.checked_add(u64::from(digit)))
            .ok_or(Error::InvalidId("value overflows 63 bits"))?;
    }
    i64::try_from(value).map_err(|_| Error::InvalidId("value overflows 63 bits"))
}

/// Fill `out` with uniformly random base62 characters from the OS CSPRNG,
/// using rejection sampling (bytes >= 248 = 62 * 4 are discarded).
fn random62(out: &mut [u8; SECRET_LENGTH]) {
    let mut filled = 0;
    let mut bytes = [0u8; SECRET_LENGTH + 10];
    while filled < SECRET_LENGTH {
        fill_random(&mut bytes);
        for &b in &bytes {
            if b < 248 {
                out[filled] = ALPHA[(b % 62) as usize];
                filled += 1;
                if filled == SECRET_LENGTH {
                    break;
                }
            }
        }
    }
}

fn fill_random(buf: &mut [u8]) {
    // The OS random source failing is unrecoverable; refuse to produce weak IDs.
    getrandom::fill(buf).expect("entityid: the operating system's secure random source failed");
}

fn build_id(prefix: &str, value: i64, secret: Option<&[u8; SECRET_LENGTH]>) -> String {
    let body = encode62(value as u64);
    let extra = if secret.is_some() { SECRET_LENGTH } else { 0 };
    let mut s = String::with_capacity(prefix.len() + 1 + BODY_LENGTH + extra);
    s.push_str(prefix);
    s.push('_');
    for &b in &body {
        s.push(char::from(b));
    }
    if let Some(secret) = secret {
        for &b in secret {
            s.push(char::from(b));
        }
    }
    s
}

/// Checks an ID and returns its prefix, value and whether it is a secret.
fn decode_parts(id: &str) -> Result<(&str, i64, bool), Error> {
    let bytes = id.as_bytes();
    let sep = bytes
        .iter()
        .rposition(|&b| b == b'_')
        .ok_or(Error::InvalidId("missing prefix separator"))?;
    let (prefix, body) = (&id[..sep], &bytes[sep + 1..]);
    if !valid_prefix(prefix.as_bytes()) {
        // Not echoed: with stray text after a secret ID, this holds the secret.
        return Err(Error::InvalidPrefix("<redacted>".to_owned()));
    }
    let secret = match body.len() {
        BODY_LENGTH => false,
        n if n == BODY_LENGTH + SECRET_LENGTH => {
            if body[BODY_LENGTH..]
                .iter()
                .any(|&b| INDEX[b as usize] == INVALID)
            {
                return Err(Error::InvalidId(
                    "character outside the base62 alphabet in secret",
                ));
            }
            true
        }
        _ => return Err(Error::InvalidId("body must be 11 or 33 characters")),
    };
    Ok((prefix, decode62(&body[..BODY_LENGTH])?, secret))
}

fn parse_with_epoch(id: &str, epoch: i64) -> Result<Parsed, Error> {
    let (prefix, value, secret) = decode_parts(id)?;
    Ok(Parsed {
        prefix: prefix.to_owned(),
        value,
        timestamp: (value >> (NODE_BITS + SEQUENCE_BITS)) + epoch,
        node: ((value >> SEQUENCE_BITS) & i64::from(MAX_NODE)) as u16,
        sequence: (value & i64::from(MAX_SEQUENCE)) as u16,
        secret,
    })
}

fn node_from_env() -> Result<Option<u16>, Error> {
    let raw = match std::env::var_os(ENV_NODE) {
        None => return Ok(None),
        Some(raw) if raw.is_empty() => return Ok(None),
        Some(raw) => raw,
    };
    let invalid = || Error::InvalidNode(raw.to_string_lossy().into_owned());
    let s = raw.to_str().ok_or_else(invalid)?;
    if s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    match s.parse::<u16>() {
        Ok(n) if n <= MAX_NODE => Ok(Some(n)),
        _ => Err(invalid()),
    }
}

fn random_node() -> u16 {
    let mut b = [0u8; 2];
    fill_random(&mut b);
    // 1024 is a power of two, so masking is unbiased.
    u16::from_le_bytes(b) & MAX_NODE
}

/// Whole milliseconds without the 128-bit division of `Duration::as_millis`.
#[inline]
fn millis(d: Duration) -> i64 {
    (d.as_secs() as i64)
        .saturating_mul(1000)
        .saturating_add(i64::from(d.subsec_millis()))
}

fn system_clock() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => millis(d),
        Err(e) => -millis(e.duration()),
    }
}

/// Render a stored 63-bit integer as an Entity ID string.
///
/// ```
/// assert_eq!(entityid::encode("user", 4194304)?, "user_0000000Hb84");
/// assert!(entityid::encode("user", -1).is_err());
/// assert!(entityid::encode("User", 1).is_err());
/// # Ok::<(), entityid::Error>(())
/// ```
pub fn encode(prefix: &str, value: i64) -> Result<String, Error> {
    check_prefix(prefix)?;
    if value < 0 {
        return Err(Error::InvalidValue(value));
    }
    Ok(build_id(prefix, value, None))
}

/// The integer inside an ID of the type `prefix`: the inverse of [`encode`].
///
/// Use it for an ID you were sent. Another type, a malformed ID and a secret
/// ID are all errors, so each integer has exactly one accepted text.
///
/// ```
/// assert_eq!(entityid::decode("user", "user_0000000Hb84")?, 4194304);
/// assert!(entityid::decode("user", "order_0000000Hb84").is_err());
/// # Ok::<(), entityid::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::InvalidId`] for anything wrong with the ID, and
/// [`Error::InvalidPrefix`] if the `prefix` argument is not a valid prefix.
pub fn decode(prefix: &str, id: &str) -> Result<i64, Error> {
    if !valid_prefix(prefix.as_bytes()) {
        // Not echoed: with the arguments swapped, this is the ID.
        return Err(Error::InvalidPrefix("<redacted>".to_owned()));
    }
    match decode_parts(id) {
        Ok((found, _, _)) if found != prefix => Err(Error::InvalidId("different prefix")),
        Ok((_, _, true)) => Err(Error::InvalidId("expected a normal ID, got a secret ID")),
        Ok((_, value, false)) => Ok(value),
        Err(Error::InvalidPrefix(_)) => Err(Error::InvalidId("invalid prefix")),
        Err(error) => Err(error),
    }
}

fn first_id_with_epoch(unix_ms: i64, epoch: i64) -> Result<i64, Error> {
    match unix_ms.checked_sub(epoch) {
        Some(ts) if (0..=MAX_TIMESTAMP).contains(&ts) => Ok(ts << (NODE_BITS + SEQUENCE_BITS)),
        _ => Err(Error::InvalidValue(unix_ms)),
    }
}

/// The smallest raw integer an ID created at `unix_ms` could have.
///
/// Use it to query a time range on the primary key:
/// `id >= first_id_at(start) AND id < first_id_at(end)`.
///
/// ```
/// // Everything created in 2026 or later.
/// assert_eq!(entityid::first_id_at(1767225600000)?, 132271570944000000);
/// # Ok::<(), entityid::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::InvalidValue`] for a time the default epoch can't represent.
pub fn first_id_at(unix_ms: i64) -> Result<i64, Error> {
    first_id_with_epoch(unix_ms, DEFAULT_EPOCH)
}

// ------------------------------------------------------------------------- //
// Generator
// ------------------------------------------------------------------------- //

type Clock = Box<dyn Fn() -> i64 + Send + Sync>;
type StartFn = Box<dyn Fn() -> u32 + Send + Sync>;

/// Where the sequence starts in each new millisecond.
enum SequenceStart {
    /// Read from the OS each time. Processes restored from one memory snapshot
    /// would all repeat the output of a generator kept in memory.
    Random,
    /// A user-supplied source (mainly for tests).
    Custom(StartFn),
}

impl SequenceStart {
    #[inline]
    fn draw(&self) -> i64 {
        let start = match self {
            SequenceStart::Random => {
                let mut bytes = [0u8; 4];
                fill_random(&mut bytes);
                u32::from_le_bytes(bytes)
            }
            SequenceStart::Custom(f) => f(),
        };
        i64::from(start & u32::from(MAX_SEQUENCE))
    }
}

/// `(last_timestamp << 12) | sequence` of the last ID issued for one node, or `-1`.
type Counter = Arc<AtomicI64>;

fn new_counter() -> Counter {
    Arc::new(AtomicI64::new(-1))
}

/// The counter for a node and epoch. Generators that share a node share its
/// counter as well, so they never repeat each other's IDs. Entries stay for
/// good: a generator created later must carry on from where the last one stopped.
fn shared_counter(node: u16, epoch: i64) -> Counter {
    static COUNTERS: Mutex<BTreeMap<(u16, i64), Counter>> = Mutex::new(BTreeMap::new());
    let mut counters = COUNTERS.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(counters.entry((node, epoch)).or_insert_with(new_counter))
}

/// A thread-safe, lock-free Entity ID generator.
///
/// `Entity` is `Send + Sync`; share one per process (for example in an
/// `Arc` or a `static`).
///
/// ```
/// use entityid::{Entity, DEFAULT_EPOCH};
///
/// // A deterministic generator for tests: fixed clock, sequence starts at 0.
/// let ids = Entity::builder()
///     .node(1)
///     .clock(|| DEFAULT_EPOCH + 1)
///     .sequence_start(|| 0)
///     .build()?;
/// assert_eq!(ids.next_id()?, 4198400);
/// assert_eq!(ids.next_id()?, 4198401);
/// assert_eq!(ids.generate("acct")?, "acct_0000000HcCA");
/// # Ok::<(), entityid::Error>(())
/// ```
pub struct Entity {
    node: u16,
    epoch: i64,
    clock: Option<Clock>,
    start: SequenceStart,
    state: Counter,
}

impl fmt::Debug for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entity")
            .field("node", &self.node)
            .field("epoch", &self.epoch)
            .finish_non_exhaustive()
    }
}

/// Configures and builds an [`Entity`]. Created by [`Entity::builder`].
#[must_use]
pub struct EntityBuilder {
    node: Option<u16>,
    epoch: i64,
    clock: Option<Clock>,
    start: Option<StartFn>,
}

impl fmt::Debug for EntityBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntityBuilder")
            .field("node", &self.node)
            .field("epoch", &self.epoch)
            .field("clock", &self.clock.as_ref().map(|_| "custom"))
            .field("sequence_start", &self.start.as_ref().map(|_| "custom"))
            .finish()
    }
}

impl Default for EntityBuilder {
    fn default() -> Self {
        EntityBuilder {
            node: None,
            epoch: DEFAULT_EPOCH,
            clock: None,
            start: None,
        }
    }
}

impl EntityBuilder {
    /// Set the node ID (`0..=1023`). Overrides `ENTITY_NODE_ID`.
    pub fn node(mut self, node: u16) -> Self {
        self.node = Some(node);
        self
    }

    /// Set a custom epoch in Unix milliseconds (default [`DEFAULT_EPOCH`]).
    pub fn epoch(mut self, epoch_ms: i64) -> Self {
        self.epoch = epoch_ms;
        self
    }

    /// Use a custom clock returning the current Unix time in milliseconds.
    pub fn clock<F>(mut self, clock: F) -> Self
    where
        F: Fn() -> i64 + Send + Sync + 'static,
    {
        self.clock = Some(Box::new(clock));
        self
    }

    /// Use a custom source for where the sequence starts in each new
    /// millisecond. Only the low 12 bits are used.
    ///
    /// It is called exactly once each time the clock moves on to a new
    /// millisecond, and never otherwise. The default is random bytes from the
    /// OS. This is mainly useful in tests, to make IDs reproducible.
    ///
    /// Under heavy contention from several threads, a drawn start can be
    /// discarded when another thread wins the race to the new millisecond.
    ///
    /// ```
    /// use entityid::{Entity, DEFAULT_EPOCH};
    ///
    /// let ids = Entity::builder()
    ///     .node(0)
    ///     .clock(|| DEFAULT_EPOCH)
    ///     .sequence_start(|| 4100) // 4100 & 4095 == 4
    ///     .build()?;
    /// assert_eq!(ids.next_id()?, 4);
    /// assert_eq!(ids.next_id()?, 5);
    /// # Ok::<(), entityid::Error>(())
    /// ```
    pub fn sequence_start<F>(mut self, start: F) -> Self
    where
        F: Fn() -> u32 + Send + Sync + 'static,
    {
        self.start = Some(Box::new(start));
        self
    }

    /// Validate the options and build the generator.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidNode`] for a node above 1023 or an invalid
    /// `ENTITY_NODE_ID`, and [`Error::InvalidEpoch`] for an epoch that is
    /// negative or above `2^63 - 2^41`.
    pub fn build(self) -> Result<Entity, Error> {
        let node = match self.node {
            Some(n) => n,
            None => match node_from_env()? {
                Some(n) => n,
                None => random_node(),
            },
        };
        if node > MAX_NODE {
            return Err(Error::InvalidNode(node.to_string()));
        }
        if !(0..=MAX_EPOCH).contains(&self.epoch) {
            return Err(Error::InvalidEpoch(self.epoch));
        }
        // With its own clock or start, a generator keeps to itself, so tests stay predictable.
        let state = if self.clock.is_none() && self.start.is_none() {
            shared_counter(node, self.epoch)
        } else {
            new_counter()
        };
        Ok(Entity {
            node,
            epoch: self.epoch,
            clock: self.clock,
            start: match self.start {
                Some(f) => SequenceStart::Custom(f),
                None => SequenceStart::Random,
            },
            state,
        })
    }
}

impl Entity {
    /// A generator with the default epoch and a node from `ENTITY_NODE_ID`
    /// or, if unset, chosen at random.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidNode`] if `ENTITY_NODE_ID` is set but not `0..=1023`.
    pub fn new() -> Result<Entity, Error> {
        Entity::builder().build()
    }

    /// Start configuring a generator.
    pub fn builder() -> EntityBuilder {
        EntityBuilder::default()
    }

    /// This generator's node ID.
    pub fn node(&self) -> u16 {
        self.node
    }

    /// This generator's epoch in Unix milliseconds.
    pub fn epoch(&self) -> i64 {
        self.epoch
    }

    #[inline]
    fn now(&self) -> i64 {
        match &self.clock {
            Some(clock) => clock(),
            None => system_clock(),
        }
    }

    /// Return the next raw 63-bit integer, ideal for a `BIGINT` primary key.
    ///
    /// Never blocks: when the 4096 sequence numbers of a millisecond run out,
    /// or the clock moves backwards, the next millisecond is borrowed. Each
    /// new millisecond starts its sequence at a random value; a borrowed one
    /// starts at 0.
    ///
    /// # Errors
    ///
    /// [`Error::ClockBeforeEpoch`] and [`Error::Exhausted`].
    pub fn next_id(&self) -> Result<i64, Error> {
        let now = self
            .now()
            .checked_sub(self.epoch)
            .ok_or(Error::ClockBeforeEpoch)?;
        if now < 0 {
            return Err(Error::ClockBeforeEpoch);
        }
        if now > MAX_TIMESTAMP {
            return Err(Error::Exhausted);
        }
        // `state` packs (last << 12) | sequence. If the clock moved on, the
        // next state is `(now << 12) | start()`. Otherwise it is `state + 1`,
        // which increments the sequence and, on overflow, carries into the
        // next (borrowed) millisecond at sequence 0.
        //
        // The start is drawn lazily and at most once per call: a CAS retry
        // reuses it, so single-threaded use calls `start()` exactly once per
        // new millisecond. Under contention a drawn start may go unused.
        let mut start: Option<i64> = None;
        let mut current = self.state.load(Ordering::Relaxed);
        loop {
            let next = if now > current >> SEQUENCE_BITS {
                let s = *start.get_or_insert_with(|| self.start.draw());
                (now << SEQUENCE_BITS) | s
            } else {
                current + 1
            };
            if next >> SEQUENCE_BITS > MAX_TIMESTAMP {
                return Err(Error::Exhausted);
            }
            match self.state.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => {
                    let ts = next >> SEQUENCE_BITS;
                    let seq = next & i64::from(MAX_SEQUENCE);
                    return Ok((ts << (NODE_BITS + SEQUENCE_BITS))
                        | (i64::from(self.node) << SEQUENCE_BITS)
                        | seq);
                }
                Err(actual) => current = actual,
            }
        }
    }

    /// Return a new ID such as `user_0JEZkG9znAe`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPrefix`], plus the errors of [`Entity::next_id`].
    pub fn generate(&self, prefix: &str) -> Result<String, Error> {
        check_prefix(prefix)?;
        Ok(build_id(prefix, self.next_id()?, None))
    }

    /// Return a new secret ID: a standard ID followed by 22 random base62
    /// characters (~131 bits), for API keys, invite links and tokens.
    ///
    /// ```
    /// let ids = entityid::Entity::new()?;
    /// let key = ids.secret("api_key")?;
    /// assert_eq!(key.len(), "api_key_".len() + 33);
    /// assert!(ids.parse(&key)?.secret);
    /// # Ok::<(), entityid::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The same as [`Entity::generate`].
    pub fn secret(&self, prefix: &str) -> Result<String, Error> {
        check_prefix(prefix)?;
        let value = self.next_id()?;
        let mut random = [0u8; SECRET_LENGTH];
        random62(&mut random);
        Ok(build_id(prefix, value, Some(&random)))
    }

    /// Decode an ID using this generator's epoch.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidPrefix`] or [`Error::InvalidId`] for malformed input.
    pub fn parse(&self, id: &str) -> Result<Parsed, Error> {
        parse_with_epoch(id, self.epoch)
    }

    /// Whether `id` is well-formed and, if given, has exactly `prefix`.
    pub fn is_valid(&self, id: &str, prefix: Option<&str>) -> bool {
        is_well_formed(id, prefix)
    }

    /// Like the free function [`first_id_at`], using this generator's epoch.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidValue`] for a time this epoch can't represent.
    pub fn first_id_at(&self, unix_ms: i64) -> Result<i64, Error> {
        first_id_with_epoch(unix_ms, self.epoch)
    }
}

fn is_well_formed(id: &str, prefix: Option<&str>) -> bool {
    match decode_parts(id) {
        Ok((found, _, _)) => prefix.map_or(true, |want| found == want),
        Err(_) => false,
    }
}

// ------------------------------------------------------------------------- //
// Default generator and free functions
// ------------------------------------------------------------------------- //

static DEFAULT: OnceLock<Entity> = OnceLock::new();

/// The lazily created default generator. A failed creation (an invalid
/// `ENTITY_NODE_ID`) is not cached, so it is retried on the next call.
fn default_entity() -> Result<&'static Entity, Error> {
    if let Some(e) = DEFAULT.get() {
        return Ok(e);
    }
    let fresh = Entity::new()?;
    Ok(DEFAULT.get_or_init(|| fresh))
}

/// Return a new ID such as `user_0JEZkG9znAe` from the default generator.
///
/// ```
/// let id = entityid::generate("user")?;
/// assert!(entityid::is_valid(&id, Some("user")));
/// # Ok::<(), entityid::Error>(())
/// ```
///
/// # Errors
///
/// See [`Entity::generate`]; also [`Error::InvalidNode`] if `ENTITY_NODE_ID`
/// is invalid.
pub fn generate(prefix: &str) -> Result<String, Error> {
    default_entity()?.generate(prefix)
}

/// Return a new secret ID from the default generator. See [`Entity::secret`].
///
/// # Errors
///
/// See [`generate`].
pub fn secret(prefix: &str) -> Result<String, Error> {
    default_entity()?.secret(prefix)
}

/// Return a new raw 63-bit integer from the default generator.
///
/// # Errors
///
/// See [`Entity::next_id`]; also [`Error::InvalidNode`] if `ENTITY_NODE_ID`
/// is invalid.
pub fn next_id() -> Result<i64, Error> {
    default_entity()?.next_id()
}

/// Decode an ID using the default epoch.
///
/// ```
/// let p = entityid::parse("api_key_002N2QacLOB")?;
/// assert_eq!((p.prefix.as_str(), p.node, p.sequence), ("api_key", 1023, 4095));
/// assert!(entityid::parse("user_zzzzzzzzzzz").is_err()); // overflows 63 bits
/// # Ok::<(), entityid::Error>(())
/// ```
///
/// # Errors
///
/// [`Error::InvalidPrefix`] or [`Error::InvalidId`] for malformed input.
pub fn parse(id: &str) -> Result<Parsed, Error> {
    parse_with_epoch(id, DEFAULT_EPOCH)
}

/// Whether `id` is well-formed and, if given, has exactly `prefix`.
///
/// ```
/// assert!(entityid::is_valid("user_0000000Hb84", None));
/// assert!(entityid::is_valid("user_0000000Hb84", Some("user")));
/// assert!(!entityid::is_valid("user_0000000Hb84", Some("org")));
/// assert!(!entityid::is_valid("user_nope", None));
/// ```
pub fn is_valid(id: &str, prefix: Option<&str>) -> bool {
    is_well_formed(id, prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_matches() {
        assert_eq!(ALPHABET.as_bytes(), ALPHA);
        let mut sorted = ALPHA.to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, ALPHA.to_vec());
    }

    #[test]
    fn prefix_rules() {
        for ok in ["a", "user", "api_key", "v2_api_key", "a1_b2_c3"] {
            assert!(valid_prefix(ok.as_bytes()), "{ok}");
        }
        for bad in ["", "_", "a_", "_a", "a__b", "A", "1a", "a-b", "a b"] {
            assert!(!valid_prefix(bad.as_bytes()), "{bad}");
        }
        assert!(valid_prefix(&[b'a'; 32]));
        assert!(!valid_prefix(&[b'a'; 33]));
    }

    #[test]
    fn entity_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Entity>();
    }

    #[test]
    fn huge_clock_is_exhausted_not_overflow() {
        let g = Entity::builder()
            .node(0)
            .clock(|| i64::MAX)
            .build()
            .unwrap();
        assert_eq!(g.next_id(), Err(Error::Exhausted));
        let g = Entity::builder()
            .node(0)
            .epoch(10)
            .clock(|| i64::MIN)
            .build()
            .unwrap();
        assert_eq!(g.next_id(), Err(Error::ClockBeforeEpoch));
    }
}

// Runs the README's examples as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
