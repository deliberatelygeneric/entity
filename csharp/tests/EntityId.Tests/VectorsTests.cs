using System.Globalization;
using System.Text.Json;
using DeliberatelyGeneric;
using Xunit;

namespace EntityIdTests;

/// <summary>Shared cross-language vectors from spec/vectors.json.</summary>
[Collection("sequential")]
public class VectorsTests
{
    private static readonly JsonElement Vectors =
        JsonDocument.Parse(File.ReadAllBytes(Path.Combine(AppContext.BaseDirectory, "vectors.json"))).RootElement;

    private static List<JsonElement> List(string key)
    {
        var items = Vectors.GetProperty(key).EnumerateArray().ToList();
        Assert.NotEmpty(items);
        return items;
    }

    private static long Int(JsonElement e) =>
        e.ValueKind == JsonValueKind.String ? long.Parse(e.GetString()!, CultureInfo.InvariantCulture) : e.GetInt64();

    [Fact]
    public void Header_matches_constants()
    {
        Assert.Equal(1, Vectors.GetProperty("version").GetInt32());
        Assert.Equal(Entities.DefaultEpoch, Int(Vectors.GetProperty("epoch")));
        Assert.Equal(Entities.MaxValue, Int(Vectors.GetProperty("max_value")));
    }

    [Fact]
    public void Valid_ids_parse_and_encode()
    {
        foreach (var v in List("valid"))
        {
            string id = v.GetProperty("id").GetString()!, prefix = v.GetProperty("prefix").GetString()!;
            bool secret = v.GetProperty("secret").GetBoolean();
            var want = new ParsedId(
                prefix,
                Int(v.GetProperty("value")),
                Int(v.GetProperty("timestamp")),
                v.GetProperty("node").GetInt32(),
                v.GetProperty("sequence").GetInt32(),
                secret);
            Assert.Equal(want, Entities.Parse(id));
            Assert.True(Entities.TryParse(id, out var parsed));
            Assert.Equal(want, parsed);
            Assert.True(Entities.IsValid(id));
            Assert.True(Entities.IsValid(id, prefix));
            Assert.False(Entities.IsValid(id, "other"));
            if (!secret) Assert.Equal(id, Entities.Encode(prefix, want.Value));
        }
    }

    [Fact]
    public void Decode_is_the_inverse_of_encode()
    {
        foreach (var v in List("valid").Where(v => !v.GetProperty("secret").GetBoolean()))
        {
            string id = v.GetProperty("id").GetString()!, prefix = v.GetProperty("prefix").GetString()!;
            Assert.Equal(Int(v.GetProperty("value")), Entities.Decode(prefix, id));
            Assert.True(Entities.TryDecode(prefix, id, out long value));
            Assert.Equal(Int(v.GetProperty("value")), value);
        }
    }

    [Fact]
    public void Decode_errors()
    {
        foreach (var v in List("decode_errors"))
        {
            string id = v.GetProperty("id").GetString()!, prefix = v.GetProperty("prefix").GetString()!;
            var want = v.GetProperty("error").GetString() == "invalid_prefix"
                ? EntityErrorCode.InvalidPrefix
                : EntityErrorCode.InvalidId;
            var e = Assert.Throws<EntityException>(() => Entities.Decode(prefix, id));
            Assert.Equal(want, e.Code);
            Assert.DoesNotContain("0JEZkG9znA", e.ToString(), StringComparison.Ordinal);
            if (want == EntityErrorCode.InvalidId)
            {
                Assert.False(Entities.TryDecode(prefix, id, out long value));
                Assert.Equal(0, value);
            }
            else // a mistake in the program, not in the ID
            {
                Assert.Throws<EntityException>(() => Entities.TryDecode(prefix, id, out _));
            }
        }
        Assert.Equal(EntityErrorCode.InvalidPrefix, Assert.Throws<EntityException>(() => Entities.Decode(null!, "user_0JEZkG9znAe")).Code);
        Assert.Equal(EntityErrorCode.InvalidId, Assert.Throws<EntityException>(() => Entities.Decode("user", null!)).Code);
        Assert.False(Entities.TryDecode("user", null, out _));
    }

    [Fact]
    public void Invalid_ids_are_rejected_without_echoing_secrets()
    {
        foreach (var v in List("invalid"))
        {
            string id = v.GetString()!;
            var e = Assert.Throws<EntityException>(() => Entities.Parse(id));
            Assert.True(e.Code is EntityErrorCode.InvalidId or EntityErrorCode.InvalidPrefix, id);
            Assert.DoesNotContain("0123456789ABCDEFGHIJ", e.ToString(), StringComparison.Ordinal);
            Assert.False(Entities.TryParse(id, out var parsed));
            Assert.Null(parsed);
            Assert.False(Entities.IsValid(id));
        }
    }

    [Fact]
    public void Invalid_prefixes_are_rejected()
    {
        var g = new EntityGenerator(new() { Node = 0 });
        foreach (var v in List("invalid_prefixes"))
        {
            string prefix = v.GetString()!;
            Assert.Equal(EntityErrorCode.InvalidPrefix, Assert.Throws<EntityException>(() => g.Generate(prefix)).Code);
            Assert.Equal(EntityErrorCode.InvalidPrefix, Assert.Throws<EntityException>(() => g.Secret(prefix)).Code);
            Assert.Equal(EntityErrorCode.InvalidPrefix, Assert.Throws<EntityException>(() => Entities.Encode(prefix, 1)).Code);
        }
    }

    [Fact]
    public void Base62()
    {
        foreach (var v in List("base62"))
        {
            long value = Int(v.GetProperty("value"));
            string id = "x_" + v.GetProperty("encoded").GetString();
            Assert.Equal(id, Entities.Encode("x", value));
            Assert.Equal(value, Entities.Parse(id).Value);
        }
    }

    [Fact]
    public void First_ids()
    {
        foreach (var v in List("first_ids"))
        {
            long ms = Int(v.GetProperty("timestamp")), value = Entities.FirstIdAt(ms);
            Assert.Equal(Int(v.GetProperty("value")), value);
            Assert.Equal(new ParsedId("x", value, ms, 0, 0, false), Entities.Parse(Entities.Encode("x", value)));
            var when = DateTimeOffset.FromUnixTimeMilliseconds(ms).AddTicks(9_999); // floored
            Assert.Equal(value, Entities.FirstIdAt(when.ToOffset(TimeSpan.FromHours(9))));
        }
        foreach (long ms in List("invalid_timestamps").Select(Int).Concat([long.MinValue, long.MaxValue]))
        {
            Assert.Equal(EntityErrorCode.InvalidValue, Assert.Throws<EntityException>(() => Entities.FirstIdAt(ms)).Code);
        }
        Assert.Throws<EntityException>(() => Entities.FirstIdAt(default(DateTimeOffset)));
    }

    [Fact]
    public void Generation()
    {
        var gen = Vectors.GetProperty("generation");
        var clock = new Queue<long>(gen.GetProperty("clock").EnumerateArray().Select(Int));
        var starts = new Queue<int>(gen.GetProperty("sequence_starts").EnumerateArray().Select(e => e.GetInt32()));
        var g = new EntityGenerator(new()
        {
            Node = gen.GetProperty("node").GetInt32(),
            Clock = clock.Dequeue,
            SequenceStart = starts.Dequeue,
        });
        foreach (var want in gen.GetProperty("values").EnumerateArray()) Assert.Equal(Int(want), g.NextId());
        Assert.Empty(clock);
        Assert.Empty(starts);
    }
}
