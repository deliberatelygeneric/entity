//! Shared cross-language test vectors from `spec/vectors.json`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use entityid::{Entity, Error, DEFAULT_EPOCH};
use serde_json::Value;

fn vectors() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../spec/vectors.json");
    let text = std::fs::read_to_string(path).expect("read spec/vectors.json");
    serde_json::from_str(&text).expect("parse spec/vectors.json")
}

fn int(v: &Value) -> i64 {
    match v {
        Value::String(s) => s.parse().expect("decimal string"),
        other => other.as_i64().expect("integer"),
    }
}

fn str_list(v: &Value) -> Vec<&str> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap())
        .collect()
}

#[test]
fn header() {
    let v = vectors();
    assert_eq!(v["version"], 1);
    assert_eq!(int(&v["epoch"]), DEFAULT_EPOCH);
    assert_eq!(int(&v["max_value"]), i64::MAX);
}

#[test]
fn valid_vectors_parse() {
    let v = vectors();
    let valid = v["valid"].as_array().unwrap();
    assert!(!valid.is_empty());
    for case in valid {
        let id = case["id"].as_str().unwrap();
        let prefix = case["prefix"].as_str().unwrap();
        let p = entityid::parse(id).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert_eq!(p.prefix, prefix, "{id}");
        assert_eq!(p.value, int(&case["value"]), "{id}");
        assert_eq!(p.timestamp, int(&case["timestamp"]), "{id}");
        assert_eq!(i64::from(p.node), int(&case["node"]), "{id}");
        assert_eq!(i64::from(p.sequence), int(&case["sequence"]), "{id}");
        assert_eq!(p.secret, case["secret"].as_bool().unwrap(), "{id}");
        assert!(entityid::is_valid(id, None), "{id}");
        assert!(entityid::is_valid(id, Some(prefix)), "{id}");
        assert!(!entityid::is_valid(id, Some("other")), "{id}");
        // Same results through a generator with the default epoch.
        let g = Entity::builder().node(0).build().unwrap();
        assert_eq!(g.parse(id).unwrap(), p);
    }
}

#[test]
fn valid_vectors_encode() {
    let v = vectors();
    for case in v["valid"].as_array().unwrap() {
        if case["secret"].as_bool().unwrap() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let prefix = case["prefix"].as_str().unwrap();
        assert_eq!(entityid::encode(prefix, int(&case["value"])).unwrap(), id);
    }
}

#[test]
fn decode_vectors() {
    let v = vectors();
    for case in v["valid"].as_array().unwrap() {
        if case["secret"].as_bool().unwrap() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let prefix = case["prefix"].as_str().unwrap();
        assert_eq!(entityid::decode(prefix, id), Ok(int(&case["value"])));
    }
    let errors = v["decode_errors"].as_array().unwrap();
    assert!(!errors.is_empty());
    for case in errors {
        let field = |key: &str| case[key].as_str().unwrap();
        let err = entityid::decode(field("prefix"), field("id")).expect_err(field("reason"));
        let kind = match err {
            Error::InvalidPrefix(_) => "invalid_prefix",
            Error::InvalidId(_) => "invalid_id",
            _ => "another error",
        };
        assert_eq!(kind, field("error"), "{}", field("reason"));
        assert!(
            !format!("{err} {err:?}").contains("0JEZkG9znA"),
            "error leaks the ID: {err:?}"
        );
    }
}

#[test]
fn invalid_vectors() {
    let v = vectors();
    let invalid = str_list(&v["invalid"]);
    assert!(!invalid.is_empty());
    for id in invalid {
        let err = entityid::parse(id).expect_err(id);
        assert!(
            matches!(err, Error::InvalidId(_) | Error::InvalidPrefix(_)),
            "{id}: {err:?}"
        );
        assert!(
            !format!("{err} {err:?}").contains("0123456789ABCDEFGHIJ"),
            "error leaks the secret part: {err:?}"
        );
        assert!(!entityid::is_valid(id, None), "{id}");
    }
}

