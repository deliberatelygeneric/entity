package io.github.deliberatelygeneric.entity;

import java.time.Instant;
import java.util.Objects;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.function.Function;
import java.util.function.IntSupplier;
import java.util.function.LongSupplier;

/**
 * A thread-safe Entity ID generator.
 *
 * <pre>{@code
 * Entity ids = Entity.builder().node(5).build();
 * String user = ids.generate("user");     // "user_0JEZkG9znAe"
 * String key  = ids.secret("api_key");    // "api_key_0JEZkG9znAfIaN1PBXkdEQE4FsRcXKZv1"
 * long   pk   = ids.nextId();             // 63-bit integer for a BIGINT column
 * Parsed p    = ids.parse(user);
 * }</pre>
 *
 * <p>For one-off use without managing an instance, see the static helpers in {@link Entities}.
 *
 * <p>An ID is {@code prefix + "_" + body}, where the body is 11 base62 characters encoding a 63-bit
 * integer made of a 41-bit millisecond timestamp, a 10-bit node and a 12-bit sequence. Generation
 * never blocks: if more than 4096 IDs are requested within one millisecond, or the wall clock moves
 * backwards, the generator borrows the next millisecond.
 *
 * <p>Each new millisecond the sequence starts at a random value 0-4095 instead of 0, so two processes
 * that accidentally share a node collide only about 1 time in 4096 rather than always. Borrowed
 * milliseconds start at 0. Generators in one process with the same node and epoch share a counter,
 * so they never repeat each other's IDs, unless one has its own clock or sequence start.
 */
public final class Entity {

  /** The base62 alphabet, in ASCII order so string order equals numeric order. */
  public static final String ALPHABET = Codec.ALPHABET;

  /** Default epoch: 2025-01-01T00:00:00Z in Unix milliseconds. */
  public static final long DEFAULT_EPOCH = 1_735_689_600_000L;

  /** Largest node value. */
  public static final int MAX_NODE = Codec.MAX_NODE;

  /** Largest raw value: 2^63 - 1. */
  public static final long MAX_VALUE = Long.MAX_VALUE;

  /** Environment variable consulted when no node is given explicitly. */
  public static final String NODE_ENV = "ENTITY_NODE_ID";

  /** Largest accepted epoch: keeps {@code epoch + timestamp} inside a long. */
  private static final long MAX_EPOCH = Long.MAX_VALUE - Codec.MAX_TIMESTAMP;

  private static final LongSupplier SYSTEM_CLOCK = System::currentTimeMillis;

  private final int node;
  private final long epoch;
  private final LongSupplier clock;
  private final long nodeBits;
  // Custom sequence-start source, or null for SecureRandom.
  private final IntSupplier start;
  private final Counter counter;

  /** The last timestamp and sequence issued for one node. Guarded by its own monitor. */
  private static final class Counter {
    long last = -1;
    long sequence;
  }

  // Generators that share a node share its counter as well, so they never repeat each other's IDs.
  // Entries stay for good: a generator created later must carry on from where the last one stopped.
  private static final ConcurrentMap<String, Counter> COUNTERS = new ConcurrentHashMap<>();

  /**
   * Creates a generator with the default epoch, the node from {@code ENTITY_NODE_ID} (or a random
   * one) and the system clock.
   *
   * @throws EntityException if {@code ENTITY_NODE_ID} is set but not an integer 0-1023
   */
  public Entity() {
    this(builder());
  }

  private Entity(Builder b) {
    Integer n = b.node;
    if (n == null) {
      n = nodeFromEnv(b.env);
    }
    if (n == null) {
      n = Codec.random().nextInt(MAX_NODE + 1);
    }
    if (n < 0 || n > MAX_NODE) {
      throw new EntityException(
          EntityException.Code.INVALID_NODE, "node must be an integer 0-" + MAX_NODE + ", got " + n);
    }
    if (b.epoch < 0 || b.epoch > MAX_EPOCH) {
      throw new EntityException(
          EntityException.Code.INVALID_EPOCH,
          "epoch must be between 0 and " + MAX_EPOCH + ", got " + b.epoch);
    }
    this.node = n;
    this.epoch = b.epoch;
    this.clock = b.clock;
    this.nodeBits = (long) n << Codec.SEQUENCE_BITS;
    this.start = b.sequenceStart;
    // With its own clock or start, a generator keeps to itself, so tests stay predictable.
    this.counter =
        clock == SYSTEM_CLOCK && start == null
            ? COUNTERS.computeIfAbsent(epoch + ":" + node, key -> new Counter())
            : new Counter();
  }

  /** Where the sequence starts in a new millisecond (0-4095). Caller holds the lock. */
  private long nextStart() {
    if (start != null) {
      return start.getAsInt() & Codec.MAX_SEQUENCE;
    }
    // Read each time. Processes restored from one memory snapshot (SnapStart, CRaC) would all repeat
    // the output of a generator kept in memory.
    return Codec.random().nextInt() & Codec.MAX_SEQUENCE;
  }

  /** Same as {@code new Entity()}. */
  public static Entity create() {
    return new Entity();
  }

  /** Returns a builder for a customised generator. */
  public static Builder builder() {
    return new Builder();
  }

  static Integer nodeFromEnv(Function<String, String> env) {
    String raw = env.apply(NODE_ENV);
    if (raw == null || raw.isEmpty()) {
      return null;
    }
    int len = raw.length();
    int value = 0;
    boolean ok = len <= 4;
    for (int i = 0; ok && i < len; i++) {
      char c = raw.charAt(i);
      ok = c >= '0' && c <= '9';
      value = value * 10 + (c - '0');
    }
    if (!ok || value > MAX_NODE) {
      throw new EntityException(
          EntityException.Code.INVALID_NODE,
          NODE_ENV + " must be an integer 0-" + MAX_NODE + ", got " + Codec.quote(raw));
    }
    return value;
  }

