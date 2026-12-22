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
        Assert.Equal(EntityId.DefaultEpoch, Int(Vectors.GetProperty("epoch")));
        Assert.Equal(EntityId.MaxValue, Int(Vectors.GetProperty("max_value")));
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
            Assert.Equal(want, EntityId.Parse(id));
            Assert.True(EntityId.TryParse(id, out var parsed));
            Assert.Equal(want, parsed);
            Assert.True(EntityId.IsValid(id));
            Assert.True(EntityId.IsValid(id, prefix));
            Assert.False(EntityId.IsValid(id, "other"));
            if (!secret) Assert.Equal(id, EntityId.Encode(prefix, want.Value));
        }
    }

    [Fact]
    public void Invalid_ids_are_rejected_without_echoing_secrets()
    {
        foreach (var v in List("invalid"))
        {
            string id = v.GetString()!;
            var e = Assert.Throws<EntityException>(() => EntityId.Parse(id));
            Assert.True(e.Code is EntityErrorCode.InvalidId or EntityErrorCode.InvalidPrefix, id);
            Assert.DoesNotContain("0123456789ABCDEFGHIJ", e.ToString(), StringComparison.Ordinal);
            Assert.False(EntityId.TryParse(id, out var parsed));
            Assert.Null(parsed);
            Assert.False(EntityId.IsValid(id));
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
            Assert.Equal(EntityErrorCode.InvalidPrefix, Assert.Throws<EntityException>(() => EntityId.Encode(prefix, 1)).Code);
        }
    }

    [Fact]
    public void Base62()
    {
        foreach (var v in List("base62"))
        {
            long value = Int(v.GetProperty("value"));
            string id = "x_" + v.GetProperty("encoded").GetString();
            Assert.Equal(id, EntityId.Encode("x", value));
            Assert.Equal(value, EntityId.Parse(id).Value);
        }
    }

    [Fact]
    public void First_ids()
    {
        foreach (var v in List("first_ids"))
        {
            long ms = Int(v.GetProperty("timestamp")), value = EntityId.FirstIdAt(ms);
            Assert.Equal(Int(v.GetProperty("value")), value);
            Assert.Equal(new ParsedId("x", value, ms, 0, 0, false), EntityId.Parse(EntityId.Encode("x", value)));
            var when = DateTimeOffset.FromUnixTimeMilliseconds(ms).AddTicks(9_999); // floored
            Assert.Equal(value, EntityId.FirstIdAt(when.ToOffset(TimeSpan.FromHours(9))));
        }
        foreach (long ms in List("invalid_timestamps").Select(Int).Concat([long.MinValue, long.MaxValue]))
        {
            Assert.Equal(EntityErrorCode.InvalidValue, Assert.Throws<EntityException>(() => EntityId.FirstIdAt(ms)).Code);
        }
        Assert.Throws<EntityException>(() => EntityId.FirstIdAt(default(DateTimeOffset)));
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
