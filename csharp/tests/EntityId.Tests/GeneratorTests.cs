using System.Collections.Concurrent;
using DeliberatelyGeneric;
using Xunit;

namespace EntityIdTests;

[Collection("sequential")] // some tests set ENTITY_NODE_ID, which is process-wide
public class GeneratorTests
{
    private const long Epoch = Entities.DefaultEpoch;

    private static EntityGenerator Fixed(long ms, int node = 1, Func<int>? start = null) =>
        new(new() { Node = node, Clock = () => ms, SequenceStart = start ?? (() => 0) });

    private static EntityGenerator Stepping(int node = 1)
    {
        long ms = Epoch;
        return new(new() { Node = node, Clock = () => ++ms });
    }

    private static EntityErrorCode CodeOf(Action action) => Assert.Throws<EntityException>(action).Code;

    private static void WithEnv(string? value, Action action)
    {
        string? saved = Environment.GetEnvironmentVariable("ENTITY_NODE_ID");
        Environment.SetEnvironmentVariable("ENTITY_NODE_ID", value);
        try { action(); }
        finally { Environment.SetEnvironmentVariable("ENTITY_NODE_ID", saved); }
    }

    // Runs before anything else can create the default generator: no other test uses it.
    [Fact]
    public void Default_generator_reports_a_bad_env_and_then_recovers()
    {
        WithEnv("abc", () =>
        {
            Assert.Equal(EntityErrorCode.InvalidNode, CodeOf(() => Entities.Generate("user")));
            Assert.Equal(EntityErrorCode.InvalidNode, CodeOf(() => Entities.NextId()));
            Assert.True(Entities.IsValid("user_00000000000")); // needs no generator
        });
        WithEnv("7", () =>
        {
            Assert.Equal(7, Entities.Parse(Entities.Generate("user")).Node);
            Assert.Equal(7, Entities.Parse(Entities.Secret("api_key")).Node);
            Assert.True(Entities.NextId() > 0);
        });
    }

    [Fact]
    public void Generate_and_secret_have_the_right_shape()
    {
        var g = new EntityGenerator(new() { Node = 3 });
        string id = g.Generate("user"), a = g.Secret("api_key"), b = g.Secret("api_key");
        Assert.Matches("^user_[0-9A-Za-z]{11}$", id);
        Assert.Matches("^api_key_[0-9A-Za-z]{33}$", a);
        Assert.NotEqual(a[^22..], b[^22..]);
        Assert.True(g.Parse(a).IsSecret);
        Assert.False(g.Parse(id).IsSecret);
    }

    [Fact]
    public void Secret_characters_are_uniform()
    {
        var g = new EntityGenerator(new() { Node = 3 });
        var counts = Entities.Alphabet.ToDictionary(c => c, _ => 0);
        for (int i = 0; i < 3000; i++)
            foreach (char c in g.Secret("k")[^22..]) counts[c]++;
        double expected = 3000 * 22 / 62.0;
        Assert.All(counts.Values, n => Assert.InRange(n, 0.8 * expected, 1.2 * expected));
    }

    [Fact]
    public void Parse_returns_the_generated_fields()
    {
        var p = Fixed(Epoch + 1234567, node: 77).Parse(Fixed(Epoch + 1234567, node: 77).Generate("order"));
        Assert.Equal(new ParsedId("order", p.Value, Epoch + 1234567, 77, 0, false), p);
        Assert.Equal(DateTimeOffset.FromUnixTimeMilliseconds(Epoch + 1234567), p.CreatedAt);
    }

    [Fact]
    public void Overflow_borrows_the_next_millisecond_without_blocking()
    {
        var g = Fixed(Epoch + 5);
        long[] ids = [.. Enumerable.Range(0, 4096 * 3 + 1).Select(_ => g.NextId())];
        Assert.All(ids.Zip(ids.Skip(1)), pair => Assert.True(pair.First < pair.Second));
        Assert.Equal((8L, 0L), (ids[^1] >> 22, ids[^1] & 4095));

        g = Fixed(Epoch + 5, start: () => 4095);
        Assert.Equal(4095, g.NextId() & 4095);
        long borrowed = g.NextId();
        Assert.Equal((6L, 0L), (borrowed >> 22, borrowed & 4095));
    }

