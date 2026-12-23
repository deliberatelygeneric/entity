namespace DeliberatelyGeneric;

/// <summary>The decoded parts of an Entity ID.</summary>
/// <param name="Prefix">The prefix, such as <c>user</c>.</param>
/// <param name="Value">The raw 63-bit integer.</param>
/// <param name="Timestamp">Creation time in Unix milliseconds.</param>
/// <param name="Node">The node (0-1023) that made the ID.</param>
/// <param name="Sequence">The sequence number (0-4095) within its millisecond.</param>
/// <param name="IsSecret">Whether the ID carries a 22-character random secret.</param>
public sealed record ParsedId(string Prefix, long Value, long Timestamp, int Node, int Sequence, bool IsSecret)
{
    /// <summary>Creation time in UTC.</summary>
    /// <exception cref="ArgumentOutOfRangeException">A custom epoch puts the time after the year 9999.</exception>
    public DateTimeOffset CreatedAt => DateTimeOffset.FromUnixTimeMilliseconds(Timestamp);
}
