using System.Diagnostics.CodeAnalysis;

namespace DeliberatelyGeneric;

/// <summary>
/// Pragmatic, friendly and efficient unique identifiers such as <c>user_0JEZkG9znAe</c>.
/// </summary>
/// <remarks>
/// <see cref="Generate"/>, <see cref="Secret"/> and <see cref="NextId"/> share a default generator, created on
/// first use. For a fixed node, custom epoch or test clock, create an <see cref="EntityGenerator"/>.
/// </remarks>
public static class Entities
{
    /// <summary>The base62 alphabet, in ASCII order so string order equals numeric order.</summary>
    public const string Alphabet = Codec.Alphabet;

    /// <summary>2025-01-01T00:00:00Z in Unix milliseconds.</summary>
    public const long DefaultEpoch = 1_735_689_600_000;

    /// <summary>The largest value an ID can hold, 2^63 - 1.</summary>
    public const long MaxValue = long.MaxValue;

    /// <summary>The largest node.</summary>
    public const int MaxNode = Codec.MaxNode;

    private static readonly Lock DefaultLock = new();
    private static volatile EntityGenerator? s_default;

    private static EntityGenerator Default
    {
        get
        {
            if (s_default is { } existing) return existing;
            // Not a static initializer: a bad ENTITY_NODE_ID would then throw
            // TypeInitializationException for the rest of the process.
            lock (DefaultLock) return s_default ??= new EntityGenerator();
        }
    }

    /// <summary>Returns a new ID such as <c>user_0JEZkG9znAe</c>.</summary>
    /// <exception cref="EntityException">The prefix or <c>ENTITY_NODE_ID</c> is invalid.</exception>
    public static string Generate(string prefix) => Default.Generate(prefix);

    /// <summary>
    /// Returns a new ID with 22 extra cryptographically random characters (about 131 bits), for API keys,
    /// invite links and other bearer tokens.
    /// </summary>
    /// <exception cref="EntityException">The prefix or <c>ENTITY_NODE_ID</c> is invalid.</exception>
    public static string Secret(string prefix) => Default.Secret(prefix);

    /// <summary>Returns a new raw 63-bit integer, ideal for a <c>BIGINT</c> primary key.</summary>
    /// <exception cref="EntityException"><c>ENTITY_NODE_ID</c> is invalid.</exception>
    public static long NextId() => Default.NextId();

    /// <summary>Renders a stored 63-bit integer as an ID string.</summary>
    /// <exception cref="EntityException">The prefix is invalid or the value is negative.</exception>
    public static string Encode(string prefix, long value)
    {
        Codec.CheckPrefix(prefix);
        return value >= 0
            ? Codec.Format(prefix, value, secret: false)
            : throw new EntityException(EntityErrorCode.InvalidValue, $"value out of range: {value}");
    }

    /// <summary>
    /// Returns the integer inside an ID of the type <paramref name="prefix"/>: the inverse of <see cref="Encode"/>.
    /// Use it for an ID you were sent. Another type, a malformed ID and a secret ID are all errors, so each integer
    /// has exactly one accepted text.
    /// </summary>
    /// <exception cref="EntityException">The ID is not a normal ID with this prefix, or the prefix is invalid.</exception>
    public static long Decode(string prefix, string id) =>
        Codec.DecodeNormal(prefix, id, out long value) is { } problem
            ? throw new EntityException(EntityErrorCode.InvalidId, problem)
            : value;

    /// <summary>As <see cref="Decode"/>, but returns false for anything wrong with the ID.</summary>
    /// <exception cref="EntityException">The prefix is invalid.</exception>
    public static bool TryDecode(string prefix, [NotNullWhen(true)] string? id, out long value) =>
        Codec.DecodeNormal(prefix, id, out value) is null;

    /// <summary>Decodes an ID using the default epoch.</summary>
    /// <exception cref="EntityException">The ID is malformed.</exception>
    public static ParsedId Parse(string id) => Codec.Parse(id, DefaultEpoch);

    /// <summary>Decodes an ID using the default epoch, without throwing.</summary>
    public static bool TryParse(string? id, [NotNullWhen(true)] out ParsedId? parsed) =>
        Codec.TryParse(id, DefaultEpoch, out parsed);

    /// <summary>Whether the ID is well-formed and, if a prefix is given, has exactly that prefix. Never throws.</summary>
    public static bool IsValid([NotNullWhen(true)] string? id, string? prefix = null) => Codec.IsValid(id, prefix);

    /// <summary>
    /// Returns the smallest raw integer an ID created at this Unix time in milliseconds could have. Use it to
    /// query a time range on the primary key: <c>id >= FirstIdAt(start) AND id &lt; FirstIdAt(end)</c>.
    /// </summary>
    /// <exception cref="EntityException">The default epoch can't represent the time.</exception>
    public static long FirstIdAt(long unixMilliseconds) => Codec.FirstIdAt(unixMilliseconds, DefaultEpoch);

    /// <summary>As <see cref="FirstIdAt(long)"/>, with the time floored to the millisecond.</summary>
    /// <remarks>A <see cref="DateTime"/> converts implicitly, and one of unspecified kind counts as local time.</remarks>
    /// <exception cref="EntityException">The default epoch can't represent the time.</exception>
    public static long FirstIdAt(DateTimeOffset when) => FirstIdAt(when.ToUnixTimeMilliseconds());
}
