package io.github.deliberatelygeneric.entity;

import java.time.Instant;

/** The decoded parts of an Entity ID. Immutable and thread-safe. */
public final class Parsed {

  private final String prefix;
  private final long value;
  private final long timestamp;
  private final int node;
  private final int sequence;
  private final boolean secret;

  Parsed(String prefix, long value, long timestamp, int node, int sequence, boolean secret) {
    this.prefix = prefix;
    this.value = value;
    this.timestamp = timestamp;
    this.node = node;
    this.sequence = sequence;
    this.secret = secret;
  }

  /** The prefix, e.g. {@code "user"} or {@code "api_key"}. */
  public String prefix() {
    return prefix;
  }

  /** The raw 63-bit integer (always non-negative). */
  public long value() {
    return value;
  }

  /** Creation time in Unix milliseconds (already adjusted by the epoch). */
  public long timestamp() {
    return timestamp;
  }

  /** The node (0-1023) that generated the ID. */
  public int node() {
    return node;
  }

  /** The per-millisecond sequence number (0-4095). */
  public int sequence() {
    return sequence;
  }

  /** Whether the ID carries a 22-character random secret part. */
  public boolean isSecret() {
    return secret;
  }

  /** Creation time as an {@link Instant}. */
  public Instant instant() {
    return Instant.ofEpochMilli(timestamp);
  }

  @Override
  public boolean equals(Object o) {
    if (this == o) {
      return true;
    }
    if (!(o instanceof Parsed)) {
      return false;
    }
    Parsed p = (Parsed) o;
    return value == p.value
        && timestamp == p.timestamp
        && node == p.node
        && sequence == p.sequence
        && secret == p.secret
        && prefix.equals(p.prefix);
  }

  @Override
  public int hashCode() {
    int h = prefix.hashCode();
    h = 31 * h + Long.hashCode(value);
    h = 31 * h + Long.hashCode(timestamp);
    h = 31 * h + (secret ? 1 : 0);
    return h;
  }

  @Override
  public String toString() {
    return "Parsed{prefix=" + prefix
        + ", value=" + value
        + ", timestamp=" + timestamp
        + ", node=" + node
        + ", sequence=" + sequence
        + ", secret=" + secret
        + '}';
  }
}
