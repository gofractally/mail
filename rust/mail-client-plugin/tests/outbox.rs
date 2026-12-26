//! Interleave real sealed sends at the Files commit boundary.
mod common;

use common::{Race, World};
use mail_client_plugin::api::Outbox;

fn key() -> (String, String) {
    ("alice".into(), "to/bob".into())
}

#[test]
fn a_concurrent_create_or_append_preserves_both_letters_and_the_original_seal() {
    for existing in [false, true] {
        let mut world = World::with(&["alice", "bob"]);
        let mut expected = Vec::new();
        if existing {
            expected.push(world.send("alice", "bob", "Earlier", "", "").unwrap().id);
        }
        // Capture a valid competing update and schedule it just after our read.
        let before = world.files.clone();
        expected.push(world.send("alice", "bob", "Phone", "", "").unwrap().id);
        world
            .races
            .push_back(Race::Put(world.files[&key()].clone()));
        world.files = before;
        world.notices.clear();
        world.log.clear();
        world.attempts.clear();
        world.version_reads = 0;

        let sent = world.send("alice", "bob", "Laptop", "", "").unwrap();
        expected.push(sent.id);
        expected.sort();
        let mut received: Vec<_> = world
            .inbox("bob")
            .letters
            .into_iter()
            .map(|m| m.id)
            .collect();
        received.sort();
        assert_eq!(received, expected);
        assert_eq!(world.sent("alice").len(), expected.len());
        assert_eq!(world.count("tx"), 1);
        assert_eq!(world.count("write"), 1);
        assert_eq!(world.version_reads, 2);
        assert_eq!(world.attempts.len(), 2);
        let last = |bytes: &[u8]| {
            psio::from_pssz::<Outbox>(bytes)
                .unwrap()
                .letters
                .pop()
                .unwrap()
        };
        assert_eq!(last(&world.attempts[0]), last(&world.attempts[1]));
    }
}

#[test]
fn seeing_the_same_sealed_letter_on_retry_is_success_without_a_second_append() {
    let mut world = World::with(&["alice", "bob"]);
    world.races.push_back(Race::Replay);
    let sent = world.send("alice", "bob", "Once", "", "").unwrap();
    let messages = world.inbox("bob").letters;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, sent.id);
    assert_eq!(world.attempts.len(), 1);
    assert_eq!(world.count("write"), 0);
}

#[test]
fn contention_stops_after_three_conditional_writes_and_preserves_the_latest_file() {
    let mut other = World::with(&["alice", "bob"]);
    let mut world = World::with(&["alice", "bob"]);
    for subject in ["One", "Two", "Three"] {
        other.send("alice", "bob", subject, "", "").unwrap();
        world
            .races
            .push_back(Race::Put(other.files[&key()].clone()));
    }
    let error = world.send("alice", "bob", "Laptop", "", "").unwrap_err();
    assert!(error.contains("changed"), "{error}");
    assert_eq!(world.attempts.len(), 3);
    assert_eq!(world.files, other.files);
    assert_eq!(world.count("write"), 0);
    assert_eq!(world.count("tx"), 1);
}

#[test]
fn a_corrupt_conflicting_outbox_is_never_replaced() {
    let mut world = World::with(&["alice", "bob"]);
    world.races.push_back(Race::Put(b"junk".to_vec()));
    assert!(world.send("alice", "bob", "Laptop", "", "").is_err());
    assert_eq!(world.attempts.len(), 1);
    assert_eq!(world.files[&key()], b"junk");
}

#[test]
fn errors_are_not_conflicts_and_never_trigger_a_blind_write() {
    for error in ["declined", "no such method", "timeout"] {
        let mut world = World::with(&["alice", "bob"]);
        world.fail_write = Some(error.into());
        assert!(world
            .send("alice", "bob", "Laptop", "", "")
            .unwrap_err()
            .contains(error));
        assert_eq!(world.attempts.len(), 1);
        assert_eq!(world.version_reads, 1);
        assert!(world.files.is_empty());
    }
}
