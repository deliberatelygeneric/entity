package io.github.deliberatelygeneric.entity;

/**
 * Thrown for invalid prefixes, malformed IDs and generator failures.
 *
 * <p>Extends {@link IllegalArgumentException}, so callers that already handle bad input generically
 * keep working. Use {@link #code()} to branch on the specific failure.
 */
public final class EntityException extends IllegalArgumentException {

  private static final long serialVersionUID = 1L;

  /** The kind of failure. */
  public enum Code {
    /** The prefix is empty, too long or contains characters outside {@code [a-z0-9_]}. */
    INVALID_PREFIX,
    /** The ID (or an integer passed to {@code encode}) is malformed or out of range. */
    INVALID_ID,
    /** The node is outside 0-1023, from the builder or {@code ENTITY_NODE_ID}. */
    INVALID_NODE,
    /** The epoch is negative or above 2^63 - 2^41. */
    INVALID_EPOCH,
    /** The clock reports a time earlier than the generator's epoch. */
    CLOCK_BEFORE_EPOCH,
    /** The 41-bit timestamp space for this epoch has run out. */
    EXHAUSTED
  }

  private final Code code;

  EntityException(Code code, String message) {
    super(message);
    this.code = code;
  }

  /** Returns the kind of failure. */
  public Code code() {
    return code;
  }
}
