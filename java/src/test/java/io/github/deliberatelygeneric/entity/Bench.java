package io.github.deliberatelygeneric.entity;

import java.util.Locale;

/**
 * Quick single-threaded throughput check (not a rigorous benchmark).
 *
 * <pre>
 * mvn -q test-compile exec:java
 * # or
 * mvn -q test-compile &amp;&amp; java -cp target/classes:target/test-classes \
 *     io.github.deliberatelygeneric.entity.Bench
 * </pre>
 */
public final class Bench {

  private static long sink;

  private Bench() {}

  interface Op {
    long run(int i);
  }

  private static void bench(String name, int n, Op op) {
    for (int round = 0; round < 3; round++) { // warm up the JIT
      for (int i = 0; i < n / 4; i++) {
        sink += op.run(i);
      }
    }
    long start = System.nanoTime();
    for (int i = 0; i < n; i++) {
      sink += op.run(i);
    }
    double secs = (System.nanoTime() - start) / 1e9;
    System.out.printf(
        Locale.ROOT, "%-12s %,14.0f ops/sec  (%.1f ns/op)%n", name, n / secs, secs * 1e9 / n);
  }

  public static void main(String[] args) {
    int n = args.length > 0 ? Integer.parseInt(args[0]) : 4_000_000;
    Entity g = Entity.builder().node(1).build();
    String[] ids = new String[1024];
    for (int i = 0; i < ids.length; i++) {
      ids[i] = g.generate("user");
    }
    String secretId = g.secret("sk_live");

    bench("nextId", n, i -> g.nextId());
    bench("generate", n, i -> g.generate("user").length());
    bench("secret", n / 4, i -> g.secret("sk_live").length());
    bench("parse", n, i -> g.parse(ids[i & 1023]).value());
    bench("parseSecret", n, i -> g.parse(secretId).value());
    bench("isValid", n, i -> g.isValid(ids[i & 1023], "user") ? 1 : 0);
    if (sink == 42) {
      System.out.println();
    }
  }
}
