<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity\Tests;

use DeliberatelyGeneric\Entity\Codec;
use DeliberatelyGeneric\Entity\EntityException;
use DeliberatelyGeneric\Entity\EntityId;
use DeliberatelyGeneric\Entity\ErrorCode;
use DeliberatelyGeneric\Entity\Generator;
use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;

final class GeneratorTest extends TestCase
{
    private const EPOCH = EntityId::DEFAULT_EPOCH;

    protected function tearDown(): void
    {
        putenv('ENTITY_NODE_ID');
    }

    private static function fixed(int $ms, int $node = 1, int $start = 0): Generator
    {
        return new Generator(node: $node, clock: fn() => $ms, sequenceStart: fn() => $start);
    }

    private static function stepping(int $node = 1): Generator
    {
        $ms = self::EPOCH;

        return new Generator(node: $node, clock: function () use (&$ms) { return ++$ms; });
    }

    private static function assertError(ErrorCode $code, callable $call): EntityException
    {
        try {
            $call();
        } catch (EntityException $error) {
            self::assertSame($code, $error->error);

            return $error;
        }
        self::fail("expected {$code->value}, but nothing was thrown");
    }

    /** Runs $call in a forked child and returns its value. */
    private static function inChild(callable $call): mixed
    {
        [$ours, $theirs] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
        $pid = pcntl_fork();
        if ($pid === 0) {
            fwrite($theirs, json_encode($call()));
            posix_kill(getmypid(), SIGKILL); // skips PHPUnit's shutdown handlers
        }
        fclose($theirs);
        $result = stream_get_contents($ours);
        pcntl_waitpid($pid, $status);

        return json_decode($result, true);
    }

    public function testShapes(): void
    {
        $a = EntityId::secret('api_key');
        $b = EntityId::secret('api_key');
        self::assertMatchesRegularExpression('/\Auser_[0-9A-Za-z]{11}\z/', EntityId::generate('user'));
        self::assertMatchesRegularExpression('/\Aapi_key_[0-9A-Za-z]{33}\z/', $a);
        self::assertNotSame(substr($a, -22), substr($b, -22));
        self::assertTrue(EntityId::parse($a)->secret);
        self::assertLessThan(EntityId::nextId(), EntityId::nextId() - 4096 * 1024);
        self::assertLessThan(5000, abs(EntityId::parse(EntityId::generate('x'))->timestamp - microtime(true) * 1000));
    }

    public function testSecretCharactersAreUniform(): void
    {
        $text = '';
        for ($i = 0; $i < 3000; $i++) {
            $text .= substr(EntityId::secret('k'), -22);
        }
        $counts = count_chars($text, 1);
        $expected = 3000 * 22 / 62;
        self::assertSame(Codec::ALPHABET, implode('', array_map(chr(...), array_keys($counts))));
        foreach ($counts as $count) {
            self::assertEqualsWithDelta($expected, $count, $expected * 0.2);
        }
    }

    public function testParseRoundTrip(): void
    {
        $g = self::fixed(self::EPOCH + 1_234_567, node: 77);
        $p = $g->parse($g->generate('order'));
        self::assertSame(['order', self::EPOCH + 1_234_567, 77, 0, false], [$p->prefix, $p->timestamp, $p->node, $p->sequence, $p->secret]);
        self::assertSame('2025-01-01T00:20:34.567+00:00', $p->time()->format(\DateTimeInterface::RFC3339_EXTENDED));
        self::assertSame('UTC', $p->time()->getTimezone()->getName());
    }

    public function testOverflowBorrowsWithoutBlocking(): void
    {
        $g = self::fixed(self::EPOCH + 5);
        $ids = array_map(fn() => $g->nextId(), range(0, 4096 * 3));
        $sorted = array_unique($ids);
        sort($sorted);
        self::assertSame($sorted, $ids);
        self::assertSame([8, 0], [end($ids) >> 22, end($ids) & 4095]);

        $g = self::fixed(self::EPOCH + 5, start: 4095);
        self::assertSame(4095, $g->nextId() & 4095);
        self::assertSame(6 << 22 | 1 << 12, $g->nextId());
    }

    public function testSequenceStartIsDrawnOncePerNewMillisecond(): void
    {
        $ms = self::EPOCH + 1;
        $calls = 0;
        $g = new Generator(
            node: 1,
            clock: function () use (&$ms) { return $ms; },
            sequenceStart: function () use (&$calls) { $calls++; return 4096 + 100; },
        );
        self::assertSame([100, 101, 102], array_map(fn() => $g->nextId() & 4095, range(1, 3)));
        $ms--; // backwards: no new draw
        self::assertSame(103, $g->nextId() & 4095);
        $ms += 2;
        self::assertSame(100, $g->nextId() & 4095);
        self::assertSame(2, $calls);
    }

