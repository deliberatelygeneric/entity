<?php

declare(strict_types=1);

namespace DeliberatelyGeneric\Entity;

/** Why an {@see EntityException} was thrown. */
enum ErrorCode: string
{
    case InvalidPrefix = 'invalid_prefix';
    case InvalidId = 'invalid_id';
    case InvalidValue = 'invalid_value';
    case InvalidNode = 'invalid_node';
    case InvalidEpoch = 'invalid_epoch';
    case ClockBeforeEpoch = 'clock_before_epoch';
    case Exhausted = 'exhausted';
}
