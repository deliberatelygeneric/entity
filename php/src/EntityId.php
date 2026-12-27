<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/**
 * Pragmatic, friendly and efficient unique identifiers.
 *
 *     EntityId::generate('user');   // "user_0JEZkG9znAe"
 *     EntityId::secret('api_key');  // "api_key_0JEZkG9znAgIaN1PBXkdEQE4FsRcXKZv1"
 *     EntityId::nextId();           // 260387289985089536, for a BIGINT primary key
 *
 * These share a default generator, created on first use. For a fixed node, a
 * custom epoch or a test clock, create a {@see Generator}.
 */
final class EntityId
{
    /** 2025-01-01T00:00:00Z in Unix milliseconds. */
    public const DEFAULT_EPOCH = 1_735_689_600_000;
    public const MAX_VALUE = PHP_INT_MAX;
    public const MAX_NODE = 1023;

    private static ?Generator $default = null;

    private function __construct() {}

    /** A new ID from the default generator, such as "user_0JEZkG9znAe". */
    public static function generate(string $prefix): string
    {
        return self::default()->generate($prefix);
    }

    /** A new secret ID from the default generator. See {@see Generator::secret()}. */
    public static function secret(string $prefix): string
    {
        return self::default()->secret($prefix);
    }

    /** A new raw integer from the default generator. */
    public static function nextId(): int
    {
        return self::default()->nextId();
    }

    /** Renders a stored 63-bit integer as an ID string. */
    public static function encode(string $prefix, int $value): string
    {
        Codec::checkPrefix($prefix);
        if ($value < 0) {
            throw new EntityException("value out of range: $value", ErrorCode::InvalidValue);
        }

        return Codec::format($prefix, $value);
    }

    /**
     * The integer inside an ID of the type $prefix: the inverse of encode().
     *
     * Use it for an ID you were sent. Another type, a malformed ID and a secret
     * ID all throw with ErrorCode::InvalidId, so each integer has exactly one
     * accepted text. $prefix is hidden from stack traces too, because with the
     * arguments swapped it is the ID.
     */
    public static function decode(#[\SensitiveParameter] string $prefix, #[\SensitiveParameter] string $id): int
    {
        if (!Codec::isValidPrefix($prefix)) {
            throw new EntityException('invalid prefix, expected decode(prefix, id)', ErrorCode::InvalidPrefix);
        }
        $decoded = Codec::decode($id);
        if (is_string($decoded)) {
            throw new EntityException($decoded, ErrorCode::InvalidId);
        }
        [$found, $value, $secret] = $decoded;
        if ($found !== $prefix) {
            throw new EntityException('ID has a different prefix', ErrorCode::InvalidId);
        }
        if ($secret) {
            throw new EntityException('expected a normal ID, got a secret ID', ErrorCode::InvalidId);
        }

        return $value;
    }

    /** Decodes an ID using the default epoch. */
    public static function parse(#[\SensitiveParameter] string $id): Parsed
    {
        return Codec::parse($id, self::DEFAULT_EPOCH);
    }

    /** Whether $id is a well-formed ID, and has $prefix if given. Never throws. */
    public static function isValid(#[\SensitiveParameter] mixed $id, ?string $prefix = null): bool
    {
        return Codec::isValid($id, $prefix);
    }

    /**
     * The smallest integer an ID created at $time could have, for querying a
     * time range on the primary key:
     *
     *     WHERE id >= firstIdAt($from) AND id < firstIdAt($to)
     *
     * $time is a date, floored to the millisecond, or Unix milliseconds. A time
     * the default epoch can't represent is an error.
     */
    public static function firstIdAt(\DateTimeInterface|int $time): int
    {
        return Codec::firstIdAt($time, self::DEFAULT_EPOCH);
    }

    private static function default(): Generator
    {
        return self::$default ??= new Generator();
    }
}
