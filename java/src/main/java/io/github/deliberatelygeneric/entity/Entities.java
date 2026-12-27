package io.github.deliberatelygeneric.entity;

import java.time.Instant;

/**
 * Static convenience API backed by a lazily created default {@link Entity} generator (default
 * epoch, node from {@code ENTITY_NODE_ID} or random).
 *
 * <pre>{@code
 * String id = Entities.generate("user");
 * Parsed p  = Entities.parse(id);
 * }</pre>
 *
 * <p>{@link #parse}, {@link #isValid} and {@link #encode} never touch the default generator, so
 * they work (and never read the environment) even if {@code ENTITY_NODE_ID} is invalid.
 */
public final class Entities {

  private Entities() {}

  private static volatile Entity generator;

  /**
   * The shared default generator, created on first use.
   *
   * @throws EntityException if {@code ENTITY_NODE_ID} is set but not an integer 0-1023
   */
  public static Entity defaultGenerator() {
    // Not a static holder class: a bad ENTITY_NODE_ID would then surface as
    // ExceptionInInitializerError and NoClassDefFoundError, not EntityException.
    Entity g = generator;
    if (g == null) {
      synchronized (Entities.class) {
        g = generator;
        if (g == null) {
          generator = g = new Entity();
        }
      }
    }
    return g;
  }

  /** A new ID from the default generator, e.g. {@code user_0JEZkG9znAe}. */
  public static String generate(String prefix) {
    return defaultGenerator().generate(prefix);
  }

  /** A new secret ID from the default generator. */
  public static String secret(String prefix) {
    return defaultGenerator().secret(prefix);
  }

  /** A new raw 63-bit integer from the default generator. */
  public static long nextId() {
    return defaultGenerator().nextId();
  }

  /**
   * Renders a stored 63-bit integer as an ID string.
   *
   * @throws EntityException if the prefix is invalid or the value is negative
   */
  public static String encode(String prefix, long value) {
    return Codec.encode(prefix, value);
  }

  /**
   * Returns the integer inside an ID of the type {@code prefix}: the inverse of {@link #encode}.
   *
   * <p>Use it for an ID you were sent. Another type, a malformed ID and a secret ID are all errors
   * with the code {@code INVALID_ID}, so each integer has exactly one accepted text.
   *
   * @throws EntityException if the ID is not a normal ID with this prefix, or with the code {@code
   *     INVALID_PREFIX} if {@code prefix} is not a valid prefix
   */
  public static long decode(String prefix, String id) {
    return Codec.decodeNormal(prefix, id);
  }

  /**
   * Decodes an ID using the default epoch.
   *
   * @throws EntityException if the ID is malformed
   */
  public static Parsed parse(String id) {
    return Codec.parse(id, Entity.DEFAULT_EPOCH);
  }

  /** Whether {@code id} is a well-formed Entity ID. Never throws. */
  public static boolean isValid(String id) {
    return Codec.validate(id) >= 0;
  }

  /** Whether {@code id} is well-formed and has exactly {@code prefix} ({@code null}: any). */
  public static boolean isValid(String id, String prefix) {
    return Codec.isValid(id, prefix);
  }

  /**
   * The smallest raw integer an ID created at this Unix time in milliseconds could have. Use it to
   * query a time range on the primary key: {@code id >= firstIdAt(start) AND id < firstIdAt(end)}.
   *
   * @throws EntityException if the default epoch can't represent the time
   */
  public static long firstIdAt(long unixMillis) {
    return Codec.firstIdAt(unixMillis, Entity.DEFAULT_EPOCH);
  }

  /**
   * As {@link #firstIdAt(long)}, with the time floored to the millisecond.
   *
   * @throws EntityException if the default epoch can't represent the time
   */
  public static long firstIdAt(Instant when) {
    return Codec.firstIdAt(when, Entity.DEFAULT_EPOCH);
  }
}
