using System.Diagnostics;
using DeliberatelyGeneric;

const int N = 3_000_000;
var g = new EntityGenerator(new() { Node = 1 });
string id = g.Generate("user"), key = g.Secret("api_key");

Bench("NextId", N, () => g.NextId());
Bench("Generate", N, () => g.Generate("user").Length);
Bench("Secret", N / 4, () => g.Secret("api_key").Length);
Bench("Encode", N, () => EntityId.Encode("user", 260387289985089536));
Bench("Parse", N, () => g.Parse(id).Value);
Bench("Parse(secret)", N, () => g.Parse(key).Value);
Bench("IsValid", N, () => g.IsValid(id, "user"));

static void Bench<T>(string name, int n, Func<T> f)
{
    for (int i = 0; i < n / 10; i++) f();
    long bytes = GC.GetAllocatedBytesForCurrentThread();
    var sw = Stopwatch.StartNew();
    for (int i = 0; i < n; i++) f();
    sw.Stop();
    bytes = GC.GetAllocatedBytesForCurrentThread() - bytes;
    Console.WriteLine($"{name,-14} {n / sw.Elapsed.TotalSeconds,14:N0} ops/sec {bytes / n,5} B/op");
}
