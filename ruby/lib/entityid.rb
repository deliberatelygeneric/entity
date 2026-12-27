# frozen_string_literal: true

require "securerandom"
require_relative "entityid/version"

# Pragmatic, friendly and efficient unique identifiers.
#
#   EntityId.generate("user")   # => "user_0JEZkG9znAe"
#   EntityId.secret("api_key")  # => "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"
#   EntityId.next_id            # => 260387289985089536, for a BIGINT primary key
#
# These share a default generator, created on first use. For a fixed node, a
# custom epoch or a test clock, create an EntityId::Generator.
module EntityId
  ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
  DEFAULT_EPOCH = 1_735_689_600_000 # 2025-01-01T00:00:00Z in Unix milliseconds
  MAX_VALUE = (1 << 63) - 1
  MAX_NODE = 1023

  # Raised for invalid prefixes, malformed IDs and generator failures. Messages
  # never contain the ID being parsed, so a rejected secret can't reach the logs.
  class Error < ArgumentError
    # One of :invalid_prefix, :invalid_id, :invalid_value, :invalid_node,
    # :invalid_epoch, :clock_before_epoch or :exhausted.
    attr_reader :code

    def initialize(message = nil, code: :invalid_id)
      super(message)
      @code = code
    end
  end

  # The decoded parts of an Entity ID.
  Parsed = Data.define(:prefix, :value, :timestamp, :node, :sequence, :secret) do
    alias_method :secret?, :secret

    # Creation time in UTC.
    def time = Time.at(0, timestamp, :millisecond, in: "UTC")
  end

  # Encoding, decoding and validation shared by the public API.
  module Codec # :nodoc:
    BODY_LENGTH = 11
    SECRET_LENGTH = 22
    MAX_PREFIX_LENGTH = 32
    MAX_TIMESTAMP = (1 << 41) - 1
    MAX_SEQUENCE = 4095
    # \A and \z, because ^ and $ would accept extra lines.
    PREFIX = /\A[a-z][a-z0-9]*(?:_[a-z0-9]+)*\z/
    BODY = /\A[0-9A-Za-z]{11}(?:[0-9A-Za-z]{22})?\z/
    CHARS = ALPHABET.chars.each(&:freeze).freeze # strings too, so Ractors can use it
    PAIRS = CHARS.product(CHARS).map { |pair| pair.join.freeze }.freeze # two digits at a time
    DIGITS = CHARS.each_with_index.to_h { |char, i| [char.ord, i] }.freeze
    private_constant :CHARS

    module_function

    def valid_prefix?(prefix)
      prefix.is_a?(String) && prefix.length <= MAX_PREFIX_LENGTH && prefix.ascii_only? && prefix.match?(PREFIX)
    end

    def check_prefix(prefix)
      raise Error.new("invalid prefix: #{prefix.inspect}", code: :invalid_prefix) unless valid_prefix?(prefix)
    end

    def format(prefix, value)
      value, a = value.divmod(3844)
      value, b = value.divmod(3844)
      value, c = value.divmod(3844)
      value, d = value.divmod(3844)
      first, e = value.divmod(3844)
      "#{prefix}_#{CHARS[first]}#{PAIRS[e]}#{PAIRS[d]}#{PAIRS[c]}#{PAIRS[b]}#{PAIRS[a]}"
    end

    def random62(length)
      out = +""
      while out.length < length
        SecureRandom.random_bytes(length + 8).each_byte do |byte|
          next if byte >= 248 # 248 = 62 * 4: rejection sampling avoids modulo bias

          out << CHARS[byte % 62]
          break if out.length == length
        end
      end
      out
    end

    # Returns [prefix, value, secret], or a String saying why the ID is
    # malformed. It never includes the input: with stray text after a secret ID,
    # even the "prefix" holds the secret.
    def decode(id)
      return "ID must be a String" unless id.is_a?(String)
      return "invalid character in ID" unless id.ascii_only?

      prefix, separator, body = id.rpartition("_")
      return "missing prefix separator in ID" if separator.empty?
      return "invalid prefix in ID" unless valid_prefix?(prefix)
      return "invalid length or character in ID" unless body.match?(BODY)

      value = 0
      body.each_byte.first(BODY_LENGTH).each { |byte| value = (value * 62) + DIGITS[byte] }
      return "ID value overflows 63 bits" if value > MAX_VALUE

      [prefix, value, body.length > BODY_LENGTH]
    end

    def parse(id, epoch)
      prefix, value, secret = decoded = decode(id)
      raise Error.new(decoded, code: :invalid_id) if decoded.is_a?(String)

      Parsed.new(
        prefix: prefix, value: value, timestamp: (value >> 22) + epoch,
        node: (value >> 12) & MAX_NODE, sequence: value & MAX_SEQUENCE, secret: secret
      )
    end

    def valid?(id, prefix)
      decoded = decode(id)
      !decoded.is_a?(String) && (prefix.nil? || decoded.first == prefix)
    end

    def first_id_at(time, epoch)
      ms =
        case time
        when Integer then time
        when Time then (time.to_r * 1000).floor
        else raise Error.new("expected a Time or Integer Unix milliseconds, got #{time.inspect}", code: :invalid_value)
        end
      unless (ms - epoch).between?(0, MAX_TIMESTAMP)
        raise Error.new("time out of range for this epoch: #{time.inspect}", code: :invalid_value)
      end

      (ms - epoch) << 22
    end
  end
  private_constant :Codec

  # A thread-safe Entity ID generator. Share one per process. It never blocks:
  # if a millisecond runs out of sequence numbers or the clock moves back, it
  # borrows the next one.
  #
  # After a fork (Puma, Unicorn) the child picks a new random node and sequence
  # start. A node set explicitly, or through ENTITY_NODE_ID, stays the same.
  class Generator
    # The last timestamp and sequence issued for one node.
    Counter = Struct.new(:node, :last, :sequence, :mutex) do
      def self.start(node) = new(node, -1, 0, Mutex.new)
    end
    private_constant :Counter

    @counters = {}
    @counters_mutex = Mutex.new

    # Generators that share a node share its counter as well, so they never
    # repeat each other's IDs. Entries stay for good: a generator created later
    # must carry on from where the last one stopped. Ractors can't share memory,
    # so each one has its own counters.
    def self.shared_counter(node, epoch) # :nodoc:
      if defined?(Ractor) && Ractor.current != Ractor.main
        counters = (Ractor.current[:entityid_counters] ||= {})
        return counters[[node, epoch]] ||= Counter.start(node)
      end
      @counters_mutex.synchronize { @counters[[node, epoch]] ||= Counter.start(node) }
    end
    private_class_method :shared_counter

    # This generator's epoch in Unix milliseconds.
    attr_reader :epoch

    # node:: 0-1023. Defaults to ENTITY_NODE_ID, else a random value.
    # epoch:: Custom epoch in Unix milliseconds.
    # clock:: Callable returning the current Unix time in milliseconds. Fractions
    #         are floored.
    # sequence_start:: Callable returning where the sequence starts in each new
    #                  millisecond (low 12 bits used). Mainly for tests.
    def initialize(node: nil, epoch: DEFAULT_EPOCH, clock: nil, sequence_start: nil)
      node = node_from_env if node.nil?
      @random_node = node.nil?
      unless @random_node || (node.is_a?(Integer) && node.between?(0, MAX_NODE))
        raise Error.new("node must be an Integer 0-#{MAX_NODE}, got #{node.inspect}", code: :invalid_node)
      end
      unless epoch.is_a?(Integer) && epoch >= 0
        raise Error.new("epoch must be a non-negative Integer, got #{epoch.inspect}", code: :invalid_epoch)
      end

      @node = node
      @epoch = epoch
      @clock = clock
      @sequence_start = sequence_start
      @mutex = Mutex.new
      reseed
    end

    # A copy would repeat the original's IDs.
    def initialize_copy(_other)
      raise TypeError, "a generator can't be copied: share it, or create another with its own node"
    end

    # This generator's node (0-1023).
    def node = counter.node

    # The next raw 63-bit Integer, ideal for a BIGINT primary key.
    def next_id
      counter = self.counter
      counter.mutex.synchronize do
        now = (@clock ? whole(@clock.call, "clock") : Process.clock_gettime(Process::CLOCK_REALTIME, :millisecond)) - @epoch
        raise Error.new("clock is before the epoch", code: :clock_before_epoch) if now.negative?

        last = counter.last
        if now > last
          last = now
          sequence = (@sequence_start ? whole(@sequence_start.call, "sequence_start") : random_start) & Codec::MAX_SEQUENCE
        elsif (sequence = counter.sequence + 1) > Codec::MAX_SEQUENCE
          last += 1
          sequence = 0
        end
        # Checked before saving, so a failed call leaves the state as it was.
        raise Error.new("timestamp space exhausted for this epoch", code: :exhausted) if last > Codec::MAX_TIMESTAMP

        counter.last = last
        counter.sequence = sequence
        (last << 22) | (counter.node << 12) | sequence
      end
    end

    # A new ID such as "user_0JEZkG9znAe".
    def generate(prefix)
      Codec.check_prefix(prefix)
      Codec.format(prefix, next_id)
    end

    # A new ID with 22 extra cryptographically random characters (about 131
    # bits), for API keys, invite links and other bearer tokens.
    def secret(prefix)
      Codec.check_prefix(prefix)
      Codec.format(prefix, next_id) << Codec.random62(Codec::SECRET_LENGTH)
    end

    # Decodes an ID using this generator's epoch.
    def parse(id) = Codec.parse(id, @epoch)

    # Whether the ID is well-formed and has +prefix+ (a String), if given. Never raises.
    def valid?(id, prefix = nil) = Codec.valid?(id, prefix)

    # Like EntityId.first_id_at, using this generator's epoch.
    def first_id_at(time) = Codec.first_id_at(time, @epoch)

    # Takes no lock, so it is safe to call from a clock or while Ruby builds an
    # error message.
    def inspect = "#<#{self.class} node=#{@node} epoch=#{epoch}>"
    alias to_s inspect

    private

    # This generator's counter. A forked child must not share its parent's random node.
    def counter
      @mutex.synchronize { reseed if @pid != Process.pid } if @pid != Process.pid
      @counter
    end

    def reseed
      if @random_node || @counter.nil?
        @node = SecureRandom.random_number(MAX_NODE + 1) if @random_node
        # With its own clock or start, a generator keeps to itself, so tests stay predictable.
        own = @clock || @sequence_start
        @counter = own ? Counter.start(@node) : Generator.send(:shared_counter, @node, @epoch)
      end
      @pid = Process.pid # last, so a failure above is retried
    end

    # Read each time. Processes restored from one memory snapshot would all
    # repeat the output of a generator kept in memory.
    def random_start = SecureRandom.random_number(Codec::MAX_SEQUENCE + 1)

    def whole(number, name)
      return number.floor if number.is_a?(Numeric) && number.real? && number.finite?

      raise Error.new("#{name} returned #{number.inspect}, not a number", code: :invalid_value)
    end

    def node_from_env
      raw = ENV.fetch("ENTITY_NODE_ID", "")
      return if raw.empty?
      return raw.to_i if raw.ascii_only? && raw.match?(/\A[0-9]{1,4}\z/) && raw.to_i <= MAX_NODE

      raise Error.new("ENTITY_NODE_ID must be an integer 0-#{MAX_NODE}, got #{raw.inspect}", code: :invalid_node)
    end
  end

  @default_mutex = Mutex.new

  class << self
    # A new ID from the default generator, such as "user_0JEZkG9znAe".
    def generate(prefix) = default.generate(prefix)

    # A new secret ID from the default generator. See Generator#secret.
    def secret(prefix) = default.secret(prefix)

    # A new raw Integer from the default generator.
    def next_id = default.next_id

    # Renders a stored 63-bit Integer as an ID string.
    def encode(prefix, value)
      Codec.check_prefix(prefix)
      unless value.is_a?(Integer) && value.between?(0, MAX_VALUE)
        raise Error.new("value out of range: #{value.inspect}", code: :invalid_value)
      end

      Codec.format(prefix, value)
    end

    # The Integer inside an ID of the type +prefix+: the inverse of encode.
    #
    # Use it for an ID you were sent. Another type, a malformed ID and a secret
    # ID all raise an Error with the code :invalid_id, so each Integer has
    # exactly one accepted text.
    def decode(prefix, id)
      # Not echoed: with the arguments swapped, this is the ID.
      raise Error.new("invalid prefix, expected decode(prefix, id)", code: :invalid_prefix) unless Codec.valid_prefix?(prefix)

      found, value, secret = decoded = Codec.decode(id)
      raise Error.new(decoded, code: :invalid_id) if decoded.is_a?(String)
      raise Error.new("ID has a different prefix", code: :invalid_id) if found != prefix
      raise Error.new("expected a normal ID, got a secret ID", code: :invalid_id) if secret

      value
    end

    # Decodes an ID using the default epoch.
    def parse(id) = Codec.parse(id, DEFAULT_EPOCH)

    # Whether the ID is well-formed and has +prefix+ (a String), if given. Never raises.
    def valid?(id, prefix = nil) = Codec.valid?(id, prefix)

    # The smallest Integer an ID created at +time+ could have, for querying a
    # time range on the primary key:
    #
    #   where(id: EntityId.first_id_at(from)...EntityId.first_id_at(to))
    #
    # +time+ is a Time, floored to the millisecond, or Integer Unix
    # milliseconds. A time the default epoch can't represent is an error.
    def first_id_at(time) = Codec.first_id_at(time, DEFAULT_EPOCH)

    private

    def default
      @default || @default_mutex.synchronize { @default ||= Generator.new }
    end
  end
end
