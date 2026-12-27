<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/** The decoded parts of an Entity ID. */
final readonly class Parsed
{
    public function __construct(
        public string $prefix,
        /** The 63-bit integer. */
        public int $value,
        /** Creation time in Unix milliseconds. */
        public int $timestamp,
        public int $node,
        public int $sequence,
        public bool $secret,
    ) {}

    /** Creation time in UTC. */
    public function time(): \DateTimeImmutable
    {
        return (new \DateTimeImmutable('@' . intdiv($this->timestamp, 1000)))
            ->setTimezone(new \DateTimeZone('UTC'))
            ->modify('+' . $this->timestamp % 1000 . ' milliseconds');
    }
}
