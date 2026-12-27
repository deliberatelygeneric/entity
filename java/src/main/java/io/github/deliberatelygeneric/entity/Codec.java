package io.github.deliberatelygeneric.entity;

import static java.nio.charset.StandardCharsets.ISO_8859_1;

import java.security.SecureRandom;
import java.time.Instant;

/** Allocation-light, regex-free encoding and validation shared by the public API. */
final class Codec {

  static final String ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
  static final int BODY_LENGTH = 11;
  static final int SECRET_LENGTH = 22;
  static final int MAX_PREFIX_LENGTH = 32;
  static final int NODE_BITS = 10;
  static final int SEQUENCE_BITS = 12;
  static final long MAX_TIMESTAMP = (1L << 41) - 1;
  static final int MAX_NODE = (1 << NODE_BITS) - 1;
  static final int MAX_SEQUENCE = (1 << SEQUENCE_BITS) - 1;

  private static final byte[] DIGITS = ALPHABET.getBytes(ISO_8859_1);
  /** ASCII code point to digit value, or -1. */
  private static final byte[] INDEX = new byte[128];

  static {
    java.util.Arrays.fill(INDEX, (byte) -1);
    for (int i = 0; i < DIGITS.length; i++) {
      INDEX[DIGITS[i]] = (byte) i;
    }
  }

  private static final class Rng {
    static final SecureRandom INSTANCE = new SecureRandom();
  }

  private Codec() {}

  static SecureRandom random() {
    return Rng.INSTANCE;
  }

  /** Whether {@code s[from, to)} is a valid prefix. Never throws for a non-null string. */
  static boolean isValidPrefix(String s, int from, int to) {
    int len = to - from;
    if (len < 1 || len > MAX_PREFIX_LENGTH) {
      return false;
    }
    char c = s.charAt(from);
    if (c < 'a' || c > 'z') {
      return false;
    }
    boolean underscore = false;
    for (int i = from + 1; i < to; i++) {
      c = s.charAt(i);
      if ((c >= 'a' && c <= 'z') || (c >= '0' && c <= '9')) {
        underscore = false;
      } else if (c == '_' && !underscore) {
        underscore = true;
      } else {
        return false;
      }
    }
    return !underscore;
  }

  static void checkPrefix(String prefix) {
    if (prefix == null || !isValidPrefix(prefix, 0, prefix.length())) {
      throw new EntityException(
          EntityException.Code.INVALID_PREFIX,
          "invalid prefix: " + (prefix == null ? "null" : quote(prefix)));
    }
  }

  /** Quotes a value for an error message, without control characters that could forge log lines. */
  static String quote(String value) {
    StringBuilder b = new StringBuilder(value.length() + 2).append('"');
    for (int i = 0; i < value.length(); i++) {
      char c = value.charAt(i);
      b.append(Character.isISOControl(c) ? '?' : c);
    }
    return b.append('"').toString();
  }

  /** Writes {@code prefix + "_"} into a fresh buffer of {@code total} bytes. */
  private static byte[] head(String prefix, int total) {
    byte[] buf = new byte[total];
    int n = prefix.length();
    // The prefix is validated ASCII, so each char is its own byte.
    for (int i = 0; i < n; i++) {
      buf[i] = (byte) prefix.charAt(i);
    }
    buf[n] = '_';
    return buf;
  }

  /** Writes 11 base62 digits of a non-negative {@code value} ending at {@code end}. */
  private static void put62(byte[] buf, int end, long value) {
    for (int i = end - 1, stop = end - BODY_LENGTH; i >= stop; i--) {
      long q = value / 62;
      buf[i] = DIGITS[(int) (value - q * 62)];
      value = q;
    }
  }

  /** {@code prefix_<11 chars>}; prefix must already be validated. */
  static String format(String prefix, long value) {
    int n = prefix.length() + 1 + BODY_LENGTH;
    byte[] buf = head(prefix, n);
    put62(buf, n, value);
    return new String(buf, ISO_8859_1);
  }

  /** {@code prefix_<11 chars><22 random chars>}; prefix must already be validated. */
  static String formatSecret(String prefix, long value) {
    int bodyEnd = prefix.length() + 1 + BODY_LENGTH;
    int n = bodyEnd + SECRET_LENGTH;
    byte[] buf = head(prefix, n);
    put62(buf, bodyEnd, value);
    byte[] rnd = new byte[SECRET_LENGTH + 10];
    int pos = bodyEnd;
    while (pos < n) {
      Rng.INSTANCE.nextBytes(rnd);
      for (int i = 0; i < rnd.length && pos < n; i++) {
        int b = rnd[i] & 0xFF;
        if (b < 248) { // 248 = 62 * 4: rejection sampling avoids modulo bias
          buf[pos++] = DIGITS[b % 62];
        }
      }
    }
    return new String(buf, ISO_8859_1);
  }

