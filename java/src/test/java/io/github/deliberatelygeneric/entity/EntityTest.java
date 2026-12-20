package io.github.deliberatelygeneric.entity;

import static io.github.deliberatelygeneric.entity.Entity.DEFAULT_EPOCH;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotEquals;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.time.Instant;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.function.Function;
import java.util.function.LongSupplier;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

class EntityTest {

  private static LongSupplier fixed(long ms) {
    return () -> ms;
  }

  private static Function<String, String> env(String value) {
    Map<String, String> m = new HashMap<>();
    if (value != null) {
      m.put(Entity.NODE_ENV, value);
    }
    return m::get;
  }

  private static EntityException.Code code(Runnable r) {
    return assertThrows(EntityException.class, r::run).code();
  }

  // ------------------------------------------------------------------ shape

  @Test
  void generateShape() {
    String id = Entities.generate("user");
    int sep = id.lastIndexOf('_');
    assertEquals("user", id.substring(0, sep));
    String body = id.substring(sep + 1);
    assertEquals(11, body.length());
    for (char c : body.toCharArray()) {
      assertTrue(Entity.ALPHABET.indexOf(c) >= 0);
    }
    assertTrue(Entities.isValid(id, "user"));
  }

  @Test
  void secretShapeAndRandomness() {
    String a = Entities.secret("api_key");
    String b = Entities.secret("api_key");
    assertNotEquals(a, b);
    assertEquals("api_key_".length() + 33, a.length());
    Parsed p = Entities.parse(a);
    assertEquals("api_key", p.prefix());
    assertTrue(p.isSecret());
    assertNotEquals(a.substring(a.length() - 22), b.substring(b.length() - 22));
  }

  @Test
  void secretAlphabetIsUniformish() {
    Map<Character, Integer> counts = new HashMap<>();
    for (char c : Entity.ALPHABET.toCharArray()) {
      counts.put(c, 0);
    }
    int n = 3000;
    for (int i = 0; i < n; i++) {
      String s = Entities.secret("k");
      for (char c : s.substring(s.length() - 22).toCharArray()) {
        assertTrue(counts.containsKey(c), "unexpected char " + c);
        counts.merge(c, 1, Integer::sum);
      }
    }
    double expected = n * 22 / 62.0;
    counts.forEach(
        (c, count) ->
            assertTrue(
                count > 0.8 * expected && count < 1.2 * expected, c + " seen " + count + " times"));
  }

  @Test
  void parseFieldsRoundTrip() {
    long now = DEFAULT_EPOCH + 1234567;
    Entity g = Entity.builder().node(77).clock(fixed(now)).build();
    Parsed p = g.parse(g.generate("order"));
    assertEquals("order", p.prefix());
    assertEquals(now, p.timestamp());
    assertEquals(77, p.node());
    assertEquals(0, p.sequence());
    assertFalse(p.isSecret());
    assertEquals(Instant.ofEpochMilli(now), p.instant());

    Parsed s = g.parse(g.secret("order"));
    assertTrue(s.isSecret());
    assertEquals(1, s.sequence());
  }

  @Test
  void parsedValueSemantics() {
    Parsed a = Entities.parse("org_09lnvBHUweI");
    Parsed b = Entities.parse("org_09lnvBHUweI");
    assertEquals(a, b);
    assertEquals(a.hashCode(), b.hashCode());
    assertNotEquals(a, Entities.parse("org_09lnvBHUweJ"));
    assertNotEquals(a, Entities.parse("orgs_09lnvBHUweI"));
    assertTrue(a.toString().contains("prefix=org"));
    assertTrue(a.toString().contains("node=7"));
  }

  // ------------------------------------------------------------- sequencing

  @Test
  void sequenceIncrementsWithinMillisecond() {
    Entity g = Entity.builder().node(1).clock(fixed(DEFAULT_EPOCH + 5)).build();
    for (int i = 0; i < 10; i++) {
      assertEquals(i, g.nextId() & 4095);
    }
  }

  @Test
  void sequenceOverflowBorrowsNextMillisecondWithoutBlocking() {
    Entity g = Entity.builder().node(1).clock(fixed(DEFAULT_EPOCH + 5)).build();
    int n = 4096 * 3 + 1;
    long prev = -1;
    long start = System.nanoTime();
    long last = 0;
    for (int i = 0; i < n; i++) {
      last = g.nextId();
      assertTrue(last > prev);
      prev = last;
    }
    assertTrue(System.nanoTime() - start < 2_000_000_000L, "generation must not block");
    Parsed p = g.parse(Entities.encode("x", last));
    assertEquals(DEFAULT_EPOCH + 8, p.timestamp());
    assertEquals(0, p.sequence());
  }

