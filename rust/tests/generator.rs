//! Generator behaviour, mirroring the reference test suite.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use entityid::{Entity, Error, ALPHABET, DEFAULT_EPOCH, MAX_VALUE};

/// A fixed clock with the sequence starting at 0 in each new millisecond.
fn fixed(ms: i64) -> Entity {
    Entity::builder()
        .node(1)
        .clock(move || ms)
        .sequence_start(|| 0)
        .build()
        .unwrap()
}

/// A clock that moves on one millisecond per read.
fn stepping(node: u16) -> Entity {
    let t = AtomicI64::new(DEFAULT_EPOCH);
    Entity::builder()
        .node(node)
        .clock(move || t.fetch_add(1, Ordering::Relaxed))
        .build()
        .unwrap()
}

#[test]
fn generate_shape() {
    let id = entityid::generate("user").unwrap();
    let (prefix, body) = id.rsplit_once('_').unwrap();
    assert_eq!(prefix, "user");
    assert_eq!(body.len(), 11);
    assert!(body.chars().all(|c| ALPHABET.contains(c)));
}

#[test]
fn secret_shape_and_randomness() {
    let a = entityid::secret("api_key").unwrap();
    let b = entityid::secret("api_key").unwrap();
    assert_ne!(a, b);
    assert_eq!(a.len(), "api_key_".len() + 33);
    let p = entityid::parse(&a).unwrap();
    assert_eq!(p.prefix, "api_key");
    assert!(p.secret);
    assert_ne!(a[a.len() - 22..], b[b.len() - 22..]);
    assert!(a[a.len() - 22..].chars().all(|c| ALPHABET.contains(c)));
}

#[test]
fn secret_alphabet_is_uniformish() {
    let mut counts: HashMap<char, usize> = ALPHABET.chars().map(|c| (c, 0)).collect();
    for _ in 0..3000 {
        let s = entityid::secret("k").unwrap();
        for c in s[s.len() - 22..].chars() {
            *counts.get_mut(&c).unwrap() += 1;
        }
    }
    let expected = 3000.0 * 22.0 / 62.0;
    for (c, n) in counts {
        let n = n as f64;
        assert!(0.8 * expected < n && n < 1.2 * expected, "{c}: {n}");
    }
}

#[test]
fn parse_fields_roundtrip() {
    let now = DEFAULT_EPOCH + 1_234_567;
    let g = Entity::builder()
        .node(77)
        .clock(move || now)
        .sequence_start(|| 0)
        .build()
        .unwrap();
    let p = g.parse(&g.generate("order").unwrap()).unwrap();
    assert_eq!(
        (p.prefix.as_str(), p.timestamp, p.node, p.sequence, p.secret),
        ("order", now, 77, 0, false)
    );
    assert_eq!(
        p.system_time(),
        UNIX_EPOCH + Duration::from_millis(now as u64)
    );
}

#[test]
fn sequence_increments_within_millisecond() {
    let g = fixed(DEFAULT_EPOCH + 5);
    let seqs: Vec<i64> = (0..10).map(|_| g.next_id().unwrap() & 4095).collect();
    assert_eq!(seqs, (0..10).collect::<Vec<_>>());
}

#[test]
fn sequence_overflow_borrows_next_millisecond_without_blocking() {
    let g = fixed(DEFAULT_EPOCH + 5);
    let ids: Vec<i64> = (0..4096 * 3 + 1).map(|_| g.next_id().unwrap()).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
    let last = g
        .parse(&entityid::encode("x", *ids.last().unwrap()).unwrap())
        .unwrap();
    assert_eq!(last.timestamp, DEFAULT_EPOCH + 8);
    assert_eq!(last.sequence, 0);
}

#[test]
fn clock_moving_backwards_stays_monotonic() {
    let ticks = Arc::new(Mutex::new(vec![
        DEFAULT_EPOCH + 100,
        DEFAULT_EPOCH + 50,
        DEFAULT_EPOCH + 101,
    ]));
    let t = Arc::clone(&ticks);
    let g = Entity::builder()
        .node(2)
        .clock(move || t.lock().unwrap().remove(0))
        .build()
        .unwrap();
    let a = g.next_id().unwrap();
    let b = g.next_id().unwrap();
    let c = g.next_id().unwrap();
    assert!(a < b && b < c);
    assert_eq!(b - a, 1);
    assert_eq!(c >> 22, 101);
}

