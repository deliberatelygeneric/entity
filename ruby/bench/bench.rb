# frozen_string_literal: true

# ruby -Ilib bench/bench.rb
require "benchmark"
require "entityid"

N = 300_000
id = EntityId.generate("user")
key = EntityId.secret("api_key")
{
  "next_id" => -> { EntityId.next_id },
  "generate" => -> { EntityId.generate("user") },
  "secret" => -> { EntityId.secret("api_key") },
  "encode" => -> { EntityId.encode("user", 260_387_289_985_089_536) },
  "parse" => -> { EntityId.parse(id) },
  "parse(secret)" => -> { EntityId.parse(key) },
  "valid?" => -> { EntityId.valid?(id, "user") }
}.each do |name, call|
  seconds = Benchmark.realtime { N.times { call.call } }
  puts format("%-14s %12d ops/sec", name, N / seconds)
end