    [Fact]
    public void Sequence_start_is_drawn_once_per_new_millisecond()
    {
        long ms = Epoch + 1;
        int calls = 0;
        var g = new EntityGenerator(new() { Node = 1, Clock = () => ms, SequenceStart = () => { calls++; return 4096 + 100; } });
        Assert.Equal([100L, 101L, 102L], Enumerable.Range(0, 3).Select(_ => g.NextId() & 4095));
        ms--; // backwards: no new draw
        Assert.Equal(103, g.NextId() & 4095);
        ms += 2;
        Assert.Equal(100, g.NextId() & 4095);
        Assert.Equal(2, calls);
        Assert.Equal(4095, Fixed(Epoch, start: () => -1).NextId() & 4095);
    }

    [Fact]
    public void Default_sequence_starts_are_random_and_independent()
    {
        var g = Stepping();
        long[] starts = [.. Enumerable.Range(0, 4000).Select(_ => g.NextId() & 4095)];
        Assert.True(starts.Distinct().Count() > 2000);
        Assert.True(starts.Min() < 200 && starts.Max() > 3900);

        EntityGenerator a = Stepping(5), b = Stepping(5);
        int same = Enumerable.Range(0, 4096 * 5).Count(_ => a.NextId() == b.NextId());
        Assert.InRange(same, 0, 30); // about 5 expected
    }

    [Fact]
    public void Generators_with_one_node_never_repeat_each_other()
    {
        EntityGenerator[] pair = [new(new() { Node = 7 }), new(new() { Node = 7 })];
        long[] ids = [.. Enumerable.Range(0, 40_000).Select(i => pair[i % 2].NextId())];
        Assert.Equal(ids.Distinct().Order(), ids);
        // A generator with its own clock or start keeps to itself, so tests stay predictable.
        Assert.Equal(Fixed(Epoch).NextId(), Fixed(Epoch).NextId());
    }

    [Fact]
    public void Threads_with_their_own_generators_never_share_an_ID()
    {
        var ids = new ConcurrentDictionary<long, bool>();
        Thread[] threads = [.. Enumerable.Range(0, 8).Select(_ => new Thread(() =>
        {
            var g = new EntityGenerator(new() { Node = 8 });
            for (int i = 0; i < 5000; i++) ids.TryAdd(g.NextId(), true);
        }))];
        foreach (Thread t in threads) t.Start();
        foreach (Thread t in threads) t.Join();
        Assert.Equal(40_000, ids.Count);
    }

    [Fact]
    public void Strings_sort_in_creation_order()
    {
        var g = new EntityGenerator(new() { Node = 1 });
        string[] ids = [.. Enumerable.Range(0, 20_000).Select(_ => g.Generate("x"))];
        Assert.Equal(ids.Order(StringComparer.Ordinal), ids);
        Assert.Equal(ids.Length, ids.Distinct().Count());
    }

    [Fact]
    public void Threads_never_share_an_id()
    {
        var g = new EntityGenerator(new() { Node = 1 });
        var all = new ConcurrentBag<long[]>();
        Thread[] threads = [.. Enumerable.Range(0, 8).Select(_ => new Thread(() =>
        {
            var mine = new long[20_000];
            for (int i = 0; i < mine.Length; i++) mine[i] = g.NextId();
            all.Add(mine);
        }))];
        foreach (var t in threads) t.Start();
        foreach (var t in threads) t.Join();
        Assert.Equal(160_000, all.SelectMany(x => x).Distinct().Count());
        Assert.All(all, ids => Assert.Equal(ids.Order(), ids));
    }

    [Fact]
    public void Custom_epoch()
    {
        var g = new EntityGenerator(new() { Node = 1, Epoch = 1000, Clock = () => 1005, SequenceStart = () => 0 });
        long id = g.NextId();
        Assert.Equal(1005, g.Parse(Entities.Encode("x", id)).Timestamp);
        Assert.Equal(5L << 22, g.FirstIdAt(1005));
        Assert.True(g.FirstIdAt(1005) <= id && id < g.FirstIdAt(DateTimeOffset.FromUnixTimeMilliseconds(1006)));
        Assert.Equal(EntityErrorCode.InvalidValue, CodeOf(() => g.FirstIdAt(999)));
        Assert.True(g.TryParse("x_00000000000", out var p) && p.Timestamp == 1000);
    }