    public function testDefaultStartsAreRandomAndIndependent(): void
    {
        $g = self::stepping();
        self::assertGreaterThan(2000, count(array_unique(array_map(fn() => $g->nextId() & 4095, range(1, 4000)))));

        mt_srand(1); // must not matter
        $a = self::stepping(5);
        mt_srand(1);
        $b = self::stepping(5);
        $same = 0;
        for ($i = 0; $i < 4096 * 5; $i++) {
            $same += $a->nextId() === $b->nextId() ? 1 : 0;
        }
        self::assertLessThan(30, $same); // about 5 expected
    }

    public function testGeneratorsWithOneNodeNeverRepeatEachOther(): void
    {
        $pair = [new Generator(node: 7), new Generator(node: 7)];
        $ids = array_map(fn($i) => $pair[$i % 2]->nextId(), range(1, 40_000));
        $sorted = array_unique($ids);
        sort($sorted);
        self::assertTrue($sorted === $ids); // not assertSame, which would print 40,000 lines
        // A generator with its own clock or start keeps to itself, so tests stay predictable.
        self::assertSame(self::fixed(self::EPOCH)->nextId(), self::fixed(self::EPOCH)->nextId());
    }

    public function testStringsSortInCreationOrder(): void
    {
        $ids = array_map(fn() => EntityId::generate('x'), range(1, 20_000));
        $sorted = array_unique($ids);
        sort($sorted, SORT_STRING);
        self::assertSame($sorted, $ids);
    }

    #[RequiresPhpExtension('pcntl')]
    #[RequiresPhpExtension('posix')]
    public function testForkedChildRedrawsRandomNodeAndStart(): void
    {
        $g = new Generator(clock: fn() => self::EPOCH + 5);
        $g->nextId();
        $children = array_map(fn() => self::inChild(fn() => [$g->node(), $g->nextId()]), range(1, 8));
        self::assertGreaterThan(4, count(array_unique(array_column($children, 0))));
        foreach ($children as [$node, $id]) {
            self::assertSame($node, $id >> 12 & 1023);
        }
        self::assertSame($g->node(), $g->nextId() >> 12 & 1023); // the parent is unchanged

        $explicit = new Generator(node: 9);
        self::assertSame(9, self::inChild(fn() => $explicit->nextId() >> 12 & 1023));
    }

    /** PHP's own kind of concurrency: several processes at once, each with its own node. */
    #[RequiresPhpExtension('pcntl')]
    #[RequiresPhpExtension('posix')]
    public function testProcessesWithTheirOwnNodeNeverShareAnId(): void
    {
        $pipes = [];
        foreach (range(1, 4) as $node) {
            [$ours, $theirs] = stream_socket_pair(STREAM_PF_UNIX, STREAM_SOCK_STREAM, 0);
            if (pcntl_fork() === 0) {
                $g = new Generator(node: $node);
                fwrite($theirs, implode(' ', array_map(fn() => $g->nextId(), range(1, 5000))));
                posix_kill(getmypid(), SIGKILL);
            }
            fclose($theirs);
            $pipes[] = $ours;
        }
        $ids = array_merge(...array_map(fn($pipe) => explode(' ', stream_get_contents($pipe)), $pipes));
        while (pcntl_wait($status) > 0);
        self::assertCount(20_000, $ids);
        self::assertCount(20_000, array_unique($ids));
    }

    public function testCustomEpoch(): void
    {
        $g = new Generator(node: 1, epoch: 1000, clock: fn() => 1005, sequenceStart: fn() => 0);
        $id = $g->nextId();
        self::assertSame(1005, $g->parse(EntityId::encode('x', $id))->timestamp);
        self::assertSame(5 << 22, $g->firstIdAt(1005));
        self::assertTrue($id >= $g->firstIdAt(1005) && $id < $g->firstIdAt(1006));
        self::assertError(ErrorCode::InvalidValue, fn() => $g->firstIdAt(999));
        self::assertError(ErrorCode::InvalidValue, fn() => $g->firstIdAt(PHP_INT_MIN));
        self::assertError(ErrorCode::InvalidValue, fn() => $g->firstIdAt(PHP_INT_MAX));
    }

    public function testClockLimits(): void
    {
        self::assertError(ErrorCode::ClockBeforeEpoch, fn() => self::fixed(self::EPOCH - 1)->nextId());
        self::assertError(ErrorCode::ClockBeforeEpoch, fn() => self::fixed(PHP_INT_MIN)->nextId());
        self::assertError(ErrorCode::Exhausted, fn() => self::fixed(self::EPOCH + (1 << 41))->nextId());
        $last = self::fixed(self::EPOCH + (1 << 41) - 1, node: 1023, start: 4095);
        self::assertSame(EntityId::MAX_VALUE, $last->nextId());
        self::assertError(ErrorCode::Exhausted, fn() => $last->nextId());
        self::assertError(ErrorCode::Exhausted, fn() => $last->nextId());
    }

