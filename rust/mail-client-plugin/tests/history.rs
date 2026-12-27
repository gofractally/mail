//! Exercise the actual fetch, Vault calls, cache and merge in the Mail
//! plugin. The PsiDE scenario starts one step later, with just the encrypted
//! row this test produces. These keys belong exclusively to the test world.
mod common;

use common::{World, APP, CHAIN};
use mail_client_plugin::api::{self, CachedLetter, Inbox, Letter, Outbox, ReadState};
use mail_client_plugin::letters::{self, hex, unhex};
use psibase_client_plugin::host::{AppKey, DecapItem};
use psibase_client_plugin::Row;

fn fetched() -> World {
    let mut w = World::with(&["alice", "bob", "carol"]);
    let letter = Letter {
        from: "bob".into(),
        to: "alice".into(),
        id: vec![0x11; api::ID_LEN],
        subject: "Travel plans".into(),
        body: "Meet at the station at noon.".into(),
        time_ms: 1_700_000_000_000,
        in_reply_to: None,
    };
    let sealed = letters::seal(
        &letter,
        &CHAIN,
        APP,
        &w.people["alice"].receiver_key(),
        &w.people["bob"].own_key(api::OWN_KEY),
        &[23; 32],
        &[31; 32],
    )
    .unwrap();
    w.files.insert(
        ("bob".into(), "to/alice".into()),
        psio::to_pssz(&Outbox {
            letters: vec![sealed],
        }),
    );
    w.notices.insert(("alice".into(), "bob".into()));
    assert_eq!(w.inbox("alice").letters, [letters::message(&letter, true)]);
    w
}

fn local(world: &mut World, user: &str) -> Inbox {
    let reply = world
        .call(user, "cached_inbox", psio::to_pssz(&()))
        .unwrap();
    psio::from_pssz(&reply).unwrap()
}

fn fixture(world: &World) -> serde_json::Value {
    let (key, value) = world.devices["alice"].tables[CachedLetter::NAME]
        .first_key_value()
        .unwrap();
    let row: CachedLetter = psio::from_pssz(value).unwrap();
    let point = world.people["alice"].own_key("fetched");
    let context = [b"mail.fetched/1".as_slice(), &row.id, &row.nonce].concat();
    let secret = world.people["alice"].decap(
        &AppKey::plain("fetched"),
        &[DecapItem {
            eph: point.to_vec(),
            context: context.clone(),
        }],
    );
    let mut phone = serde_json::json!({
        "decap": [{"key":{"kind":"plain","label":"fetched"},"eph":hex(&point),"context":hex(&context),"secret":hex(&secret[0])}],
        "pub": [{"label":"fetched","value":hex(&point)}],
    });
    let second = phone.clone();
    phone["rows"] =
        serde_json::json!([{"table":CachedLetter::NAME,"key":hex(key),"value":hex(value)}]);
    serde_json::json!({"mac":phone, "phone":second})
}

#[test]
fn devices_scenario_opens_a_genuine_verified_fetch() {
    let mut w = fetched();
    if std::env::var_os("PRINT_MAIL_FIXTURE").is_some() {
        println!("MAIL_FIXTURE {}", fixture(&w));
    }
    let Some(path) = std::env::var_os("MAIL_DEVICE_SCENARIO") else {
        return;
    };
    let scenario: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mac = &scenario["fixtures"]["mac"]["rows"][0];
    let key = unhex(mac["key"].as_str().unwrap()).unwrap();
    let value = unhex(mac["value"].as_str().unwrap()).unwrap();
    let table = w
        .devices
        .get_mut("alice")
        .unwrap()
        .tables
        .get_mut(CachedLetter::NAME)
        .unwrap();
    assert!(table.insert(key, value).is_some());
    assert_eq!(scenario["fixtures"], fixture(&w));
    let before = w.table_writes;
    w.log.clear();
    let message = &w.inbox("alice").letters[0];
    assert_eq!(message.body, "Meet at the station at noon.");
    assert_eq!(message.from, "bob");
    assert!(message.unread);
    // The encrypted source digest exactly matches Bob's real outbox.
    // Re-fetching takes no first-contact decapsulation or cache write.
    assert_eq!(w.count("vault alice 3 "), 0);
    assert_eq!(w.count("vault alice 1 "), 1);
    assert_eq!(w.table_writes, before);
}