    [Fact]
    public void Clock_limits()
    {
        Assert.Equal(EntityErrorCode.ClockBeforeEpoch, CodeOf(() => Fixed(Epoch - 1).NextId()));
        Assert.Equal(EntityErrorCode.ClockBeforeEpoch, CodeOf(() => Fixed(long.MinValue).NextId()));
        Assert.Equal(EntityErrorCode.Exhausted, CodeOf(() => Fixed(Epoch + (1L << 41)).NextId()));
        Assert.Equal(EntityErrorCode.Exhausted, CodeOf(() => Fixed(long.MaxValue).NextId()));
        var last = Fixed(Epoch + (1L << 41) - 1, node: 1023, start: () => 4095);
        Assert.Equal(Entities.MaxValue, last.NextId());
        Assert.Equal(EntityErrorCode.Exhausted, CodeOf(() => last.NextId()));
        Assert.Equal(EntityErrorCode.Exhausted, CodeOf(() => last.NextId()));
    }

    [Theory]
    [InlineData(-1)]
    [InlineData(1024)]
    [InlineData(int.MinValue)]
    public void Bad_node(int node) =>
        Assert.Equal(EntityErrorCode.InvalidNode, CodeOf(() => _ = new EntityGenerator(new() { Node = node })));

    [Fact]
    public void Epoch_limits()
    {
        const long max = long.MaxValue - ((1L << 41) - 1);
        foreach (long epoch in new[] { -1, long.MinValue, max + 1, long.MaxValue })
            Assert.Equal(EntityErrorCode.InvalidEpoch, CodeOf(() => _ = new EntityGenerator(new() { Node = 0, Epoch = epoch })));
        Assert.Equal(long.MaxValue, new EntityGenerator(new() { Node = 0, Epoch = max }).Parse("a_AzL8n0Y58m7").Timestamp);
    }

    [Fact]
    public void Node_from_env()
    {
        foreach (var (raw, node) in new[] { ("0", 0), ("1023", 1023), ("0007", 7) })
            WithEnv(raw, () => Assert.Equal(node, new EntityGenerator().Node));
        WithEnv("5", () => Assert.Equal(9, new EntityGenerator(new() { Node = 9 }).Node));
        foreach (string raw in new[] { "abc", "-1", "1024", "00001", " 1", "1.0", "1\n", "\u0661" })
            WithEnv(raw, () => Assert.Equal(EntityErrorCode.InvalidNode, CodeOf(() => _ = new EntityGenerator())));
        WithEnv(null, () =>
        {
            int[] nodes = [.. Enumerable.Range(0, 200).Select(_ => new EntityGenerator().Node)];
            Assert.All(nodes, n => Assert.InRange(n, 0, 1023));
            Assert.True(nodes.Distinct().Count() > 100);
        });
    }

    [Fact]
    public void Bad_input()
    {
        Assert.Equal(EntityErrorCode.InvalidValue, CodeOf(() => Entities.Encode("x", -1)));
        Assert.Equal(EntityErrorCode.InvalidPrefix, CodeOf(() => Entities.Encode(null!, 1)));
        Assert.Equal(EntityErrorCode.InvalidId, CodeOf(() => Entities.Parse(null!)));
        Assert.False(Entities.IsValid(null));
        Assert.False(Entities.TryParse(null, out _));
        Assert.Equal(EntityErrorCode.InvalidPrefix, CodeOf(() => Entities.Encode("us\u0435r", 1))); // Cyrillic
        Assert.False(Entities.IsValid("user_0000000000\uff11")); // full-width digit
        Assert.IsAssignableFrom<ArgumentException>(Assert.Throws<EntityException>(() => Entities.Parse("x")));
    }

    [Fact]
    public void Processes_restored_from_one_snapshot_get_different_random_bytes()
    {
        if (!OperatingSystem.IsLinux()) return;
        // .NET keeps its random state in memory, so every copy gets the same bytes from it: here, zeros.
        var seen = new HashSet<string> { Convert.ToHexString(new byte[32]) };
        for (int i = 0; i < 3; i++)
        {
            byte[] bytes = new byte[32];
            SystemRandom.MixInKernelBytes(bytes);
            Assert.True(seen.Add(Convert.ToHexString(bytes)));
        }
    }

    [Fact]
    public void Messages_have_no_control_characters()
    {
        var e = Assert.Throws<EntityException>(() => Entities.Encode("user\nFAKE LOG LINE", 1));
        Assert.Equal("invalid prefix: \"user?FAKE LOG LINE\"", e.Message);
    }

    [Fact]
    public void ToString_shows_the_configuration() =>
        Assert.Equal($"EntityGenerator(Node=1, Epoch={Epoch})", Fixed(Epoch).ToString());
}