    public function testBadOptions(): void
    {
        foreach ([-1, 1024, PHP_INT_MAX] as $node) {
            self::assertError(ErrorCode::InvalidNode, fn() => new Generator(node: $node));
        }
        $largest = PHP_INT_MAX - (1 << 41) + 1;
        foreach ([-1, $largest + 1, PHP_INT_MAX] as $epoch) {
            self::assertError(ErrorCode::InvalidEpoch, fn() => new Generator(node: 0, epoch: $epoch));
        }
        $g = new Generator(node: 1023, epoch: $largest, clock: fn() => PHP_INT_MAX, sequenceStart: fn() => 4095);
        self::assertSame(PHP_INT_MAX, $g->parse($g->generate('x'))->timestamp);
    }

    public function testNodeFromEnvironment(): void
    {
        foreach (['0' => 0, '1023' => 1023, '0007' => 7] as $raw => $node) {
            putenv("ENTITY_NODE_ID=$raw");
            self::assertSame($node, (new Generator())->node());
        }
        self::assertSame(9, (new Generator(node: 9))->node());
        foreach (['abc', '-1', '1024', '00001', ' 1', '1.0', "1\n", "\u{661}", "\xff", '1e2', "\x7f"] as $raw) {
            putenv("ENTITY_NODE_ID=$raw");
            $error = self::assertError(ErrorCode::InvalidNode, fn() => new Generator());
            self::assertTrue(ctype_print($error->getMessage()), 'control characters are escaped');
        }
        foreach (['ENTITY_NODE_ID', 'ENTITY_NODE_ID='] as $unset) {
            putenv($unset);
            $nodes = array_map(fn() => (new Generator())->node(), range(1, 200));
            self::assertTrue(min($nodes) >= 0 && max($nodes) <= 1023);
            self::assertGreaterThan(100, count(array_unique($nodes)));
        }
    }

    public function testBadInput(): void
    {
        self::assertError(ErrorCode::InvalidValue, fn() => EntityId::encode('x', -1));
        foreach ([null, 1, 1.5, [], new \stdClass(), "user_0000000000\u{ff11}", "\xff_00000000000", "user_00000000000\n", "user_0000000000\0"] as $id) {
            self::assertFalse(EntityId::isValid($id));
            self::assertFalse(EntityId::isValid($id, 'user'));
        }
        $error = self::assertError(ErrorCode::InvalidPrefix, fn() => EntityId::generate("us\n\u{435}r"));
        self::assertTrue(ctype_print($error->getMessage()));
        self::assertInstanceOf(\InvalidArgumentException::class, $error);
    }

    /** PHP records arguments in stack traces, which end up in logs and error trackers. */
    public function testARejectedSecretStaysOutOfTheStackTrace(): void
    {
        $before = ini_set('zend.exception_ignore_args', '0');
        $secret = 'bad prefix_' . str_repeat('S3cretS3cre', 3);
        try {
            foreach ([EntityId::parse(...), (new Generator(node: 1))->parse(...)] as $parse) {
                $trace = array_filter(
                    self::assertError(ErrorCode::InvalidId, fn() => $parse($secret))->getTrace(),
                    fn(array $frame) => str_starts_with($frame['class'] ?? '', 'DeliberatelyGeneric\Entity\\') && !str_contains($frame['class'], 'Tests'),
                );
                self::assertNotEmpty($trace);
                self::assertStringNotContainsString('S3cret', print_r($trace, true));
            }
        } finally {
            ini_set('zend.exception_ignore_args', $before);
        }
    }

    public function testGeneratorsCannotBeCopied(): void
    {
        foreach ([fn($g) => clone $g, fn($g) => serialize($g)] as $copy) {
            try {
                $copy(self::fixed(self::EPOCH));
                self::fail('copied');
            } catch (\LogicException $error) {
                self::assertStringContainsString("can't be", $error->getMessage());
            }
        }
    }

    public function testBadClocksAndStartsThrowEntityErrors(): void
    {
        foreach ([null, '1', NAN, INF, -INF, 1e30] as $bad) {
            self::assertError(ErrorCode::InvalidValue, fn() => (new Generator(node: 1, clock: fn() => $bad))->nextId());
            self::assertError(ErrorCode::InvalidValue, fn() => (new Generator(node: 1, sequenceStart: fn() => $bad))->nextId());
        }
    }

    public function testFractionalClocksAreFloored(): void
    {
        self::assertSame(5, (new Generator(node: 1, clock: fn() => self::EPOCH + 5.9))->nextId() >> 22);
    }
}