#[test]
fn invalid_prefixes() {
    let v = vectors();
    let g = Entity::builder().node(0).build().unwrap();
    for prefix in str_list(&v["invalid_prefixes"]) {
        assert!(
            matches!(g.generate(prefix), Err(Error::InvalidPrefix(_))),
            "{prefix}"
        );
        assert!(
            matches!(g.secret(prefix), Err(Error::InvalidPrefix(_))),
            "{prefix}"
        );
        assert!(
            matches!(entityid::encode(prefix, 1), Err(Error::InvalidPrefix(_))),
            "{prefix}"
        );
        assert!(entityid::generate(prefix).is_err(), "{prefix}");
        assert!(entityid::secret(prefix).is_err(), "{prefix}");
    }
}

#[test]
fn base62_vectors() {
    let v = vectors();
    for case in v["base62"].as_array().unwrap() {
        let value = int(&case["value"]);
        let encoded = case["encoded"].as_str().unwrap();
        assert_eq!(
            entityid::encode("x", value).unwrap(),
            format!("x_{encoded}")
        );
        assert_eq!(
            entityid::parse(&format!("x_{encoded}")).unwrap().value,
            value
        );
    }
}

#[test]
fn first_id_vectors() {
    let v = vectors();
    let first = v["first_ids"].as_array().unwrap();
    assert!(!first.is_empty());
    for case in first {
        let ms = int(&case["timestamp"]);
        let value = entityid::first_id_at(ms).unwrap();
        assert_eq!(value, int(&case["value"]));
        let p = entityid::parse(&entityid::encode("x", value).unwrap()).unwrap();
        assert_eq!((p.timestamp, p.node, p.sequence), (ms, 0, 0));
    }
    let invalid = v["invalid_timestamps"].as_array().unwrap();
    assert!(!invalid.is_empty());
    for ms in invalid.iter().map(int).chain([i64::MIN, i64::MAX]) {
        assert_eq!(entityid::first_id_at(ms), Err(Error::InvalidValue(ms)));
    }
}

#[test]
fn first_id_at_uses_the_generators_epoch() {
    let g = Entity::builder()
        .node(1)
        .epoch(1000)
        .clock(|| 1005)
        .sequence_start(|| 0)
        .build()
        .unwrap();
    let (lo, hi) = (g.first_id_at(1005).unwrap(), g.first_id_at(1006).unwrap());
    assert_eq!(lo, 5 << 22);
    assert!((lo..hi).contains(&g.next_id().unwrap()));
    assert!(g.first_id_at(999).is_err());
}

#[test]
fn generation_vector() {
    let v = vectors();
    let gen = &v["generation"];
    let clock: Arc<Vec<i64>> = Arc::new(gen["clock"].as_array().unwrap().iter().map(int).collect());
    let expected: Vec<i64> = gen["values"].as_array().unwrap().iter().map(int).collect();
    let tick = Arc::new(AtomicUsize::new(0));
    let (c, t) = (Arc::clone(&clock), Arc::clone(&tick));
    let starts: Arc<Vec<u32>> = Arc::new(
        gen["sequence_starts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| u32::try_from(int(v)).unwrap())
            .collect(),
    );
    let drawn = Arc::new(AtomicUsize::new(0));
    let (s, d) = (Arc::clone(&starts), Arc::clone(&drawn));
    let g = Entity::builder()
        .node(int(&gen["node"]) as u16)
        .clock(move || c[t.fetch_add(1, Ordering::SeqCst)])
        .sequence_start(move || s[d.fetch_add(1, Ordering::SeqCst)])
        .build()
        .unwrap();
    let got: Vec<i64> = (0..clock.len()).map(|_| g.next_id().unwrap()).collect();
    assert_eq!(got, expected);
    assert_eq!(
        tick.load(Ordering::SeqCst),
        clock.len(),
        "one clock read per ID"
    );
    assert_eq!(
        drawn.load(Ordering::SeqCst),
        starts.len(),
        "every sequence start consumed"
    );
}
