<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/**
 * An Entity ID generator. Share one per process. It never blocks: if a
 * millisecond runs out of sequence numbers or the clock moves back, it borrows
 * the next one. Generators in one process with the same node and epoch share a
 * counter, so they never repeat each other's IDs, unless one has its own clock
 * or sequence start.
 *
 * After a fork (pcntl_fork) the child picks a new random node and sequence
 * start. A node set explicitly, or through ENTITY_NODE_ID, stays the same.
 */
final class Generator
{
    private int $node;
    private readonly bool $randomNode;
    private Counter $counter;
    private int $pid;

    /**
     * @param int|null $node 0-1023. Defaults to ENTITY_NODE_ID, else a random value.
     * @param int $epoch Custom epoch in Unix milliseconds.
     * @param (\Closure(): (int|float))|null $clock Returns the current Unix time in milliseconds. Fractions are floored.
     * @param (\Closure(): (int|float))|null $sequenceStart Returns where the sequence starts in each new millisecond
     *                                                      (low 12 bits used). Mainly for tests.
     */
    public function __construct(
        ?int $node = null,
        public readonly int $epoch = EntityId::DEFAULT_EPOCH,
        private readonly ?\Closure $clock = null,
        private readonly ?\Closure $sequenceStart = null,
    ) {
        $node ??= self::nodeFromEnvironment();
        if ($node !== null && ($node < 0 || $node > EntityId::MAX_NODE)) {
            throw new EntityException("node must be 0-1023, got $node", ErrorCode::InvalidNode);
        }
        if ($epoch < 0 || $epoch > PHP_INT_MAX - Codec::MAX_TIMESTAMP) {
            throw new EntityException("epoch is negative or too large: $epoch", ErrorCode::InvalidEpoch);
        }
        $this->randomNode = $node === null;
        $this->node = $node ?? 0;
        $this->reseed();
    }

    /** This generator's node (0-1023). */
    public function node(): int
    {
        if ($this->pid !== getmypid()) {
            $this->reseed();
        }

        return $this->node;
    }

    /** The next raw 63-bit integer, ideal for a BIGINT primary key. */
    public function nextId(): int
    {
        if ($this->pid !== getmypid()) {
            $this->reseed();
        }
        $now = $this->clock === null
            ? intdiv((int) round(microtime(true) * 1e6), 1000) // whole microseconds first: 1.694 * 1000 can be 1693.99...
            : self::whole(($this->clock)(), 'clock');
        if ($now < $this->epoch) {
            throw new EntityException('clock is before the epoch', ErrorCode::ClockBeforeEpoch);
        }
        $now -= $this->epoch;

        $last = $this->counter->last;
        if ($now > $last) {
            $last = $now;
            $sequence = Codec::MAX_SEQUENCE & ($this->sequenceStart === null
                ? random_int(0, Codec::MAX_SEQUENCE)
                : self::whole(($this->sequenceStart)(), 'sequenceStart'));
        } elseif (($sequence = $this->counter->sequence + 1) > Codec::MAX_SEQUENCE) {
            $last++;
            $sequence = 0;
        }
        // Checked before saving, so a failed call leaves the state as it was.
        if ($last > Codec::MAX_TIMESTAMP) {
            throw new EntityException('timestamp space exhausted for this epoch', ErrorCode::Exhausted);
        }
        $this->counter->last = $last;
        $this->counter->sequence = $sequence;

        return ($last << 22) | ($this->node << 12) | $sequence;
    }

    /** A new ID such as "user_0JEZkG9znAe". */
    public function generate(string $prefix): string
    {
        Codec::checkPrefix($prefix);

        return Codec::format($prefix, $this->nextId());
    }

    /**
     * A new ID with 22 extra cryptographically random characters (about 131
     * bits), for API keys, invite links and other bearer tokens.
     */
    public function secret(string $prefix): string
    {
        return $this->generate($prefix) . Codec::random62(Codec::SECRET_LENGTH);
    }

    /** Decodes an ID using this generator's epoch. */
    public function parse(#[\SensitiveParameter] string $id): Parsed
    {
        return Codec::parse($id, $this->epoch);
    }

    /** Whether $id is a well-formed ID, and has $prefix if given. Never throws. */
    public function isValid(#[\SensitiveParameter] mixed $id, ?string $prefix = null): bool
    {
        return Codec::isValid($id, $prefix);
    }

    /** Like {@see EntityId::firstIdAt()}, using this generator's epoch. */
    public function firstIdAt(\DateTimeInterface|int $time): int
    {
        return Codec::firstIdAt($time, $this->epoch);
    }

    /** A copy would repeat the original's IDs. */
    public function __clone()
    {
        throw new \LogicException("a generator can't be copied: share it, or create another with its own node");
    }

    public function __serialize(): array
    {
        throw new \LogicException("a generator can't be serialized: create another one instead");
    }

    /** Sets up everything a forked child must not share with its parent. */
    private function reseed(): void
    {
        if ($this->randomNode) {
            $this->node = random_int(0, EntityId::MAX_NODE);
        }
        if ($this->randomNode || !isset($this->counter)) {
            // With its own clock or start, a generator keeps to itself, so tests stay predictable.
            $this->counter = $this->clock === null && $this->sequenceStart === null
                ? Counter::shared($this->node, $this->epoch)
                : new Counter();
        }
        $this->pid = getmypid(); // last, so a failure above is retried
    }

    private static function whole(mixed $number, string $name): int
    {
        if (is_int($number)) {
            return $number;
        }
        if (is_float($number) && abs($number) < 2 ** 63) { // false for NAN and INF
            return (int) floor($number);
        }
        throw new EntityException("$name must return a whole number, got " . get_debug_type($number), ErrorCode::InvalidValue);
    }

    private static function nodeFromEnvironment(): ?int
    {
        $raw = getenv('ENTITY_NODE_ID');
        if ($raw === false || $raw === '') {
            return null;
        }
        if (strlen($raw) <= 4 && strspn($raw, '0123456789') === strlen($raw) && (int) $raw <= EntityId::MAX_NODE) {
            return (int) $raw;
        }
        throw new EntityException('ENTITY_NODE_ID must be 0-1023, got ' . Codec::quote($raw), ErrorCode::InvalidNode);
    }
}
