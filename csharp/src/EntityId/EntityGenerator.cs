using System.Buffers.Binary;
using System.Diagnostics.CodeAnalysis;
using System.Security.Cryptography;

namespace DeliberatelyGeneric;

/// <summary>Options for an <see cref="EntityGenerator"/>.</summary>
public sealed class EntityGeneratorOptions
{
    /// <summary>The node, 0-1023. Defaults to <c>ENTITY_NODE_ID</c>, else a random value.</summary>
    public int? Node { get; init; }

    /// <summary>Custom epoch in Unix milliseconds. Defaults to <see cref="Entities.DefaultEpoch"/>.</summary>
    public long Epoch { get; init; } = Entities.DefaultEpoch;

    /// <summary>Returns the current Unix time in milliseconds. Defaults to the system clock.</summary>
    public Func<long>? Clock { get; init; }

    /// <summary>
    /// Returns where the sequence starts in each new millisecond; only the low 12 bits are used. Defaults to a
    /// fast random source seeded once per generator. Mainly for tests, for example <c>() => 0</c>.
    /// </summary>
    public Func<int>? SequenceStart { get; init; }
}

/// <summary>
/// A thread-safe Entity ID generator. Share one per process, for example as a singleton service. It never
/// blocks: if a millisecond runs out of sequence numbers or the clock moves back, it borrows the next one.
/// </summary>
public sealed class EntityGenerator
{
    private const long MaxEpoch = long.MaxValue - Codec.MaxTimestamp; // keeps epoch + timestamp in range

    private readonly Lock _lock = new();
    private readonly Func<long>? _clock;
    private readonly Func<int>? _start;
    private readonly long _nodeBits;
    private long _last = -1;
    private int _sequence;
    private ulong _rng; // SplitMix64 state for the default sequence start

    /// <summary>Creates a generator.</summary>
    /// <exception cref="EntityException">The node, epoch or <c>ENTITY_NODE_ID</c> is invalid.</exception>
    public EntityGenerator(EntityGeneratorOptions? options = null)
    {
        options ??= new EntityGeneratorOptions();
        Node = options.Node ?? NodeFromEnvironment() ?? RandomNumberGenerator.GetInt32(Codec.MaxNode + 1);
        if (Node is < 0 or > Codec.MaxNode)
        {
            throw new EntityException(EntityErrorCode.InvalidNode, $"node must be 0-{Codec.MaxNode}, got {Node}");
        }
        Epoch = options.Epoch;
        if (Epoch is < 0 or > MaxEpoch)
        {
            throw new EntityException(EntityErrorCode.InvalidEpoch, $"epoch must be 0-{MaxEpoch}, got {Epoch}");
        }
        _nodeBits = (long)Node << Codec.SequenceBits;
        _clock = options.Clock;
        _start = options.SequenceStart;
        if (_start is null)
        {
            Span<byte> seed = stackalloc byte[8];
            RandomNumberGenerator.Fill(seed);
            _rng = BinaryPrimitives.ReadUInt64LittleEndian(seed);
        }
    }

    /// <summary>This generator's node (0-1023).</summary>
    public int Node { get; }

    /// <summary>This generator's epoch in Unix milliseconds.</summary>
    public long Epoch { get; }

    private static int? NodeFromEnvironment()
    {
        string? raw = Environment.GetEnvironmentVariable("ENTITY_NODE_ID");
        if (string.IsNullOrEmpty(raw)) return null;
        int value = 0;
        bool ok = raw.Length <= 4;
        foreach (char c in ok ? raw : "")
        {
            ok &= char.IsAsciiDigit(c);
            value = value * 10 + (c - '0');
        }
        return ok && value <= Codec.MaxNode
            ? value
            : throw new EntityException(
                EntityErrorCode.InvalidNode, $"ENTITY_NODE_ID must be an integer 0-{Codec.MaxNode}, got {Codec.Quote(raw)}");
    }

