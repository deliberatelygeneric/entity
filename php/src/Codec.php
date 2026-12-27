<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/**
 * Encoding, decoding and validation shared by the public API.
 *
 * IDs are marked as sensitive, because PHP's stack traces include arguments.
 *
 * @internal
 */
final class Codec
{
    public const ALPHABET = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
    public const MAX_TIMESTAMP = (1 << 41) - 1;
    public const MAX_SEQUENCE = 4095;
    public const BODY_LENGTH = 11;
    public const SECRET_LENGTH = 22;

    private const PREFIX_CHARACTERS = 'abcdefghijklmnopqrstuvwxyz0123456789_';
    private const MAX_PREFIX_LENGTH = 32;
    private const MAX_BODY = 'AzL8n0Y58m7'; // 2^63 - 1

    public static function isValidPrefix(#[\SensitiveParameter] string $prefix): bool
    {
        $length = strlen($prefix);

        return $length > 0
            && $length <= self::MAX_PREFIX_LENGTH
            && strspn($prefix, self::PREFIX_CHARACTERS) === $length
            && $prefix[0] >= 'a' // digits and "_" sort before letters
            && $prefix[$length - 1] !== '_'
            && !str_contains($prefix, '__');
    }

    public static function checkPrefix(string $prefix): void
    {
        if (!self::isValidPrefix($prefix)) {
            throw new EntityException('invalid prefix: ' . self::quote($prefix), ErrorCode::InvalidPrefix);
        }
    }

    public static function format(string $prefix, int $value): string
    {
        $body = '00000000000';
        for ($i = self::BODY_LENGTH - 1; $value > 0; $i--) {
            $body[$i] = self::ALPHABET[$value % 62];
            $value = intdiv($value, 62);
        }

        return $prefix . '_' . $body;
    }

    /** Uniformly random base62 characters from the operating system's secure source. */
    public static function random62(int $length): string
    {
        $out = '';
        while (true) {
            foreach (unpack('C*', random_bytes($length + 8)) as $byte) {
                if ($byte < 248) { // 62 * 4: the rest would favour some characters
                    $out .= self::ALPHABET[$byte % 62];
                    if (strlen($out) === $length) {
                        return $out;
                    }
                }
            }
        }
    }

    /**
     * Returns [prefix, value, secret], or a string saying why the ID is
     * malformed. It never includes the input: with stray text after a secret
     * ID, even the "prefix" holds the secret.
     *
     * @return array{string, int, bool}|string
     */
    public static function decode(#[\SensitiveParameter] mixed $id): array|string
    {
        if (!is_string($id)) {
            return 'ID must be a string';
        }
        $separator = strrpos($id, '_');
        if ($separator === false) {
            return 'missing prefix separator in ID';
        }
        $prefix = substr($id, 0, $separator);
        if (!self::isValidPrefix($prefix)) {
            return 'invalid prefix in ID';
        }
        $body = substr($id, $separator + 1);
        $length = strlen($body);
        if ($length !== self::BODY_LENGTH && $length !== self::BODY_LENGTH + self::SECRET_LENGTH) {
            return 'invalid length in ID';
        }
        if (strspn($body, self::ALPHABET) !== $length) {
            return 'invalid character in ID';
        }
        // The alphabet is in ASCII order, so text compares like the number. Checked first: PHP would overflow to a float.
        if (strncmp($body, self::MAX_BODY, self::BODY_LENGTH) > 0) {
            return 'ID value overflows 63 bits';
        }

        $value = 0;
        for ($i = 0; $i < self::BODY_LENGTH; $i++) {
            $byte = ord($body[$i]);
            $value = $value * 62 + ($byte - ($byte < 58 ? 48 : ($byte < 91 ? 55 : 61)));
        }

        return [$prefix, $value, $length > self::BODY_LENGTH];
    }

    public static function parse(#[\SensitiveParameter] string $id, int $epoch): Parsed
    {
        $decoded = self::decode($id);
        if (is_string($decoded)) {
            throw new EntityException($decoded, ErrorCode::InvalidId);
        }
        [$prefix, $value, $secret] = $decoded;

        return new Parsed(
            prefix: $prefix,
            value: $value,
            timestamp: ($value >> 22) + $epoch,
            node: ($value >> 12) & EntityId::MAX_NODE,
            sequence: $value & self::MAX_SEQUENCE,
            secret: $secret,
        );
    }

    public static function isValid(#[\SensitiveParameter] mixed $id, ?string $prefix): bool
    {
        $decoded = self::decode($id);

        return is_array($decoded) && ($prefix === null || $decoded[0] === $prefix);
    }

    public static function firstIdAt(\DateTimeInterface|int $time, int $epoch): int
    {
        // Both parts are floored, also before 1970.
        $ms = is_int($time) ? $time : $time->getTimestamp() * 1000 + (int) $time->format('v');
        // Compared without subtracting, which could overflow to a float.
        if ($ms < $epoch || $ms > $epoch + self::MAX_TIMESTAMP) {
            throw new EntityException("time out of range for this epoch: $ms", ErrorCode::InvalidValue);
        }

        return ($ms - $epoch) << 22;
    }

    /** Text from outside, safe to show on one line. */
    public static function quote(string $text): string
    {
        return '"' . addcslashes($text, "\0..\37\"\\\177..\377") . '"';
    }
}
