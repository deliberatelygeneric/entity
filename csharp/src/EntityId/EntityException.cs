namespace DeliberatelyGeneric;

/// <summary>The kind of failure behind an <see cref="EntityException"/>.</summary>
public enum EntityErrorCode
{
    /// <summary>The prefix is empty, too long, or not <c>[a-z][a-z0-9]*(_[a-z0-9]+)*</c>.</summary>
    InvalidPrefix,

    /// <summary>The ID is malformed, or its value does not fit 63 bits.</summary>
    InvalidId,

    /// <summary>A negative value was given to <c>Encode</c>, or a time the epoch can't represent to <c>FirstIdAt</c>.</summary>
    InvalidValue,

    /// <summary>The node is outside 0-1023, from the options or <c>ENTITY_NODE_ID</c>.</summary>
    InvalidNode,

    /// <summary>The epoch is negative or above 2^63 - 2^41.</summary>
    InvalidEpoch,

    /// <summary>The clock reports a time before the generator's epoch.</summary>
    ClockBeforeEpoch,

    /// <summary>The 41-bit timestamp space for this epoch has run out.</summary>
    Exhausted,
}

/// <summary>
/// Thrown for invalid prefixes, malformed IDs and generator failures. The message never contains the ID
/// being parsed, so a rejected secret can't end up in logs.
/// </summary>
#pragma warning disable CA1032 // the standard constructors would leave Code unset
public sealed class EntityException : ArgumentException
#pragma warning restore CA1032
{
    internal EntityException(EntityErrorCode code, string message) : base(message) => Code = code;

    /// <summary>The kind of failure.</summary>
    public EntityErrorCode Code { get; }
}
