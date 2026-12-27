# frozen_string_literal: true

require "json"
require "minitest/autorun"
require "entityid"

# Shared cross-language vectors from spec/vectors.json.
class VectorsTest < Minitest::Test
  VECTORS = JSON.parse(File.read(File.expand_path("../../spec/vectors.json", __dir__)))

  def each_vector(key)
    refute_empty VECTORS.fetch(key)
    VECTORS.fetch(key).each { |v| yield v }
  end

  def test_header
    assert_equal 1, VECTORS["version"]
    assert_equal EntityId::DEFAULT_EPOCH, VECTORS["epoch"]
    assert_equal EntityId::MAX_VALUE, Integer(VECTORS["max_value"])
  end

  def test_valid
    each_vector("valid") do |v|
      p = EntityId.parse(v["id"])
      want = [v["prefix"], Integer(v["value"]), v["timestamp"], v["node"], v["sequence"], v["secret"]]
      assert_equal want, [p.prefix, p.value, p.timestamp, p.node, p.sequence, p.secret?]
      assert EntityId.valid?(v["id"])
      assert EntityId.valid?(v["id"], v["prefix"])
      refute EntityId.valid?(v["id"], "other")
      assert_equal v["id"], EntityId.encode(v["prefix"], p.value) unless v["secret"]
    end
  end

  def test_decode
    each_vector("valid") do |v|
      assert_equal Integer(v["value"]), EntityId.decode(v["prefix"], v["id"]) unless v["secret"]
    end
    each_vector("decode_errors") do |v|
      error = assert_raises(EntityId::Error, v["reason"]) { EntityId.decode(v["prefix"], v["id"]) }
      assert_equal v["error"], error.code.to_s, v["reason"]
      refute_includes error.full_message, "0JEZkG9znA"
    end
    assert_equal :invalid_prefix, assert_raises(EntityId::Error) { EntityId.decode(:user, "user_0JEZkG9znAe") }.code
    assert_equal :invalid_id, assert_raises(EntityId::Error) { EntityId.decode("user", nil) }.code
  end

  def test_invalid
    each_vector("invalid") do |id|
      error = assert_raises(EntityId::Error, id) { EntityId.parse(id) }
      refute_includes error.full_message, "0123456789ABCDEFGHIJ"
      refute EntityId.valid?(id), id
    end
  end

  def test_invalid_prefixes
    g = EntityId::Generator.new(node: 0)
    each_vector("invalid_prefixes") do |prefix|
      [-> { g.generate(prefix) }, -> { g.secret(prefix) }, -> { EntityId.encode(prefix, 1) }].each do |call|
        assert_equal :invalid_prefix, assert_raises(EntityId::Error, &call).code
      end
    end
  end

  def test_base62
    each_vector("base62") do |v|
      assert_equal "x_#{v["encoded"]}", EntityId.encode("x", Integer(v["value"]))
      assert_equal Integer(v["value"]), EntityId.parse("x_#{v["encoded"]}").value
    end
  end

  def test_first_ids
    each_vector("first_ids") do |v|
      ms = v["timestamp"]
      value = EntityId.first_id_at(ms)
      assert_equal Integer(v["value"]), value
      p = EntityId.parse(EntityId.encode("x", value))
      assert_equal [ms, 0, 0], [p.timestamp, p.node, p.sequence]
      assert_equal value, EntityId.first_id_at(p.time)
      assert_equal value, EntityId.first_id_at(p.time + Rational(999, 1_000_000)) # floored
    end
    each_vector("invalid_timestamps") do |ms|
      assert_equal :invalid_value, assert_raises(EntityId::Error) { EntityId.first_id_at(ms) }.code
    end
  end

  def test_generation
    gen = VECTORS["generation"]
    clock = gen["clock"].dup
    starts = gen["sequence_starts"].dup
    g = EntityId::Generator.new(node: gen["node"], clock: -> { clock.shift }, sequence_start: -> { starts.shift })
    assert_equal(gen["values"], gen["values"].map { g.next_id.to_s })
    assert_empty clock
    assert_empty starts
  end
end