#[test]
fn cached_mail_stays_sealed_is_account_bound_and_works_offline() {
    let mut w = fetched();
    let row = w.devices["alice"].tables[CachedLetter::NAME]
        .values()
        .next()
        .unwrap()
        .clone();
    for text in ["Travel plans", "Meet at the station", "alice", "bob"] {
        assert!(
            !row.windows(text.len()).any(|b| b == text.as_bytes()),
            "{text}"
        );
    }
    w.files.clear();
    w.notices.clear();
    w.log.clear();
    let inbox = local(&mut w, "alice");
    assert_eq!(inbox.letters.len(), 1);
    assert_eq!(w.count("query"), 0);
    assert_eq!(w.inbox("alice"), inbox);
    w.devices.insert("carol".into(), w.devices["alice"].clone());
    assert!(local(&mut w, "carol").letters.is_empty());
    w.vault_locked = true;
    assert!(w.call("alice", "cached_inbox", psio::to_pssz(&())).is_err());
    w.vault_locked = false;
    assert!(w
        .call_from(
            "alice",
            "chat/view",
            "chat",
            "cached_inbox",
            psio::to_pssz(&())
        )
        .is_err());
}

#[test]
fn corrupt_miskeyed_and_malformed_rows_never_authenticate() {
    let mut w = fetched();
    let rows = w.devices["alice"].tables[CachedLetter::NAME].clone();
    let (key, value) = rows.first_key_value().unwrap();
    let mut tampered = value.clone();
    *tampered.last_mut().unwrap() ^= 1;
    let table = w
        .devices
        .get_mut("alice")
        .unwrap()
        .tables
        .get_mut(CachedLetter::NAME)
        .unwrap();
    table.clear();
    table.insert(key.clone(), tampered);
    table.insert(vec![4; 32], value.clone());
    table.insert(vec![3; 32], vec![0]);
    assert!(local(&mut w, "alice").letters.is_empty());
    // Re-fetching from the real file can repair the authentic key.
    assert_eq!(w.inbox("alice").letters.len(), 1);
    assert_eq!(local(&mut w, "alice").letters.len(), 1);
}

#[test]
fn read_markers_are_independent_and_repeated_opening_is_idempotent() {
    let mut w = fetched();
    for digit in ["11", "22", "11"] {
        w.call("alice", "mark_read", psio::to_pssz(&(digit.repeat(16),)))
            .unwrap();
    }
    assert_eq!(w.devices["alice"].len(ReadState::NAME), 2);
    assert!(!local(&mut w, "alice").letters[0].unread);
}

#[test]
fn notification_invalidates_a_warm_snapshot_without_touching_vault_or_files() {
    let mut w = fetched();
    let change = psio::to_pssz(&(CachedLetter::NAME.to_string(), vec![vec![0u8; 32]]));
    assert!(mail_client_plugin::badge::holds("alice"));
    w.log.clear();
    w.again("alice", "shared_changed", change.clone()).unwrap();
    assert!(!mail_client_plugin::badge::holds("alice"));
    assert!(w.log.is_empty());
    assert!(w
        .call_from("alice", "chat/view", "chat", "shared_changed", change)
        .is_err());
}

#[test]
fn multiple_pages_reopen_with_no_notices_or_files_including_a_maximum_body() {
    let mut w = World::with(&["alice", "bob"]);
    let mut outbox = Outbox::default();
    for i in 1..=35u8 {
        let letter = Letter {
            from: "bob".into(),
            to: "alice".into(),
            id: vec![i; api::ID_LEN],
            subject: "a".repeat(api::MAX_SUBJECT),
            body: "b".repeat(if i == 35 { api::MAX_BODY } else { 8 }),
            time_ms: 1_700_000_000_000 + i as u64,
            in_reply_to: Some(vec![0x7f; api::ID_LEN]),
        };
        outbox.letters.push(
            letters::seal(
                &letter,
                &CHAIN,
                APP,
                &w.people["alice"].receiver_key(),
                &w.people["bob"].own_key(api::OWN_KEY),
                &[i; 32],
                &[i + 40; 32],
            )
            .unwrap(),
        );
    }
    w.files
        .insert(("bob".into(), "to/alice".into()), psio::to_pssz(&outbox));
    w.notices.insert(("alice".into(), "bob".into()));
    let first = w.inbox("alice");
    assert_eq!(first.letters.len(), 35);
    assert_eq!(first.letters[0].body.len(), api::MAX_BODY);
    assert_eq!(w.devices["alice"].len(CachedLetter::NAME), 35);
    for message in &first.letters {
        w.call("alice", "mark_read", psio::to_pssz(&(message.id.clone(),)))
            .unwrap();
    }
    w.files.clear();
    w.notices.clear();
    w.log.clear();
    let before = w.table_writes;
    let saved = local(&mut w, "alice");
    assert_eq!(saved.letters.len(), 35);
    assert_eq!(saved.letters[0].body.len(), api::MAX_BODY);
    assert!(saved.letters.iter().all(|m| !m.unread));
    assert_eq!(
        w.table_writes, before,
        "no write or restamp during an unchanged read"
    );
    assert_eq!(w.count("query"), 0);
    assert_eq!(w.count("vault alice 3 "), 0, "no first-contact box opening");
}