  /**
   * Decodes the 11-character body starting at {@code from}, or returns -1 if a character is outside
   * the alphabet or the value exceeds 2^63 - 1.
   */
  static long decode(String s, int from) {
    long v = 0;
    int last = from + BODY_LENGTH - 1;
    for (int i = from; i < last; i++) {
      int d = digit(s.charAt(i));
      if (d < 0) {
        return -1;
      }
      v = v * 62 + d; // at most 62^10 - 1 here: cannot overflow
    }
    int d = digit(s.charAt(last));
    if (d < 0 || v > (Long.MAX_VALUE - d) / 62) {
      return -1;
    }
    return v * 62 + d;
  }

  static boolean isBase62(String s, int from, int to) {
    for (int i = from; i < to; i++) {
      if (digit(s.charAt(i)) < 0) {
        return false;
      }
    }
    return true;
  }

  private static int digit(char c) {
    return c < 128 ? INDEX[c] : -1;
  }

  /**
   * Returns the index of the separating underscore if {@code id} is well-formed, else -1. Never
   * throws.
   */
  static int validate(String id) {
    if (id == null) {
      return -1;
    }
    int sep = id.lastIndexOf('_');
    if (sep < 1) {
      return -1;
    }
    int body = id.length() - sep - 1;
    if (body != BODY_LENGTH && body != BODY_LENGTH + SECRET_LENGTH) {
      return -1;
    }
    if (!isValidPrefix(id, 0, sep) || decode(id, sep + 1) < 0) {
      return -1;
    }
    if (body != BODY_LENGTH && !isBase62(id, sep + 1 + BODY_LENGTH, id.length())) {
      return -1;
    }
    return sep;
  }

  static boolean isValid(String id, String prefix) {
    int sep = validate(id);
    return sep >= 0 && (prefix == null || (sep == prefix.length() && id.startsWith(prefix)));
  }

  static Parsed parse(String id, long epoch) {
    if (id == null) {
      throw invalid("ID must not be null");
    }
    int sep = id.lastIndexOf('_');
    if (sep < 0) {
      throw invalid("missing prefix separator in ID");
    }
    if (!isValidPrefix(id, 0, sep)) {
      throw new EntityException(
          EntityException.Code.INVALID_PREFIX, "invalid prefix in ID");
    }
    int bodyStart = sep + 1;
    int body = id.length() - bodyStart;
    boolean secret;
    if (body == BODY_LENGTH) {
      secret = false;
    } else if (body == BODY_LENGTH + SECRET_LENGTH) {
      secret = true;
      if (!isBase62(id, bodyStart + BODY_LENGTH, id.length())) {
        throw invalid("invalid secret part in ID");
      }
    } else {
      throw invalid("invalid ID length");
    }
    long value = decode(id, bodyStart);
    if (value < 0) {
      throw invalid("invalid body or 63-bit overflow in ID");
    }
    return new Parsed(
        id.substring(0, sep),
        value,
        (value >>> (NODE_BITS + SEQUENCE_BITS)) + epoch,
        (int) (value >>> SEQUENCE_BITS) & MAX_NODE,
        (int) value & MAX_SEQUENCE,
        secret);
  }

  static String encode(String prefix, long value) {
    checkPrefix(prefix);
    if (value < 0) {
      throw invalid("value out of range: " + value);
    }
    return format(prefix, value);
  }

  static long decodeNormal(String prefix, String id) {
    if (prefix == null || !isValidPrefix(prefix, 0, prefix.length())) {
      // Not echoed: with the arguments swapped, this is the ID.
      throw new EntityException(
          EntityException.Code.INVALID_PREFIX, "invalid prefix, expected decode(prefix, id)");
    }
    int sep = validate(id);
    if (sep < 0) {
      throw invalid("malformed ID");
    }
    if (sep != prefix.length() || !id.startsWith(prefix)) {
      throw invalid("ID has a different prefix");
    }
    if (id.length() != sep + 1 + BODY_LENGTH) {
      throw invalid("expected a normal ID, got a secret ID");
    }
    return decode(id, sep + 1);
  }

  static long firstIdAt(long unixMillis, long epoch) {
    // epoch is never negative, so the subtraction can't overflow.
    if (unixMillis < epoch || unixMillis - epoch > MAX_TIMESTAMP) {
      throw invalid("time out of range for this epoch: " + unixMillis);
    }
    return (unixMillis - epoch) << (NODE_BITS + SEQUENCE_BITS);
  }

  static long firstIdAt(Instant when, long epoch) {
    long ms;
    try {
      ms = when.toEpochMilli();
    } catch (ArithmeticException e) {
      throw invalid("time out of range for this epoch: " + when);
    }
    return firstIdAt(ms, epoch);
  }

  private static EntityException invalid(String message) {
    return new EntityException(EntityException.Code.INVALID_ID, message);
  }
}