  /** This generator's node (0-1023). */
  public int node() {
    return node;
  }

  /** This generator's epoch in Unix milliseconds. */
  public long epoch() {
    return epoch;
  }

  /**
   * Returns the next raw 63-bit integer, ideal for a {@code BIGINT} primary key. Always positive or
   * zero, strictly increasing per generator.
   *
   * @throws EntityException if the clock is before the epoch or the timestamp space is exhausted
   */
  public long nextId() {
    synchronized (counter) {
      long ms = clock.getAsLong();
      if (ms < epoch) {
        throw new EntityException(
            EntityException.Code.CLOCK_BEFORE_EPOCH, "clock is before the epoch");
      }
      long timestamp = ms - epoch;
      long next;
      if (timestamp > counter.last) {
        next = nextStart();
      } else {
        timestamp = counter.last;
        next = counter.sequence + 1;
        if (next > Codec.MAX_SEQUENCE) {
          timestamp++;
          next = 0;
        }
      }
      // Checked before saving, so a failed call leaves the state as it was.
      if (timestamp > Codec.MAX_TIMESTAMP) {
        throw new EntityException(
            EntityException.Code.EXHAUSTED, "timestamp space exhausted for this epoch");
      }
      counter.last = timestamp;
      counter.sequence = next;
      return (timestamp << (Codec.NODE_BITS + Codec.SEQUENCE_BITS)) | nodeBits | next;
    }
  }

  /**
   * Returns a new ID such as {@code user_0JEZkG9znAe}.
   *
   * @throws EntityException if the prefix is invalid, or as {@link #nextId()}
   */
  public String generate(String prefix) {
    Codec.checkPrefix(prefix);
    return Codec.format(prefix, nextId());
  }

  /**
   * Returns a new ID with 22 extra cryptographically random characters (about 131 bits), for API
   * keys, invite links and other bearer tokens.
   *
   * @throws EntityException if the prefix is invalid, or as {@link #nextId()}
   */
  public String secret(String prefix) {
    Codec.checkPrefix(prefix);
    return Codec.formatSecret(prefix, nextId());
  }

  /**
   * Decodes an ID using this generator's epoch.
   *
   * @throws EntityException if the ID is malformed
   */
  public Parsed parse(String id) {
    return Codec.parse(id, epoch);
  }

  /** Whether {@code id} is a well-formed Entity ID. Never throws. */
  public boolean isValid(String id) {
    return Codec.validate(id) >= 0;
  }

  /**
   * Whether {@code id} is well-formed and has exactly the given prefix. A {@code null} prefix
   * accepts any prefix. Never throws.
   */
  public boolean isValid(String id, String prefix) {
    return Codec.isValid(id, prefix);
  }

  /**
   * Like {@link Entities#firstIdAt(long)}, using this generator's epoch.
   *
   * @throws EntityException if this epoch can't represent the time
   */
  public long firstIdAt(long unixMillis) {
    return Codec.firstIdAt(unixMillis, epoch);
  }

  /**
   * Like {@link Entities#firstIdAt(Instant)}, using this generator's epoch.
   *
   * @throws EntityException if this epoch can't represent the time
   */
  public long firstIdAt(Instant when) {
    return Codec.firstIdAt(when, epoch);
  }

  @Override
  public String toString() {
    return "Entity(node=" + node + ", epoch=" + epoch + ")";
  }

  /** Builds an {@link Entity}. Not thread-safe; the resulting generator is. */
  public static final class Builder {
    private Integer node;
    private long epoch = DEFAULT_EPOCH;
    private LongSupplier clock = SYSTEM_CLOCK;
    private Function<String, String> env = System::getenv;
    private IntSupplier sequenceStart;

    private Builder() {}

    /** Node 0-1023. Defaults to {@code ENTITY_NODE_ID}, else a random value. */
    public Builder node(int node) {
      this.node = node;
      return this;
    }

    /** Custom epoch in Unix milliseconds (0 to 2^63 - 2^41). Defaults to {@link #DEFAULT_EPOCH}. */
    public Builder epoch(long epoch) {
      this.epoch = epoch;
      return this;
    }

    /** Source of the current Unix time in milliseconds. Defaults to the system clock. */
    public Builder clock(LongSupplier clock) {
      this.clock = Objects.requireNonNull(clock, "clock");
      return this;
    }

    /**
     * Source of the sequence start used whenever the clock moves on to a new millisecond. Called
     * exactly once per new millisecond, under the generator's lock; only the low 12 bits are used.
     * {@code null} (the default) means a fast random stream seeded once per generator from {@link
     * java.security.SecureRandom}. Mainly useful in tests, e.g. {@code sequenceStart(() -> 0)}.
     */
    public Builder sequenceStart(IntSupplier sequenceStart) {
      this.sequenceStart = sequenceStart;
      return this;
    }

    /** Environment lookup; package-private so tests can simulate {@code ENTITY_NODE_ID}. */
    Builder env(Function<String, String> env) {
      this.env = Objects.requireNonNull(env, "env");
      return this;
    }

    /**
     * Creates the generator.
     *
     * @throws EntityException for an out-of-range node or epoch, or an invalid {@code
     *     ENTITY_NODE_ID}
     */
    public Entity build() {
      return new Entity(this);
    }
  }
}
