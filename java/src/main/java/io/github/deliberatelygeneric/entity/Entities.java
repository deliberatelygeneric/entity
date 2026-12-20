package io.github.deliberatelygeneric.entity;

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

  private static final class Holder {
    static final Entity DEFAULT = new Entity();
  }

  /** The shared default generator, created on first use. */
  public static Entity defaultGenerator() {
    return Holder.DEFAULT;
  }

  /** A new ID from the default generator, e.g. {@code user_0JEZkG9znAe}. */
  public static String generate(String prefix) {
    return Holder.DEFAULT.generate(prefix);
  }

  /** A new secret ID from the default generator. */
  public static String secret(String prefix) {
    return Holder.DEFAULT.secret(prefix);
  }

  /** A new raw 63-bit integer from the default generator. */
  public static long nextId() {
    return Holder.DEFAULT.nextId();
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
}
