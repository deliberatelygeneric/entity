//! `ENTITY_NODE_ID` handling. The environment is process-global, so every
//! test in this binary holds `ENV_LOCK` while it touches it.

use std::sync::{Mutex, MutexGuard};

use entityid::{Entity, Error};

static ENV_LOCK: Mutex<()> = Mutex::new(());
const VAR: &str = "ENTITY_NODE_ID";

fn lock() -> MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn node_from_env() {
    let _g = lock();
    std::env::set_var(VAR, "321");
    assert_eq!(Entity::new().unwrap().node(), 321);
    assert_eq!(Entity::builder().node(4).build().unwrap().node(), 4); // explicit wins
    for ok in ["0", "1023", "0007"] {
        std::env::set_var(VAR, ok);
        assert_eq!(
            Entity::new().unwrap().node(),
            ok.parse::<u16>().unwrap(),
            "{ok}"
        );
    }
    std::env::remove_var(VAR);
}

#[test]
fn bad_node_env() {
    let _g = lock();
    for raw in [
        "1024", "-1", "abc", "1.5", "\u{b2}", " 1", "1 ", "+1", "00001", "99999",
    ] {
        std::env::set_var(VAR, raw);
        assert_eq!(
            Entity::new().unwrap_err(),
            Error::InvalidNode(raw.to_string()),
            "{raw:?}"
        );
        // An explicit node does not consult the environment.
        assert!(Entity::builder().node(1).build().is_ok());
    }
    std::env::remove_var(VAR);
}

#[test]
fn empty_env_means_unset() {
    let _g = lock();
    std::env::set_var(VAR, "");
    assert!(Entity::new().unwrap().node() <= 1023);
    std::env::remove_var(VAR);
}

#[test]
fn random_node_in_range() {
    let _g = lock();
    std::env::remove_var(VAR);
    let nodes: Vec<u16> = (0..200).map(|_| Entity::new().unwrap().node()).collect();
    assert!(nodes.iter().all(|&n| n <= 1023));
    // 200 draws from 1024 values are essentially never all equal.
    assert!(nodes.iter().any(|&n| n != nodes[0]));
}

#[test]
fn default_generator_uses_env_and_retries_after_error() {
    // The only test that touches the process-wide default generator.
    let _g = lock();
    std::env::set_var(VAR, "nope");
    assert_eq!(
        entityid::generate("user"),
        Err(Error::InvalidNode("nope".into()))
    );
    assert!(entityid::next_id().is_err());
    assert!(entityid::secret("sk").is_err());
    // Parsing never needs a generator.
    assert!(entityid::is_valid("user_00000000000", Some("user")));

    std::env::set_var(VAR, "17");
    let id = entityid::generate("user").unwrap();
    assert_eq!(entityid::parse(&id).unwrap().node, 17);

    // Once created, the default generator is fixed for the process.
    std::env::set_var(VAR, "18");
    let id = entityid::secret("sk").unwrap();
    assert_eq!(entityid::parse(&id).unwrap().node, 17);
    std::env::remove_var(VAR);
}
