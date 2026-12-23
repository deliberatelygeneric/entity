# entityid (Ruby)

The Ruby implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

## Install

entityid isn't on RubyGems yet. Install it from GitHub by adding this to your `Gemfile`, then run `bundle install`:

```ruby
gem "entityid", git: "https://github.com/deliberatelygeneric/entity", tag: "v1.2.0", glob: "ruby/*.gemspec"
```

Without Bundler, build the gem yourself:

```sh
git clone --depth 1 --branch v1.2.0 https://github.com/deliberatelygeneric/entity
cd entity/ruby && gem build entityid.gemspec && gem install ./entityid-*.gem
```

## Usage

```ruby
require "entityid"

EntityId.generate("user")            # => "user_0JEZkG9znAe"
EntityId.secret("api_key")           # => "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"
EntityId.next_id                     # => 260387289985089536, for a BIGINT primary key
EntityId.encode("user", 260387289985089536) # => "user_0JEZkG9znAe"

id = EntityId.parse("org_09lnvBHUweI")
id.prefix                            # => "org"
id.value                             # => 132271570944028714
id.time                              # => 2026-01-01 00:00:00 UTC
id.secret?                           # => false

EntityId.valid?("user_0JEZkG9znAe", "user") # => true
```

`first_id_at` turns a time into the smallest ID it could have, so you can query by creation time on the primary key:

```ruby
User.where(id: EntityId.first_id_at(1.day.ago)..)
```

To choose a node or a test clock, create your own generator and share it:

```ruby
IDS = EntityId::Generator.new(node: 7)

# The same IDs on every run, for tests
ids = EntityId::Generator.new(node: 1, clock: -> { 1767225600000 }, sequence_start: -> { 0 })
ids.generate("user")                 # => "user_09lnvBHUqFE"
```

- The node comes from `node:`, else `ENTITY_NODE_ID`, else a random value. An invalid `ENTITY_NODE_ID` is an
  error on first use.
- **Forking servers** (Puma, Unicorn): each worker picks its own random node after the fork. A node set explicitly or
  through `ENTITY_NODE_ID` is shared by every worker, so leave it unset or create a generator per worker. See
  [Can two IDs ever be the same?](https://github.com/deliberatelygeneric/entity#can-two-ids-ever-be-the-same)
- Failures raise `EntityId::Error` (an `ArgumentError`) with a `code` such as `:invalid_id`. Messages never contain
  the ID being parsed.
- Prefixes are strings, not symbols: `valid?(id, :user)` is always false.
- `valid?` accepts normal and secret IDs. Check `secret?` where only one kind is allowed.
- In a Ractor, create your own `EntityId::Generator`: the default one can't be shared between Ractors.
- Thread-safe, no dependencies beyond the standard library, ships RBS types. Needs Ruby 3.3 or newer.

## Development

```sh
rake test
ruby -Ilib bench/bench.rb
```

Licensed under Apache-2.0.
