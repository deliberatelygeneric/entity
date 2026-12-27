using System.Collections.Concurrent;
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
    /// Returns where the sequence starts in each new millisecond; only the low 12 bits are used. Defaults to
    /// secure random bits. Mainly for tests, for example <c>() => 0</c>.
    /// </summary>
    public Func<int>? SequenceStart { get; init; }
}

/// <summary>
/// A thread-safe Entity ID generator. Share one per process, for example as a singleton service. It never
/// blocks: if a millisecond runs out of sequence numbers or the clock moves back, it borrows the next one.
/// Generators in one process with the same node and epoch share a counter, so they never repeat each other's
/// IDs, unless one has its own clock or sequence start.
/// </summary>
public sealed class EntityGenerator
{
    private const long MaxEpoch = long.MaxValue - Codec.MaxTimestamp; // keeps epoch + timestamp in range

    /// <summary>The last timestamp and sequence issued for one node.</summary>
    private sealed class Counter
    {
        public readonly Lock Lock = new();
        public long Last = -1;
        public int Sequence;
    }

    // Generators that share a node share its counter as well, so they never repeat each other's IDs. Entries
    // stay for good: a generator created later must carry on from where the last one stopped.
    private static readonly ConcurrentDictionary<(int Node, long Epoch), Counter> Counters = new();

    private readonly Counter _counter;
    private readonly Func<long>? _clock;
    private readonly Func<int>? _start;
    private readonly long _nodeBits;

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
        // With its own clock or start, a generator keeps to itself, so tests stay predictable.
        _counter = _clock is null && _start is null
            ? Counters.GetOrAdd((Node, Epoch), static _ => new Counter())
            : new Counter();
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
        lock (_counter.Lock)
        {
            long ms = _clock is null ? DateTimeOffset.UtcNow.ToUnixTimeMilliseconds() : _clock();
            if (ms < Epoch) throw new EntityException(EntityErrorCode.ClockBeforeEpoch, "clock is before the epoch");
            long timestamp = ms - Epoch;
            int sequence;
            if (timestamp > _counter.Last)
            {
                sequence = NextStart() & Codec.MaxSequence;
            }
            else
            {
                timestamp = _counter.Last;
                sequence = _counter.Sequence + 1;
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
            _counter.Last = timestamp;
            _counter.Sequence = sequence;
            return (timestamp << Codec.TimestampShift) | _nodeBits | (long)sequence;
        }
    }

    // Random bits are read each time. Processes restored from one memory snapshot (such as SnapStart) would all
    // repeat the output of a generator kept in memory.
    private int NextStart()
    {
        if (_start is not null) return _start();
        Span<byte> bytes = stackalloc byte[2];
        SystemRandom.Fill(bytes);
        return BitConverter.ToUInt16(bytes);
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
