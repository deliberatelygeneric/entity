<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity\Tests;

use DeliberatelyGeneric\Entity\EntityException;
use DeliberatelyGeneric\Entity\EntityId;
use DeliberatelyGeneric\Entity\ErrorCode;
use DeliberatelyGeneric\Entity\Generator;
use PHPUnit\Framework\TestCase;

/** Shared cross-language vectors from spec/vectors.json. */
final class VectorsTest extends TestCase
{
    private static array $vectors;

    public static function setUpBeforeClass(): void
    {
        self::$vectors = json_decode(file_get_contents(__DIR__ . '/../../spec/vectors.json'), true, flags: JSON_THROW_ON_ERROR);
    }

    private static function vectors(string $key): array
    {
        self::assertNotEmpty(self::$vectors[$key]);

        return self::$vectors[$key];
    }

    private static function error(callable $call): EntityException
    {
        try {
            $call();
        } catch (EntityException $error) {
            return $error;
        }
        self::fail('nothing was thrown');
    }

    public function testHeader(): void
    {
        self::assertSame(1, self::$vectors['version']);
        self::assertSame(EntityId::DEFAULT_EPOCH, self::$vectors['epoch']);
        self::assertSame((string) EntityId::MAX_VALUE, self::$vectors['max_value']);
    }

    public function testValid(): void
    {
        foreach (self::vectors('valid') as $v) {
            $p = EntityId::parse($v['id']);
            self::assertSame(
                [$v['prefix'], $v['value'], $v['timestamp'], $v['node'], $v['sequence'], $v['secret']],
                [$p->prefix, (string) $p->value, $p->timestamp, $p->node, $p->sequence, $p->secret],
            );
            self::assertTrue(EntityId::isValid($v['id']));
            self::assertTrue(EntityId::isValid($v['id'], $v['prefix']));
            self::assertFalse(EntityId::isValid($v['id'], 'other'));
            if (!$v['secret']) {
                self::assertSame($v['id'], EntityId::encode($v['prefix'], $p->value));
            }
        }
    }

    public function testDecode(): void
    {
        foreach (self::vectors('valid') as $v) {
            if (!$v['secret']) {
                self::assertSame($v['value'], (string) EntityId::decode($v['prefix'], $v['id']));
            }
        }
        foreach (self::vectors('decode_errors') as $v) {
            $error = self::error(fn() => EntityId::decode($v['prefix'], $v['id']));
            self::assertSame($v['error'] === 'invalid_prefix' ? ErrorCode::InvalidPrefix : ErrorCode::InvalidId, $error->error, $v['reason']);
            self::assertStringNotContainsString('0JEZkG9znA', (string) $error);
        }
    }

    public function testInvalid(): void
    {
        foreach (self::vectors('invalid') as $id) {
            $error = self::error(fn() => EntityId::parse($id));
            self::assertSame(ErrorCode::InvalidId, $error->error);
            self::assertStringNotContainsString('0123456789ABCDEFGHIJ', (string) $error);
            self::assertFalse(EntityId::isValid($id), $id);
        }
    }

    public function testInvalidPrefixes(): void
    {
        $g = new Generator(node: 0);
        foreach (self::vectors('invalid_prefixes') as $prefix) {
            foreach ([fn() => $g->generate($prefix), fn() => $g->secret($prefix), fn() => EntityId::encode($prefix, 1)] as $call) {
                self::assertSame(ErrorCode::InvalidPrefix, self::error($call)->error);
            }
        }
    }

    public function testBase62(): void
    {
        foreach (self::vectors('base62') as $v) {
            self::assertSame('x_' . $v['encoded'], EntityId::encode('x', (int) $v['value']));
            self::assertSame($v['value'], (string) EntityId::parse('x_' . $v['encoded'])->value);
        }
    }

    public function testFirstIds(): void
    {
        foreach (self::vectors('first_ids') as $v) {
            $value = EntityId::firstIdAt($v['timestamp']);
            self::assertSame($v['value'], (string) $value);
            $p = EntityId::parse(EntityId::encode('x', $value));
            self::assertSame([$v['timestamp'], 0, 0], [$p->timestamp, $p->node, $p->sequence]);
            self::assertSame($value, EntityId::firstIdAt($p->time()));
            self::assertSame($value, EntityId::firstIdAt($p->time()->modify('+999 microseconds'))); // floored
        }
        foreach (self::vectors('invalid_timestamps') as $ms) {
            self::assertSame(ErrorCode::InvalidValue, self::error(fn() => EntityId::firstIdAt($ms))->error);
        }
    }

    public function testGeneration(): void
    {
        ['node' => $node, 'clock' => $clock, 'sequence_starts' => $starts, 'values' => $values] = self::vectors('generation');
        $g = new Generator(
            node: $node,
            clock: function () use (&$clock) { return array_shift($clock); },
            sequenceStart: function () use (&$starts) { return array_shift($starts); },
        );
        self::assertSame($values, array_map(fn() => (string) $g->nextId(), $values));
        self::assertSame([[], []], [$clock, $starts]);
    }
}
