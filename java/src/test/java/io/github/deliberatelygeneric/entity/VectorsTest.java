package io.github.deliberatelygeneric.entity;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.time.Instant;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.MethodSource;

/** Shared cross-language vectors from {@code spec/vectors.json}. */
class VectorsTest {

  static final JsonNode VECTORS = load();

  private static JsonNode load() {
    Path p = Paths.get(System.getProperty("entity.vectors", "../spec/vectors.json"));
    try {
      return new ObjectMapper().readTree(Files.readAllBytes(p));
    } catch (IOException e) {
      throw new UncheckedIOException("cannot read " + p.toAbsolutePath(), e);
    }
  }

  private static Stream<JsonNode> array(String key) {
    return StreamSupport.stream(VECTORS.get(key).spliterator(), false);
  }

  static Stream<JsonNode> valid() {
    return array("valid");
  }

  static Stream<JsonNode> validStandard() {
    return valid().filter(v -> !v.get("secret").asBoolean());
  }

  static Stream<String> invalid() {
    return array("invalid").map(JsonNode::asText);
  }

  static Stream<String> invalidPrefixes() {
    return array("invalid_prefixes").map(JsonNode::asText);
  }

  static Stream<JsonNode> base62() {
    return array("base62");
  }

  @Test
  void headerMatchesConstants() {
    assertEquals(1, VECTORS.get("version").asInt());
    assertEquals(Entity.DEFAULT_EPOCH, VECTORS.get("epoch").asLong());
    assertEquals(Long.toString(Entity.MAX_VALUE), VECTORS.get("max_value").asText());
  }

  @ParameterizedTest
  @MethodSource("valid")
  void validVectorsParse(JsonNode v) {
    String id = v.get("id").asText();
    Parsed p = Entities.parse(id);
    assertEquals(v.get("prefix").asText(), p.prefix());
    assertEquals(Long.parseLong(v.get("value").asText()), p.value());
    assertEquals(v.get("timestamp").asLong(), p.timestamp());
    assertEquals(v.get("node").asInt(), p.node());
    assertEquals(v.get("sequence").asInt(), p.sequence());
    assertEquals(v.get("secret").asBoolean(), p.isSecret());
    assertTrue(Entities.isValid(id));
    assertTrue(Entities.isValid(id, v.get("prefix").asText()));
    assertFalse(Entities.isValid(id, "other"));
  }

  @ParameterizedTest
  @MethodSource("validStandard")
  void validVectorsEncode(JsonNode v) {
    long value = Long.parseLong(v.get("value").asText());
    assertEquals(v.get("id").asText(), Entities.encode(v.get("prefix").asText(), value));
  }

  @ParameterizedTest
  @MethodSource("validStandard")
  void decodeIsTheInverseOfEncode(JsonNode v) {
    long value = Long.parseLong(v.get("value").asText());
    assertEquals(value, Entities.decode(v.get("prefix").asText(), v.get("id").asText()));
  }

  static Stream<JsonNode> decodeErrors() {
    return array("decode_errors");
  }

  @ParameterizedTest
  @MethodSource("decodeErrors")
  void decodeErrorVectors(JsonNode v) {
    EntityException e =
        assertThrows(
            EntityException.class,
            () -> Entities.decode(v.get("prefix").asText(), v.get("id").asText()));
    assertEquals(v.get("error").asText().toUpperCase(java.util.Locale.ROOT), e.code().name());
    assertFalse(e.getMessage().contains("0JEZkG9znA"), "the error leaks the ID");
  }

  @Test
  void decodeRejectsNull() {
    assertEquals(
        EntityException.Code.INVALID_PREFIX,
        assertThrows(EntityException.class, () -> Entities.decode(null, "user_0JEZkG9znAe")).code());
    assertEquals(
        EntityException.Code.INVALID_ID,
        assertThrows(EntityException.class, () -> Entities.decode("user", null)).code());
  }

