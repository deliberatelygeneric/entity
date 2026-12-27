# frozen_string_literal: true

require "minitest/autorun"
require "entityid"

class GeneratorTest < Minitest::Test
  EPOCH = EntityId::DEFAULT_EPOCH

  def fixed(ms, node: 1, start: -> { 0 })
    EntityId::Generator.new(node: node, clock: -> { ms }, sequence_start: start)
  end

  def stepping(node: 1)
    ms = EPOCH
    EntityId::Generator.new(node: node, clock: -> { ms += 1 })
  end

  def code(&block) = assert_raises(EntityId::Error, &block).code

  def with_env(value)
    saved = ENV.fetch("ENTITY_NODE_ID", nil)
    ENV["ENTITY_NODE_ID"] = value
    yield
  ensure
    ENV["ENTITY_NODE_ID"] = saved
  end

  # Runs the block in a forked child and returns its value.
  def in_child
    reader, writer = IO.pipe
    pid = fork do
      reader.close
      writer.write(Marshal.dump(yield))
      writer.close
      exit!(0)
    end
    writer.close
    result = Marshal.load(reader.read)
    Process.wait(pid)
    result
  end

  def test_shapes
    a = EntityId.secret("api_key")
    b = EntityId.secret("api_key")
    assert_match(/\Auser_[0-9A-Za-z]{11}\z/, EntityId.generate("user"))
    assert_match(/\Aapi_key_[0-9A-Za-z]{33}\z/, a)
    refute_equal a[-22..], b[-22..]
    assert_predicate EntityId.parse(a), :secret?
    assert_operator EntityId.next_id, :<, EntityId.next_id
  end

  def test_secret_characters_are_uniform
    counts = Hash.new(0)
    3000.times { EntityId.secret("k")[-22..].each_char { |c| counts[c] += 1 } }
    expected = 3000 * 22 / 62.0
    assert_equal EntityId::ALPHABET.chars, counts.keys.sort
    counts.each_value { |n| assert_in_delta expected, n, expected * 0.2 }
  end

  def test_parse_round_trip
    g = fixed(EPOCH + 1_234_567, node: 77)
    p = g.parse(g.generate("order"))
    assert_equal ["order", EPOCH + 1_234_567, 77, 0, false], [p.prefix, p.timestamp, p.node, p.sequence, p.secret?]
    assert_equal Time.at(0, EPOCH + 1_234_567, :millisecond), p.time
    assert_predicate p.time, :utc?
  end

  def test_overflow_borrows_without_blocking
    g = fixed(EPOCH + 5)
    ids = Array.new((4096 * 3) + 1) { g.next_id }
    assert_equal ids.uniq.sort, ids
    assert_equal [8, 0], [ids.last >> 22, ids.last & 4095]
    g = fixed(EPOCH + 5, start: -> { 4095 })
    assert_equal 4095, g.next_id & 4095
    assert_equal 6 << 22 | 1 << 12, g.next_id
  end

  def test_sequence_start_is_drawn_once_per_new_millisecond
    ms = EPOCH + 1
    calls = 0
    start = lambda {
      calls += 1
      4096 + 100
    }
    g = EntityId::Generator.new(node: 1, clock: -> { ms }, sequence_start: start)
    assert_equal([100, 101, 102], Array.new(3) { g.next_id & 4095 })
    ms -= 1 # backwards: no new draw
    assert_equal 103, g.next_id & 4095
    ms += 2
    assert_equal 100, g.next_id & 4095
    assert_equal 2, calls
  end

  def test_default_starts_are_random_and_independent
    g = stepping
    starts = Array.new(4000) { g.next_id & 4095 }
    assert_operator starts.uniq.size, :>, 2000
    a = stepping(node: 5)
    b = stepping(node: 5)
    assert_operator (4096 * 5).times.count { a.next_id == b.next_id }, :<, 30 # about 5 expected
  end

  def test_generators_with_one_node_never_repeat_each_other
    pair = Array.new(2) { EntityId::Generator.new(node: 7) }
    ids = Array.new(40_000) { |i| pair[i % 2].next_id }
    assert_equal ids.uniq.sort, ids
    # A generator with its own clock or start keeps to itself, so tests stay predictable.
    assert_equal fixed(EPOCH).next_id, fixed(EPOCH).next_id
  end

  def test_threads_with_their_own_generators_never_share_an_id
    ids = Array.new(8) { Thread.new { EntityId::Generator.new(node: 8).then { |g| Array.new(5000) { g.next_id } } } }
    assert_equal 40_000, ids.flat_map(&:value).uniq.size
  end

  def test_every_millisecond_reads_fresh_random_bytes
    # State kept in memory would be repeated by every process restored from one snapshot.
    g = stepping
    g.next_id
    original = SecureRandom.method(:random_number)
    SecureRandom.define_singleton_method(:random_number) { |*| 0xABC }
    assert_equal [0xABC] * 3, Array.new(3) { g.next_id & 4095 }
  ensure
    SecureRandom.define_singleton_method(:random_number, original) if original
  end

  def test_strings_sort_in_creation_order
    ids = Array.new(20_000) { EntityId.generate("x") }
    assert_equal ids.uniq.sort, ids
  end

  def test_threads_never_share_an_id
    g = EntityId::Generator.new(node: 1)
    ids = Array.new(8) { Thread.new { Array.new(5000) { g.next_id } } }.map(&:value)
    ids.each { |mine| assert_equal mine.sort, mine }
    assert_equal 40_000, ids.flatten.uniq.size
  end

  def test_forked_child_redraws_random_node_and_start
    skip "no fork here" unless Process.respond_to?(:fork)
    with_env(nil) do
      g = EntityId::Generator.new(clock: -> { EPOCH + 5 })
      g.next_id
      children = Array.new(8) { in_child { [g.node, g.next_id] } }
      nodes = children.map(&:first)
      assert_operator nodes.uniq.size, :>, 4
      refute(nodes.all?(g.node))
      children.each { |node, id| assert_equal node, (id >> 12) & 1023 }
      assert_equal g.node, (g.next_id >> 12) & 1023 # the parent is unchanged

      explicit = EntityId::Generator.new(node: 9)
      assert_equal 9, in_child { explicit.next_id >> 12 & 1023 }
    end
  end

  def test_custom_epoch
    g = EntityId::Generator.new(node: 1, epoch: 1000, clock: -> { 1005 }, sequence_start: -> { 0 })
    id = g.next_id
    assert_equal 1005, g.parse(EntityId.encode("x", id)).timestamp
    assert_equal 5 << 22, g.first_id_at(1005)
    assert_includes g.first_id_at(1005)...g.first_id_at(1006), id
    assert_equal(:invalid_value, code { g.first_id_at(999) })
  end

  def test_first_id_at_rejects_other_types
    [nil, 1.5, "2026-01-01", Float::NAN].each { |t| assert_equal(:invalid_value, code { EntityId.first_id_at(t) }) }
  end

  def test_clock_limits
    assert_equal(:clock_before_epoch, code { fixed(EPOCH - 1).next_id })
    assert_equal(:exhausted, code { fixed(EPOCH + (1 << 41)).next_id })
    last = fixed(EPOCH + (1 << 41) - 1, node: 1023, start: -> { 4095 })
    assert_equal EntityId::MAX_VALUE, last.next_id
    2.times { assert_equal(:exhausted, code { last.next_id }) }
  end

  def test_bad_options
    [-1, 1024, 1.0, "1", true].each { |n| assert_equal(:invalid_node, code { EntityId::Generator.new(node: n) }) }
    [-1, 1.0, "0", nil].each { |e| assert_equal(:invalid_epoch, code { EntityId::Generator.new(node: 0, epoch: e) }) }
  end

  def test_node_from_env
    { "0" => 0, "1023" => 1023, "0007" => 7 }.each do |raw, node|
      with_env(raw) { assert_equal node, EntityId::Generator.new.node }
    end
    with_env("5") { assert_equal 9, EntityId::Generator.new(node: 9).node }
    ["abc", "-1", "1024", "00001", " 1", "1.0", "1\n", "\u0661", "\xff"].each do |raw|
      with_env(raw) { assert_equal(:invalid_node, code { EntityId::Generator.new }, raw.inspect) }
    end
    [nil, ""].each do |raw|
      with_env(raw) do
        nodes = Array.new(200) { EntityId::Generator.new.node }
        assert(nodes.all? { |n| n.between?(0, 1023) })
        assert_operator nodes.uniq.size, :>, 100
      end
    end
  end

  def test_bad_input
    [-1, EntityId::MAX_VALUE + 1, 1.0, "1", nil].each do |v|
      assert_equal(:invalid_value, code { EntityId.encode("x", v) })
    end
    [nil, 1, :user_00000000000, "user_0000000000\uff11", "\xff_00000000000", "user_00000000000".encode("UTF-16LE")].each do |id|
      assert_equal(:invalid_id, code { EntityId.parse(id) })
      refute EntityId.valid?(id)
    end
    [nil, :user, "\xff", "us\u0435r"].each { |p| assert_equal(:invalid_prefix, code { EntityId.generate(p) }) }
    assert_kind_of ArgumentError, assert_raises(EntityId::Error) { EntityId.parse("x") }
  end

  def test_generators_cannot_be_copied
    assert_raises(TypeError) { fixed(EPOCH).dup }
    assert_raises(TypeError) { fixed(EPOCH).clone }
  end

  def test_bad_clocks_and_starts_raise_entity_errors
    [nil, "1", Float::NAN, Float::INFINITY].each do |bad|
      [{ clock: -> { bad } }, { sequence_start: -> { bad } }].each do |options|
        error = assert_raises(EntityId::Error) { EntityId::Generator.new(node: 1, **options).next_id }
        assert_equal :invalid_value, error.code
      end
    end
  end

  def test_failed_reseed_after_fork_is_retried
    generator = EntityId::Generator.new
    generator.instance_variable_set(:@pid, -1) # as in a forked child
    original = SecureRandom.method(:random_number)
    calls = 0
    SecureRandom.define_singleton_method(:random_number) do |*args|
      (calls += 1) == 1 ? raise("no entropy") : original.call(*args)
    end
    assert_raises(RuntimeError) { generator.next_id }
    generator.next_id
    assert_operator calls, :>, 1
  ensure
    SecureRandom.define_singleton_method(:random_number, original) if original
  end

  def test_fractional_clocks_are_floored
    assert_equal 5, EntityId::Generator.new(node: 1, clock: -> { EPOCH + 5.9 }).next_id >> 22
  end

  def test_works_inside_a_ractor
    ractor = Ractor.new do
      [EntityId.encode("user", 5), EntityId::Generator.new(node: 7).secret("user")].map { |id| EntityId.parse(id).prefix }
    end
    assert_equal %w[user user], ractor.respond_to?(:value) ? ractor.value : ractor.take
  end

  def test_inspect_inside_a_clock
    generator = nil
    generator = EntityId::Generator.new(node: 1, clock: -> { generator.inspect && EPOCH })
    assert_equal 0, generator.next_id >> 22
    # Ruby inspects the generator for this message, while it holds its own lock.
    generator.instance_variable_set(:@pid, -1) # as in a forked child
    assert_raises(FrozenError) { generator.freeze.next_id }
  end

  def test_error_can_be_raised_like_any_other
    error = assert_raises(EntityId::Error) { raise EntityId::Error, "stubbed" }
    assert_equal ["stubbed", :invalid_id], [error.message, error.code]
  end

  def test_inspect
    assert_equal "#<EntityId::Generator node=1 epoch=#{EPOCH}>", fixed(EPOCH).inspect
  end
end