  @Test
  void clockGoingBackwardsStaysMonotonic() {
    long[] now = {DEFAULT_EPOCH + 100};
    Entity g = Entity.builder().node(2).clock(() -> now[0]).build();
    long a = g.nextId();
    now[0] -= 50;
    long b = g.nextId();
    assertTrue(b > a);
    assertEquals(DEFAULT_EPOCH + 100, g.parse(Entities.encode("x", b)).timestamp());
  }

  @Test
  void strictlyMonotonicAndSortableStrings() {
    Entity g = Entity.builder().node(3).build();
    List<String> ids = new ArrayList<>();
    for (int i = 0; i < 20000; i++) {
      ids.add(g.generate("evt"));
    }
    assertEquals(ids.size(), new HashSet<>(ids).size());
    List<String> sorted = new ArrayList<>(ids);
    Collections.sort(sorted);
    assertEquals(sorted, ids);
  }

  @Test
  void threadSafety() throws InterruptedException {
    Entity g = Entity.builder().node(9).build();
    int threads = 8;
    int per = 5000;
    Set<Long> out = ConcurrentHashMap.newKeySet();
    CountDownLatch go = new CountDownLatch(1);
    List<Thread> ts = new ArrayList<>();
    for (int t = 0; t < threads; t++) {
      Thread th =
          new Thread(
              () -> {
                try {
                  go.await();
                } catch (InterruptedException e) {
                  Thread.currentThread().interrupt();
                  return;
                }
                for (int i = 0; i < per; i++) {
                  out.add(g.nextId());
                }
              });
      th.start();
      ts.add(th);
    }
    go.countDown();
    for (Thread th : ts) {
      th.join();
    }
    assertEquals(threads * per, out.size());
  }

  // ---------------------------------------------------------- configuration

  @Test
  void customEpoch() {
    long epoch = 1_600_000_000_000L;
    Entity g = Entity.builder().node(0).epoch(epoch).clock(fixed(epoch + 42)).build();
    assertEquals(epoch, g.epoch());
    String id = g.generate("u");
    assertEquals(epoch + 42, g.parse(id).timestamp());
    assertEquals(DEFAULT_EPOCH + 42, Entities.parse(id).timestamp());
  }

  @Test
  void clockBeforeEpoch() {
    Entity g = Entity.builder().node(0).clock(fixed(DEFAULT_EPOCH - 1)).build();
    assertEquals(EntityException.Code.CLOCK_BEFORE_EPOCH, code(g::nextId));
    assertEquals(EntityException.Code.CLOCK_BEFORE_EPOCH, code(() -> g.generate("x")));
  }

  @Test
  void timestampExhaustion() {
    Entity g = Entity.builder().node(0).clock(fixed(DEFAULT_EPOCH + (1L << 41))).build();
    assertEquals(EntityException.Code.EXHAUSTED, code(g::nextId));
    Entity ok = Entity.builder().node(0).clock(fixed(DEFAULT_EPOCH + (1L << 41) - 1)).build();
    assertEquals((1L << 41) - 1, ok.nextId() >> 22);
  }

  @Test
  void exhaustionBySequenceOverflowAtLastMillisecond() {
    Entity g =
        Entity.builder().node(1023).clock(fixed(DEFAULT_EPOCH + (1L << 41) - 1)).build();
    long v = 0;
    for (int i = 0; i < 4096; i++) {
      v = g.nextId();
    }
    assertEquals(Entity.MAX_VALUE, v);
    assertEquals(EntityException.Code.EXHAUSTED, code(g::nextId));
  }

  @ParameterizedTest
  @ValueSource(ints = {-1, 1024, Integer.MIN_VALUE, Integer.MAX_VALUE})
  void badNode(int node) {
    assertEquals(
        EntityException.Code.INVALID_NODE, code(() -> Entity.builder().node(node).build()));
  }

  @ParameterizedTest
  @ValueSource(longs = {-1, Long.MIN_VALUE})
  void badEpoch(long epoch) {
    assertEquals(
        EntityException.Code.INVALID_EPOCH,
        code(() -> Entity.builder().node(0).epoch(epoch).build()));
  }

  @Test
  void nodeBoundsAccepted() {
    assertEquals(0, Entity.builder().node(0).build().node());
    assertEquals(1023, Entity.builder().node(1023).build().node());
    assertEquals(0, Entity.builder().node(0).epoch(0).build().epoch());
  }

  @Test
  void nodeFromEnv() {
    assertEquals(321, Entity.builder().env(env("321")).build().node());
    assertEquals(0, Entity.builder().env(env("0")).build().node());
    assertEquals(1023, Entity.builder().env(env("1023")).build().node());
    assertEquals(7, Entity.builder().env(env("0007")).build().node());
    assertEquals(4, Entity.builder().env(env("321")).node(4).build().node()); // explicit wins
    // An explicit node means an invalid environment value is never consulted.
    assertEquals(4, Entity.builder().env(env("abc")).node(4).build().node());
  }

