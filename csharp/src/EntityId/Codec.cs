using System.Buffers;
using System.Diagnostics.CodeAnalysis;
using System.Security.Cryptography;

namespace DeliberatelyGeneric;

/// <summary>Encoding, decoding and validation shared by the public API.</summary>
internal static class Codec
{
    internal const string Alphabet = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    internal const int BodyLength = 11;
    internal const int SecretLength = 22;
    internal const int MaxPrefixLength = 32;
    internal const int SequenceBits = 12;
    internal const int TimestampShift = 22; // node + sequence bits
    internal const int MaxNode = 1023;
    internal const int MaxSequence = 4095;
    internal const long MaxTimestamp = (1L << 41) - 1;

    private static readonly SearchValues<char> Base62 = SearchValues.Create(Alphabet);

    /// <summary><c>^[a-z][a-z0-9]*(_[a-z0-9]+)*$</c>, 1-32 characters.</summary>
    private static bool IsValidPrefix(ReadOnlySpan<char> prefix)
    {
        if (prefix.Length is 0 or > MaxPrefixLength || !char.IsAsciiLetterLower(prefix[0])) return false;
        bool underscore = false;
        foreach (char c in prefix[1..])
        {
            if (char.IsAsciiLetterLower(c) || char.IsAsciiDigit(c)) underscore = false;
            else if (c == '_' && !underscore) underscore = true;
            else return false;
        }
        return !underscore;
    }

    internal static void CheckPrefix([NotNull] string? prefix)
    {
        if (prefix is null || !IsValidPrefix(prefix))
        {
            throw new EntityException(
                EntityErrorCode.InvalidPrefix, prefix is null ? "prefix is null" : $"invalid prefix: {Quote(prefix)}");
        }
    }

    /// <summary>Quotes a value for an error message, without control characters that could forge log lines.</summary>
    internal static string Quote(string value) =>
        '"' + string.Concat(value.Select(c => char.IsControl(c) ? '?' : c)) + '"';

    /// <summary>Builds the ID string; <paramref name="prefix"/> must already be checked.</summary>
    internal static string Format(string prefix, long value, bool secret)
    {
        int length = prefix.Length + 1 + BodyLength + (secret ? SecretLength : 0);
        return string.Create(length, (prefix, value), static (span, state) =>
        {
            state.prefix.CopyTo(span);
            span[state.prefix.Length] = '_';
            Span<char> body = span[(state.prefix.Length + 1)..];
            ulong v = (ulong)state.value;
            for (int i = BodyLength - 1; i >= 0; i--)
            {
                (v, ulong digit) = Math.DivRem(v, 62);
                body[i] = Alphabet[(int)digit];
            }
            FillRandom(body[BodyLength..]);
        });
    }

    private static void FillRandom(Span<char> chars)
    {
        Span<byte> bytes = stackalloc byte[SecretLength + 10];
        while (!chars.IsEmpty)
        {
            RandomNumberGenerator.Fill(bytes);
            int n = 0;
            foreach (byte b in bytes)
            {
                if (b >= 248) continue; // 248 = 62 * 4: rejection sampling avoids modulo bias
                chars[n++] = Alphabet[b % 62];
                if (n == chars.Length) return;
            }
            chars = chars[n..];
        }
    }

    /// <summary>
    /// Splits and decodes an ID. Returns null on success, or the reason it is malformed. The reason never
    /// includes the input: with stray text after a secret ID, even the "prefix" holds the secret.
    /// </summary>
    internal static string? Decode(string? id, out int prefixLength, out long value, out bool secret)
    {
        value = 0;
        prefixLength = 0;
        secret = false;
        if (id is null) return "ID is null";
        prefixLength = id.LastIndexOf('_');
        if (prefixLength < 0) return "missing prefix separator in ID";
        if (!IsValidPrefix(id.AsSpan(0, prefixLength))) return "invalid prefix in ID";
        ReadOnlySpan<char> body = id.AsSpan(prefixLength + 1);
        secret = body.Length == BodyLength + SecretLength;
        if (!secret && body.Length != BodyLength) return "invalid ID length";
        if (body.ContainsAnyExcept(Base62)) return "invalid character in ID";
        long v = 0;
        foreach (char c in body[..BodyLength])
        {
            int digit = Digit(c);
            if (v > (long.MaxValue - digit) / 62) return "ID value overflows 63 bits";
            v = v * 62 + digit;
        }
        value = v;
        return null;
    }

    private static int Digit(char c) => c <= '9' ? c - '0' : c <= 'Z' ? c - 'A' + 10 : c - 'a' + 36;

    internal static bool TryParse(string? id, long epoch, [NotNullWhen(true)] out ParsedId? parsed)
    {
        parsed = null;
        if (Decode(id, out int prefixLength, out long value, out bool secret) is not null) return false;
        parsed = new ParsedId(
            id![..prefixLength],
            value,
            (value >> TimestampShift) + epoch,
            (int)(value >> SequenceBits) & MaxNode,
            (int)value & MaxSequence,
            secret);
        return true;
    }

    internal static ParsedId Parse(string? id, long epoch) =>
        TryParse(id, epoch, out var parsed)
            ? parsed
            : throw new EntityException(EntityErrorCode.InvalidId, Decode(id, out _, out _, out _)!);

    /// <summary>Decodes a normal ID with exactly this prefix. Returns null on success, or what is wrong with it.</summary>
    internal static string? DecodeNormal([NotNull] string? prefix, string? id, out long value)
    {
        value = 0;
        if (prefix is null || !IsValidPrefix(prefix))
        {
            // Not echoed: with the arguments swapped, this is the ID.
            throw new EntityException(EntityErrorCode.InvalidPrefix, "invalid prefix, expected (prefix, id)");
        }
        if (Decode(id, out int prefixLength, out long found, out bool secret) is { } problem) return problem;
        if (!id.AsSpan(0, prefixLength).SequenceEqual(prefix)) return "ID has a different prefix";
        if (secret) return "expected a normal ID, got a secret ID";
        value = found;
        return null;
    }

    internal static bool IsValid(string? id, string? prefix) =>
        Decode(id, out int prefixLength, out _, out _) is null
        && (prefix is null || id.AsSpan(0, prefixLength).SequenceEqual(prefix));

    internal static long FirstIdAt(long unixMilliseconds, long epoch)
    {
        // The epoch is never negative, so the subtraction can't overflow.
        if (unixMilliseconds < epoch || unixMilliseconds - epoch > MaxTimestamp)
        {
            throw new EntityException(
                EntityErrorCode.InvalidValue, $"time out of range for this epoch: {unixMilliseconds}");
        }
        return (unixMilliseconds - epoch) << TimestampShift;
    }
}
