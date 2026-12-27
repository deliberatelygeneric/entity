<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/**
 * The last timestamp and sequence issued for one node.
 *
 * @internal
 */
final class Counter
{
    /** @var array<string, self> */
    private static array $shared = [];

    public int $last = -1;
    public int $sequence = 0;

    /**
     * The counter for a node and epoch. Generators that share a node share its counter as well, so they never repeat
     * each other's IDs. Entries stay for good: a generator created later must carry on from where the last one stopped.
     */
    public static function shared(int $node, int $epoch): self
    {
        return self::$shared["$epoch:$node"] ??= new self();
    }
}