    /// <summary>Returns the next raw 63-bit integer, ideal for a <c>BIGINT</c> primary key.</summary>
    /// <exception cref="EntityException">The clock is before the epoch, or the timestamp space is exhausted.</exception>
    public long NextId()
    {
        lock (_lock)
        {
            long ms = _clock is null ? DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() : _clock();
            if (ms < Epoch) throw new EntityException(EntityErrorCode.ClockBeforeEpoch, "clock is before the epoch");
            long timestamp = ms - Epoch;
            int sequence;
            if (timestamp > _last)
            {
                sequence = NextStart() & Codec.MaxSequence;
            }
            else
            {
                timestamp = _last;
                sequence = _sequence + 1;
                if (sequence > Codec.MaxSequence)
                {
                    timestamp++;
                    sequence = 0;
                }
            }
            // Checked before saving, so a failed call leaves the state as it was.
            if (timestamp > Codec.MaxTimestamp)
            {
                throw new EntityException(EntityErrorCode.Exhausted, "timestamp space exhausted for this epoch");
            }
            _last = timestamp;
            _sequence = sequence;
            return (timestamp << Codec.TimestampShift) | _nodeBits | (long)sequence;
        }
    }

    private int NextStart()
    {
        if (_start is not null) return _start();
        // SplitMix64: fast and well mixed. Sequence starts are not secret.
        ulong z = _rng += 0x9E3779B97F4A7C15;
        z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9;
        z = (z ^ (z >> 27)) * 0x94D049BB133111EB;
        return (int)((z ^ (z >> 31)) & Codec.MaxSequence);
    }

    /// <summary>Returns a new ID such as <c>user_0JEZkG9znAe</c>.</summary>
    /// <exception cref="EntityException">The prefix is invalid, or as <see cref="NextId"/>.</exception>
    public string Generate(string prefix)
    {
        Codec.CheckPrefix(prefix);
        return Codec.Format(prefix, NextId(), secret: false);
    }

    /// <summary>
    /// Returns a new ID with 22 extra cryptographically random characters (about 131 bits), for API keys,
    /// invite links and other bearer tokens.
    /// </summary>
    /// <exception cref="EntityException">The prefix is invalid, or as <see cref="NextId"/>.</exception>
    public string Secret(string prefix)
    {
        Codec.CheckPrefix(prefix);
        return Codec.Format(prefix, NextId(), secret: true);
    }

    /// <summary>Decodes an ID using this generator's epoch.</summary>
    /// <exception cref="EntityException">The ID is malformed.</exception>
    public ParsedId Parse(string id) => Codec.Parse(id, Epoch);

    /// <summary>Decodes an ID using this generator's epoch, without throwing.</summary>
    public bool TryParse(string? id, [NotNullWhen(true)] out ParsedId? parsed) => Codec.TryParse(id, Epoch, out parsed);

    /// <inheritdoc cref="Entities.IsValid"/>
#pragma warning disable CA1822 // mirrors Parse, which needs the instance
    public bool IsValid([NotNullWhen(true)] string? id, string? prefix = null) => Codec.IsValid(id, prefix);
#pragma warning restore CA1822

    /// <summary>Like <see cref="Entities.FirstIdAt(long)"/>, using this generator's epoch.</summary>
    /// <exception cref="EntityException">This epoch can't represent the time.</exception>
    public long FirstIdAt(long unixMilliseconds) => Codec.FirstIdAt(unixMilliseconds, Epoch);

    /// <summary>Like <see cref="Entities.FirstIdAt(DateTimeOffset)"/>, using this generator's epoch.</summary>
    /// <exception cref="EntityException">This epoch can't represent the time.</exception>
    public long FirstIdAt(DateTimeOffset when) => Codec.FirstIdAt(when.ToUnixTimeMilliseconds(), Epoch);

    /// <inheritdoc/>
    public override string ToString() => $"EntityGenerator(Node={Node}, Epoch={Epoch})";
}