  @ParameterizedTest
  @ValueSource(strings = {"1024", "-1", "abc", "1.5", "\u00b2", " 1", "1 ", "+1", "00001", "9999"})
  void badNodeEnv(String raw) {
    assertEquals(
        EntityException.Code.INVALID_NODE, code(() -> Entity.builder().env(env(raw)).build()));
  }

  @Test
  void emptyEnvIsUnset() {
    int node = Entity.builder().env(env("")).build().node();
    assertTrue(node >= 0 && node <= 1023);
  }

  @Test
  void randomNodeInRange() {
    Set<Integer> seen = new HashSet<>();
    for (int i = 0; i < 100; i++) {
      int node = Entity.builder().env(env(null)).build().node();
      assertTrue(node >= 0 && node <= 1023);
      seen.add(node);
    }
    assertTrue(seen.size() > 1, "node should be random");
  }

  @Test
  void builderRejectsNullClock() {
    assertThrows(NullPointerException.class, () -> Entity.builder().clock(null));
  }

  // ------------------------------------------------------------ edge cases

  @ParameterizedTest
  @ValueSource(longs = {-1, Long.MIN_VALUE})
  void encodeRejectsBadValues(long value) {
    assertEquals(EntityException.Code.INVALID_ID, code(() -> Entities.encode("x", value)));
  }

  @Test
  void encodeBounds() {
    assertEquals("x_00000000000", Entities.encode("x", 0));
    assertEquals("x_AzL8n0Y58m7", Entities.encode("x", Long.MAX_VALUE));
  }

  @Test
  void nullHandling() {
    assertEquals(EntityException.Code.INVALID_ID, code(() -> Entities.parse(null)));
    assertFalse(Entities.isValid(null));
    assertFalse(Entities.isValid(null, "user"));
    assertEquals(EntityException.Code.INVALID_PREFIX, code(() -> Entities.generate(null)));
    assertEquals(EntityException.Code.INVALID_PREFIX, code(() -> Entities.secret(null)));
    assertEquals(EntityException.Code.INVALID_PREFIX, code(() -> Entities.encode(null, 1)));
    assertTrue(Entities.isValid("user_00000000000", null)); // null prefix: any
  }

  @Test
  void isValidPrefixMatching() {
    String id = "api_key_002N2QacLOB";
    assertTrue(Entities.isValid(id, "api_key"));
    assertFalse(Entities.isValid(id, "sk"));
    assertFalse(Entities.isValid(id, "live"));
    assertFalse(Entities.isValid(id, "api_key_"));
    assertFalse(Entities.isValid(id, ""));
  }

  @Test
  void errorCodesForParse() {
    assertEquals(EntityException.Code.INVALID_PREFIX, code(() -> Entities.parse("User_00000000000")));
    assertEquals(EntityException.Code.INVALID_ID, code(() -> Entities.parse("user_0000000000")));
    assertEquals(EntityException.Code.INVALID_ID, code(() -> Entities.parse("user_AzL8n0Y58m8")));
    assertEquals(EntityException.Code.INVALID_ID, code(() -> Entities.parse("user")));
  }

  @Test
  void longestPrefix() {
    String p = "abcdefghijklmnopqrstuvwxyz012345";
    assertEquals(32, p.length());
    assertTrue(Entities.isValid(Entities.generate(p), p));
    assertThrows(EntityException.class, () -> Entities.generate(p + "6"));
  }

  @Test
  void instanceAndStaticAgree() {
    Entity g = new Entity();
    String id = g.generate("a_b");
    assertTrue(g.isValid(id));
    assertTrue(g.isValid(id, "a_b"));
    assertFalse(g.isValid(id, "a"));
    assertEquals(g.parse(id), Entities.parse(id));
    assertTrue(Entity.create().toString().startsWith("Entity(node="));
  }

  @Test
  void defaultGeneratorIsShared() {
    assertSame(Entities.defaultGenerator(), Entities.defaultGenerator());
    long a = Entities.nextId();
    long b = Entities.nextId();
    assertTrue(b > a);
    assertEquals(Entities.defaultGenerator().node(), Entities.parse(Entities.generate("x")).node());
  }

  @Test
  void nextIdFitsSignedBigint() {
    long v = Entities.nextId();
    assertTrue(v > 0 && v <= Entity.MAX_VALUE);
  }

  @Test
  void errorIsIllegalArgumentException() {
    assertTrue(IllegalArgumentException.class.isAssignableFrom(EntityException.class));
  }
}
