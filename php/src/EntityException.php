<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/**
 * Thrown for invalid prefixes, malformed IDs and generator failures. Messages
 * never contain the ID being parsed, so a rejected secret can't reach the logs.
 */
final class EntityException extends \InvalidArgumentException
{
    public function __construct(string $message, public readonly ErrorCode $error = ErrorCode::InvalidId)
    {
        parent::__construct($message);
    }
}