#[test]
fn strictly_monotonic_and_sortable_strings() {
    let g = Entity::builder().node(3).build().unwrap();
    let ids: Vec<String> = (0..20_000).map(|_| g.generate("evt").unwrap()).collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn thread_safety() {
    let g = Arc::new(Entity::builder().node(9).build().unwrap());
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = Arc::clone(&g);
            thread::spawn(move || {
                let ids: Vec<i64> = (0..50_000).map(|_| g.next_id().unwrap()).collect();
                assert!(ids.windows(2).all(|w| w[0] < w[1]), "per-thread order");
                ids
            })
        })
        .collect();
    let mut all = HashSet::new();
    for h in handles {
        for id in h.join().unwrap() {
            assert!(all.insert(id), "duplicate {id}");
        }
    }
    assert_eq!(all.len(), 400_000);
}

#[test]
fn thread_safety_with_fixed_clock() {
    // Forces heavy contention on the same millisecond and sequence carry.
    let g = Arc::new(fixed(DEFAULT_EPOCH));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = Arc::clone(&g);
            thread::spawn(move || {
                (0..10_000)
                    .map(|_| g.next_id().unwrap())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let mut all: Vec<i64> = handles
        .into_iter()
        .flat_map(|h| h.join().unwrap())
        .collect();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 80_000);
    // Dense: exactly the first 80,000 (timestamp, sequence) slots were used.
    let last = entityid::parse(&entityid::encode("x", all[79_999]).unwrap()).unwrap();
    assert_eq!(
        (last.timestamp - DEFAULT_EPOCH) * 4096 + i64::from(last.sequence),
        79_999
    );
}

#[test]
fn custom_epoch() {
    let epoch = 1_600_000_000_000;
    let g = Entity::builder()
        .node(0)
        .epoch(epoch)
        .clock(move || epoch + 42)
        .build()
        .unwrap();
    assert_eq!(g.epoch(), epoch);
    let id = g.generate("u").unwrap();
    assert_eq!(g.parse(&id).unwrap().timestamp, epoch + 42);
    assert_eq!(entityid::parse(&id).unwrap().timestamp, DEFAULT_EPOCH + 42);
    assert!(g.is_valid(&id, Some("u")));
    assert!(!g.is_valid(&id, Some("v")));
}

#[test]
fn clock_before_epoch() {
    let g = fixed(DEFAULT_EPOCH - 1);
    assert_eq!(g.next_id(), Err(Error::ClockBeforeEpoch));
    assert_eq!(g.generate("x"), Err(Error::ClockBeforeEpoch));
    assert_eq!(g.secret("x"), Err(Error::ClockBeforeEpoch));
}

#[test]
fn timestamp_exhaustion() {
    let g = fixed(DEFAULT_EPOCH + (1 << 41));
    assert_eq!(g.next_id(), Err(Error::Exhausted));
    assert_eq!(g.generate("x"), Err(Error::Exhausted));
    let ok = Entity::builder()
        .node(0)
        .clock(|| DEFAULT_EPOCH + (1 << 41) - 1)
        .sequence_start(|| 0)
        .build()
        .unwrap();
    assert_eq!(ok.next_id().unwrap() >> 22, (1 << 41) - 1);
    // Borrowing past the last millisecond is also exhaustion.
    for _ in 1..4096 {
        ok.next_id().unwrap();
    }
    assert_eq!(ok.next_id(), Err(Error::Exhausted));
}

#[test]
fn bad_node() {
    for node in [1024, 4096, u16::MAX] {
        assert_eq!(
            Entity::builder().node(node).build().unwrap_err(),
            Error::InvalidNode(node.to_string())
        );
    }
    assert_eq!(Entity::builder().node(1023).build().unwrap().node(), 1023);
    assert_eq!(Entity::builder().node(0).build().unwrap().node(), 0);
}

#[test]
fn bad_epoch() {
    let max = i64::MAX - entityid::MAX_TIMESTAMP; // epoch + timestamp must fit an i64
    for epoch in [-1, i64::MIN, max + 1, i64::MAX] {
        assert_eq!(
            Entity::builder().node(0).epoch(epoch).build().unwrap_err(),
            Error::InvalidEpoch(epoch)
        );
    }
    assert!(Entity::builder().node(0).epoch(0).build().is_ok());
    let g = Entity::builder().node(0).epoch(max).build().unwrap();
    assert_eq!(g.parse("a_AzL8n0Y58m7").unwrap().timestamp, i64::MAX);
}

#[test]
fn encode_rejects_bad_values() {
    for value in [-1, i64::MIN] {
        assert_eq!(
            entityid::encode("x", value),
            Err(Error::InvalidValue(value))
        );
    }
    assert_eq!(entityid::encode("x", MAX_VALUE).unwrap(), "x_AzL8n0Y58m7");
}

#[test]
fn next_id_fits_signed_bigint() {
    let v = entityid::next_id().unwrap();
    assert!(v > 0);
}

#[test]
fn errors_display_and_are_std_errors() {
    let errors = [
        Error::InvalidPrefix("X".into()),
        Error::InvalidId("bad"),
        Error::InvalidValue(-1),
        Error::InvalidNode("1024".into()),
        Error::InvalidEpoch(-1),
        Error::ClockBeforeEpoch,
        Error::Exhausted,
    ];
    for e in errors {
        let boxed: Box<dyn std::error::Error + Send + Sync> = Box::new(e.clone());
        assert!(!boxed.to_string().is_empty());
    }
}

#[test]
fn errors_do_not_leak_secrets() {
    let key = entityid::secret("sk").unwrap();
    let tampered = format!("{}-", &key[..key.len() - 1]);
    let err = entityid::parse(&tampered).unwrap_err();
    assert!(!err.to_string().contains(&key[3..14]));
    assert!(!format!("{err:?}").contains(&key[3..14]));
}

#[test]
fn debug_output() {
    let g = Entity::builder().node(4).build().unwrap();
    let s = format!("{g:?}");
    assert!(s.contains("node: 4") && s.contains("epoch"), "{s}");
}

fn seq(v: i64) -> i64 {
    v & 4095
}

#[test]
fn random_starts_vary_across_new_milliseconds() {
    let g = stepping(1);
    let starts: Vec<i64> = (0..4000).map(|_| seq(g.next_id().unwrap())).collect();
    let distinct: HashSet<i64> = starts.iter().copied().collect();
    assert!(distinct.len() > 2000, "{} distinct", distinct.len());
    assert!(*starts.iter().min().unwrap() < 200);
    assert!(*starts.iter().max().unwrap() > 3900);
}

#[test]
fn start_is_drawn_only_when_the_clock_moves_on() {
    let ticks = Arc::new(Mutex::new(vec![
        DEFAULT_EPOCH + 10,
        DEFAULT_EPOCH + 10,
        DEFAULT_EPOCH + 10,
        DEFAULT_EPOCH + 11,
        DEFAULT_EPOCH + 5, // backwards: no new start
        DEFAULT_EPOCH + 11,
        DEFAULT_EPOCH + 12,
    ]));
    let calls = Arc::new(AtomicUsize::new(0));
    let (t, c) = (Arc::clone(&ticks), Arc::clone(&calls));
    let g = Entity::builder()
        .node(0)
        .clock(move || t.lock().unwrap().remove(0))
        .sequence_start(move || {
            c.fetch_add(1, Ordering::SeqCst);
            100
        })
        .build()
        .unwrap();
    let mut seqs = Vec::new();
    let mut expected_calls = Vec::new();
    for _ in 0..7 {
        seqs.push(seq(g.next_id().unwrap()));
        expected_calls.push(calls.load(Ordering::SeqCst));
    }
    assert_eq!(seqs, [100, 101, 102, 100, 101, 102, 100]);
    assert_eq!(expected_calls, [1, 1, 1, 2, 2, 2, 3]);
}

#[test]
fn borrowed_millisecond_starts_at_zero() {
    let g = Entity::builder()
        .node(0)
        .clock(|| DEFAULT_EPOCH + 7)
        .sequence_start(|| 4094)
        .build()
        .unwrap();
    let ids: Vec<i64> = (0..4).map(|_| g.next_id().unwrap()).collect();
    let parts: Vec<(i64, i64)> = ids.iter().map(|&v| (v >> 22, seq(v))).collect();
    assert_eq!(parts, [(7, 4094), (7, 4095), (8, 0), (8, 1)]);
}

#[test]
fn sequence_start_uses_only_low_12_bits() {
    for (start, want) in [(4096, 0), (4105, 9), (u32::MAX, 4095), (0x1234_5678, 0x678)] {
        let g = Entity::builder()
            .node(3)
            .clock(|| DEFAULT_EPOCH)
            .sequence_start(move || start)
            .build()
            .unwrap();
        let v = g.next_id().unwrap();
        assert_eq!(seq(v), want, "{start}");
        assert_eq!((v >> 12) & 1023, 3, "node untouched");
        assert_eq!(v >> 22, 0, "timestamp untouched");
    }
}

#[test]
fn generators_sharing_a_node_rarely_collide() {
    let (a, b) = (stepping(7), stepping(7));
    let n = 4096 * 5;
    let equal = (0..n)
        .filter(|_| a.next_id().unwrap() == b.next_id().unwrap())
        .count();
    // Expected about n / 4096 = 5.
    assert!(equal < 30, "{equal} collisions");
}

#[test]
fn generators_with_one_node_never_repeat_each_other() {
    let new = || Entity::builder().node(7).build().unwrap();
    let pair = [new(), new()];
    let ids: Vec<i64> = (0..40_000)
        .map(|i| pair[i % 2].next_id().unwrap())
        .collect();
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
    // A generator with its own clock or start keeps to itself, so tests stay predictable.
    assert_eq!(
        fixed(DEFAULT_EPOCH).next_id(),
        fixed(DEFAULT_EPOCH).next_id()
    );
}

#[test]
fn threads_with_their_own_generators_never_share_an_id() {
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = Entity::builder().node(8).build().unwrap();
            thread::spawn(move || {
                (0..20_000)
                    .map(|_| g.next_id().unwrap())
                    .collect::<Vec<i64>>()
            })
        })
        .collect();
    let ids: HashSet<i64> = handles
        .into_iter()
        .flat_map(|h| h.join().unwrap())
        .collect();
    assert_eq!(ids.len(), 160_000);
}

