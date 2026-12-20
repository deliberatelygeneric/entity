//! Generator behaviour, mirroring the reference test suite.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use entityid::{Entity, Error, ALPHABET, DEFAULT_EPOCH, MAX_VALUE};

fn fixed(ms: i64) -> Entity {
    Entity::builder().node(1).clock(move || ms).build().unwrap()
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
    let ticks = Arc::new(std::sync::Mutex::new(vec![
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
    for epoch in [-1, i64::MIN] {
        assert_eq!(
            Entity::builder().node(0).epoch(epoch).build().unwrap_err(),
            Error::InvalidEpoch(epoch)
        );
    }
    assert!(Entity::builder().node(0).epoch(0).build().is_ok());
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