  @ParameterizedTest
  @MethodSource("invalid")
  void invalidVectors(String s) {
    EntityException e = assertThrows(EntityException.class, () -> Entities.parse(s));
    assertFalse(e.getMessage().contains("0123456789ABCDEFGHIJ"), "the error leaks the secret part");
    assertFalse(Entities.isValid(s));
    assertFalse(Entities.isValid(s, "user"));
  }

  @ParameterizedTest
  @MethodSource("invalidPrefixes")
  void invalidPrefixes(String prefix) {
    Entity g = Entity.builder().node(0).build();
    assertEquals(
        EntityException.Code.INVALID_PREFIX,
        assertThrows(EntityException.class, () -> g.generate(prefix)).code());
    assertThrows(EntityException.class, () -> g.secret(prefix));
    assertThrows(EntityException.class, () -> Entities.encode(prefix, 1));
  }

  @ParameterizedTest
  @MethodSource("base62")
  void base62Vectors(JsonNode v) {
    long value = Long.parseLong(v.get("value").asText());
    String encoded = v.get("encoded").asText();
    assertEquals("x_" + encoded, Entities.encode("x", value));
    assertEquals(value, Entities.parse("x_" + encoded).value());
  }

  static Stream<JsonNode> firstIds() {
    return array("first_ids");
  }

  static Stream<Long> invalidTimestamps() {
    return Stream.concat(
        array("invalid_timestamps").map(JsonNode::asLong), Stream.of(Long.MIN_VALUE, Long.MAX_VALUE));
  }

  @ParameterizedTest
  @MethodSource("firstIds")
  void firstIdVectors(JsonNode v) {
    long ms = v.get("timestamp").asLong();
    long value = Entities.firstIdAt(ms);
    assertEquals(Long.parseLong(v.get("value").asText()), value);
    assertEquals(value, Entities.firstIdAt(Instant.ofEpochMilli(ms).plusNanos(999_999))); // floored
    Parsed p = Entities.parse(Entities.encode("x", value));
    assertEquals(ms, p.timestamp());
    assertEquals(0, p.node());
    assertEquals(0, p.sequence());
  }

  @ParameterizedTest
  @MethodSource("invalidTimestamps")
  void invalidTimestampVectors(long ms) {
    EntityException e = assertThrows(EntityException.class, () -> Entities.firstIdAt(ms));
    assertEquals(EntityException.Code.INVALID_ID, e.code());
  }

  @Test
  void firstIdAtExtremeInstants() {
    assertThrows(EntityException.class, () -> Entities.firstIdAt(Instant.MIN));
    assertThrows(EntityException.class, () -> Entities.firstIdAt(Instant.MAX));
  }

  @Test
  void firstIdAtUsesTheGeneratorsEpoch() {
    Entity g =
        Entity.builder().node(1).epoch(1000).clock(() -> 1005).sequenceStart(() -> 0).build();
    assertEquals(5L << 22, g.firstIdAt(1005));
    long id = g.nextId();
    assertTrue(g.firstIdAt(1005) <= id && id < g.firstIdAt(Instant.ofEpochMilli(1006)));
    assertThrows(EntityException.class, () -> g.firstIdAt(999));
  }

  @Test
  void generationVector() {
    JsonNode gen = VECTORS.get("generation");
    Iterator<JsonNode> ticks = gen.get("clock").iterator();
    Iterator<JsonNode> starts = gen.get("sequence_starts").iterator();
    Entity g =
        Entity.builder()
            .node(gen.get("node").asInt())
            .clock(() -> ticks.next().asLong())
            .sequenceStart(() -> starts.next().asInt())
            .build();
    List<String> expected = new ArrayList<>();
    gen.get("values").forEach(n -> expected.add(n.asText()));
    List<String> actual = new ArrayList<>();
    for (int i = 0; i < expected.size(); i++) {
      actual.add(Long.toString(g.nextId()));
    }
    assertEquals(expected, actual);
    assertFalse(ticks.hasNext());
    assertFalse(starts.hasNext(), "each start drawn exactly once per new millisecond");
  }
}
