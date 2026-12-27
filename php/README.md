# entityid (PHP)

The PHP implementation of Entity: pragmatic, friendly and efficient unique IDs such as `user_0JEZkG9znAe`.
See the [main README](https://github.com/deliberatelygeneric/entity#readme) for the format and the other languages.

## Install

```sh
composer require deliberatelygeneric/entityid
```

## Usage

```php
use DeliberatelyGeneric\Entity\EntityId;

EntityId::generate('user');            // "user_0JEZkG9znAe"
EntityId::secret('api_key');           // "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"
EntityId::nextId();                    // 260387289985089536, for a BIGINT primary key
EntityId::encode('user', 260387289985089536); // "user_0JEZkG9znAe"
EntityId::decode('user', 'user_0JEZkG9znAe'); // 260387289985089536; any other type, or a secret ID, throws

$id = EntityId::parse('org_09lnvBHUweI');
$id->prefix;                           // "org"
$id->value;                            // 132271570944028714
$id->time();                           // DateTimeImmutable, 2026-01-01 00:00:00 UTC
$id->secret;                           // false

EntityId::isValid('user_0JEZkG9znAe', 'user'); // true
```

`firstIdAt` turns a time into the smallest ID it could have, so you can query by creation time on the primary key:

```php
$db->prepare('SELECT * FROM users WHERE id >= ?')->execute([EntityId::firstIdAt(new DateTime('-1 day'))]);
```

To choose a node or a test clock, create your own generator and share it:

```php
use DeliberatelyGeneric\Entity\Generator;

$ids = new Generator(node: 7);

// The same IDs on every run, for tests
$ids = new Generator(node: 1, clock: fn() => 1767225600000, sequenceStart: fn() => 0);
$ids->generate('user');                // "user_09lnvBHUqFE"
```

- **PHP-FPM and other servers that start afresh for each request:** the default generator lasts for one request, so
  every request picks its own random node. Leave `ENTITY_NODE_ID` unset there: all the workers would share it. At 10 new
  IDs a second, expect one duplicate every 2 to 3 years, so keep a `PRIMARY KEY` or `UNIQUE` constraint as always. To
  rule them out, [let PostgreSQL make the IDs](https://github.com/deliberatelygeneric/entity/tree/main/postgres#let-the-database-make-the-ids).
  See [Can two IDs ever be the same?](https://github.com/deliberatelygeneric/entity#can-two-ids-ever-be-the-same)
- **Long-running processes** (queue workers, FrankenPHP, Swoole, RoadRunner) keep their generator. After a `pcntl_fork`
  the child picks a new random node. A node set explicitly or through `ENTITY_NODE_ID` stays the same. Generators in one
  process that share a node share a counter too, so they never repeat each other's IDs, unless one has its own `clock` or
  `sequenceStart`.
- The node comes from `node:`, else `ENTITY_NODE_ID` (read with `getenv`), else a random value. An invalid
  `ENTITY_NODE_ID` is an error on first use.
- Failures throw `EntityException` (an `InvalidArgumentException`) whose `error` is an `ErrorCode` such as
  `ErrorCode::InvalidId`. Messages never contain the ID being parsed, and it is hidden from this library's stack frames.
- For an ID you were sent, use `decode`. `isValid` takes any value, and accepts normal and secret IDs: check
  `parse($id)->secret` where only one kind is allowed.
- Send raw integers to browsers as text (`encode`): they are too big for a JavaScript number.
- No dependencies and no required extensions. Needs 64-bit PHP 8.3 or newer.

## Development

From the top of the repository:

```sh
composer install
php/vendor/bin/phpunit -c php
php php/bench/bench.php
```

Licensed under Apache-2.0.