#[test]
fn default_start_streams_are_independent_per_generator() {
    let (a, b) = (stepping(0), stepping(0));
    let sa: Vec<i64> = (0..64).map(|_| seq(a.next_id().unwrap())).collect();
    let sb: Vec<i64> = (0..64).map(|_| seq(b.next_id().unwrap())).collect();
    assert_ne!(sa, sb);
}

#[test]
fn thread_safety_with_random_starts_and_moving_clock() {
    let t = Arc::new(AtomicI64::new(DEFAULT_EPOCH));
    let clock = Arc::clone(&t);
    // The clock advances one millisecond every 7 reads, so threads race to
    // start new milliseconds as well as within one.
    let g = Arc::new(
        Entity::builder()
            .node(9)
            .clock(move || {
                DEFAULT_EPOCH + (clock.fetch_add(1, Ordering::Relaxed) - DEFAULT_EPOCH) / 7
            })
            .build()
            .unwrap(),
    );
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let g = Arc::clone(&g);
            thread::spawn(move || {
                let ids: Vec<i64> = (0..20_000).map(|_| g.next_id().unwrap()).collect();
                assert!(ids.windows(2).all(|w| w[0] < w[1]), "per-thread order");
                ids
            })
        })
        .collect();
    let mut all = HashSet::new();
    for h in handles {
        for id in h.join().unwrap() {
            assert!(all.insert(id), "duplicate {id}");
        }
    }
    assert_eq!(all.len(), 160_000);
}
