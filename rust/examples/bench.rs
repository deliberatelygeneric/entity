//! A dependency-free micro benchmark.
//!
//! ```sh
//! cargo run --release --example bench
//! ```

use std::hint::black_box;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use entityid::Entity;

const N: u32 = 2_000_000;

fn bench<T>(name: &str, n: u32, mut f: impl FnMut() -> T) {
    for _ in 0..n / 10 {
        black_box(f());
    }
    let start = Instant::now();
    for _ in 0..n {
        black_box(f());
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{name:<28} {:>12.0} ops/s  {:>8.1} ns/op",
        f64::from(n) / secs,
        secs * 1e9 / f64::from(n)
    );
}

fn main() {
    let g = Entity::builder().node(1).build().expect("generator");
    let id = g.generate("user").unwrap();
    let key = g.secret("sk_live").unwrap();
    let value = g.next_id().unwrap();

    println!("entityid benchmark ({N} iterations each)\n");
    bench("(baseline) SystemTime::now", N, std::time::SystemTime::now);
    bench("next_id", N, || g.next_id().unwrap());
    bench("generate(\"user\")", N, || g.generate("user").unwrap());
    bench("secret(\"sk_live\")", N / 4, || {
        g.secret("sk_live").unwrap()
    });
    bench("encode(\"user\", v)", N, || {
        entityid::encode("user", black_box(value)).unwrap()
    });
    bench("parse(id)", N, || g.parse(black_box(&id)).unwrap());
    bench("parse(secret)", N, || g.parse(black_box(&key)).unwrap());
    bench("is_valid(id, Some(\"user\"))", N, || {
        g.is_valid(black_box(&id), Some("user"))
    });

    let threads = thread::available_parallelism().map_or(4, |n| n.get());
    let shared = Arc::new(Entity::builder().node(2).build().unwrap());
    let per_thread = N / threads as u32;
    let start = Instant::now();
    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let g = Arc::clone(&shared);
            thread::spawn(move || {
                for _ in 0..per_thread {
                    black_box(g.generate("user").unwrap());
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{:<28} {:>12.0} ops/s  ({threads} threads, one shared generator)",
        "generate (contended)",
        f64::from(per_thread * threads as u32) / secs
    );
}
