//! Moving a history from one machine to a server.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::world::{Person, Scratch, Server, everything, notes, place_all, sign, ssh_sign, until};
use hone_node::{Node, Verdict, View};
use hone_protocol::{Event, Id, Scope};
use hone_store::{
    Access, Batch, Connection, EventStore, Local, NotHandedOver, Remote, StoreError, hand_over,
};
use serde_json::Value;

fn by(name: &str) -> impl FnOnce(&[u8]) -> Result<Value, String> {
    move |message| Ok(ssh_sign(name, message))
}

fn local(path: &Path) -> Local {
    Local::open(path).expect("a history of this machine")
}

/// A history of this machine with some notes, and who wrote it.
fn alone(scratch: &Scratch, texts: &[&str]) -> (PathBuf, Person, Id) {
    let anna = Person::new("Anna");
    let created = anna.creates_tenant();
    let tenant = created.id();
    let path = scratch.file("Anna");
    let store = local(&path);
    place_all(&store, vec![created]);
    for text in texts {
        place_all(&store, vec![anna.note(Scope::Tenant, text)]);
    }
    (path, anna, tenant)
}

fn grows(path: &Path, anna: &Person) {
    place_all(&local(path), vec![anna.note(Scope::Tenant, "still here")]);
}

/// The history of `schemas/tests/judge/tenancy.json` holds rejected events and a deleted project.
#[test]
fn a_whole_history_moves_with_its_verdicts() {
    let scratch = Scratch::new("moving");
    let case = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schemas/tests/judge/tenancy.json"
    );
    let case: Value = serde_json::from_slice(&std::fs::read(case).expect("a case")).expect("JSON");
    let entries = case["events"].as_array().expect("events");
    let events = entries
        .iter()
        .map(|entry| Event::from_value(entry["event"].clone()).expect("an event"));
    let path = scratch.file("Anna");
    let store = Arc::new(local(&path));
    place_all(store.as_ref(), events.collect());
    let mut own = Node::new(Arc::clone(&store) as Arc<dyn EventStore>, View::Whole);
    own.advance().expect("advance");
    let plugin = store.keep(b"a plugin").expect("kept");
    let before = everything(store.as_ref());
    let tenant = before.records[0].id;

    let server = Server::start(&scratch.0.join("server"), &["Anna"]);
    hand_over(&path, &server.url, by("Anna")).expect("handed over");
    let first = Event::from_value(entries[0]["event"].clone()).expect("an event");
    let again = Batch {
        events: vec![first.clone()],
        condition: None,
    };
    let outcome = store.submit(&again);
    assert_eq!(outcome, Err(StoreError::HandedOver), "though open already");
    assert_eq!(Local::open(&path).err(), Some(StoreError::HandedOver));
    drop((own, store));

    let whole = Arc::new(local(&scratch.file(&format!("server/{tenant}"))));
    let mut judged = Node::new(Arc::clone(&whole) as Arc<dyn EventStore>, View::Whole);
    judged.advance().expect("advance");
    let after = everything(whole.as_ref());
    assert_eq!(after.records.len(), entries.len());
    let mut erased = 0;
    for ((old, new), entry) in before.records.iter().zip(&after.records).zip(entries) {
        let same = |record: &hone_store::Record| {
            let record = record.clone();
            (
                record.position,
                record.time,
                record.id,
                record.hash,
                record.scope,
                record.event,
            )
        };
        assert_eq!(same(old), same(new));
        let verdict = match judged.verdict(new.position).expect("a verdict") {
            Verdict::Accepted => "accepted",
            Verdict::Rejected { code, .. } => code,
            Verdict::Undecided { .. } => {
                assert!(new.event.is_none(), "at {}", new.position);
                erased += 1;
                continue;
            }
        };
        assert_eq!(verdict, entry["code"].as_str().unwrap_or("accepted"));
    }
    assert!(erased > 5, "the deleted project stays deleted");

    let access = Access {
        server: server.url.clone(),
        tenant,
        device: first.device(),
        sign: Arc::new(|message| sign("device-anna", message)),
    };
    let anna = Remote::open(&path, access).expect("now a copy");
    until("online", || anna.connection() == Connection::Online);
    until("the content", || {
        whole.content(&plugin) == Ok(Some(b"a plugin".to_vec()))
    });
    // Anna is a member of the top layer and reads every layer, but no personal secrets are lost.
    let copy = everything(&anna);
    assert_eq!(copy.through, before.through);
    assert!(
        copy.records
            .iter()
            .all(|record| before.records.contains(record))
    );
}

#[test]
fn a_history_of_several_parts_moves() {
    let scratch = Scratch::new("large");
    let texts: Vec<String> = (0..12)
        .map(|number| format!("{number}{}", "x".repeat(1_000_000)))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let (path, anna, tenant) = alone(&scratch, &texts);
    let server = Server::start(&scratch.0.join("server"), &["Anna"]);
    hand_over(&path, &server.url, by("Anna")).expect("handed over");
    let whole = local(&scratch.file(&format!("server/{tenant}")));
    assert_eq!(notes(&whole), texts);
    let remote = Remote::open(&path, anna.access(&server.url, tenant)).expect("a copy");
    until("online", || remote.connection() == Connection::Online);
    assert_eq!(notes(&remote), texts, "nothing is fetched again or lost");
}

#[test]
fn what_is_declined_stays_and_grows() {
    let scratch = Scratch::new("declined");
    let (path, anna, tenant) = alone(&scratch, &["one"]);
    let copied = scratch.file("copied");
    let server = Server::start(&scratch.0.join("server"), &["Anna"]);
    let declined = hand_over(&path, &server.url, by("Mallory"));
    assert!(matches!(declined, Err(NotHandedOver::Declined(_))));
    grows(&path, &anna);
    let unsigned = hand_over(&path, &server.url, |_| Err("no key".into()));
    assert_eq!(unsigned, Err(NotHandedOver::Unsigned("no key".into())));
    grows(&path, &anna);
    let nowhere = hand_over(&path, "http://127.0.0.1:1", by("Anna"));
    assert!(matches!(
        nowhere,
        Err(NotHandedOver::Unreachable { open: false, .. })
    ));
    grows(&path, &anna);

    // A copy of the file made before goes its own way and is not mixed in.
    std::fs::copy(&path, &copied).expect("copied");
    hand_over(&path, &server.url, by("Anna")).expect("handed over");
    let again = hand_over(&path, &server.url, by("Anna"));
    assert_eq!(again, Err(NotHandedOver::Store(StoreError::HandedOver)));
    grows(&copied, &anna);
    let declined = hand_over(&copied, &server.url, by("Anna"));
    assert!(
        matches!(&declined, Err(NotHandedOver::Declined(message)) if message.contains("tenant-exists")),
        "{declined:?}"
    );
    grows(&copied, &anna);
    let whole = local(&scratch.file(&format!("server/{tenant}")));
    assert_eq!(everything(&whole).through, 5);

    let empty = scratch.file("empty");
    drop(local(&empty));
    assert!(matches!(
        hand_over(&empty, &server.url, by("Anna")),
        Err(NotHandedOver::Store(StoreError::Unreadable(_)))
    ));
}

/// Takes the announcement and ends the connection at the first part.
fn breaks_off() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}", listener.local_addr().expect("an address"));
    std::thread::spawn(move || {
        for (index, connection) in listener.incoming().enumerate() {
            let mut connection = connection.expect("a connection");
            let mut request = vec![0; 1 << 16];
            let _ = connection.read(&mut request);
            if index == 0 {
                let body = r#"{"missing":0}"#;
                let length = body.len();
                let _ = write!(
                    connection,
                    "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
                );
            }
        }
    });
    url
}

/// Where nobody knows whether the server has the history, no position is given any more.
#[test]
fn an_open_end_is_settled_by_trying_again() {
    let scratch = Scratch::new("open-end");
    let (path, anna, tenant) = alone(&scratch, &["one"]);
    let broken = hand_over(&path, &breaks_off(), by("Anna"));
    assert!(
        matches!(broken, Err(NotHandedOver::Unreachable { open: true, .. })),
        "{broken:?}"
    );
    assert_eq!(Local::open(&path).err(), Some(StoreError::HandedOver));
    let access = |server: &Server| anna.access(&server.url, tenant);
    let server = Server::start(&scratch.0.join("server"), &["Anna"]);
    assert!(Remote::open(&path, access(&server)).is_err());
    let unreachable = hand_over(&path, "http://127.0.0.1:1", by("Anna"));
    assert!(matches!(
        unreachable,
        Err(NotHandedOver::Unreachable { open: true, .. })
    ));
    let unlisted = hand_over(&path, &server.url, by("Mallory"));
    assert!(
        matches!(unlisted, Err(NotHandedOver::Unreachable { open: true, .. })),
        "says nothing about the history: {unlisted:?}"
    );
    assert_eq!(Local::open(&path).err(), Some(StoreError::HandedOver));

    let before = std::fs::read(&path).expect("readable");
    hand_over(&path, &server.url, by("Anna")).expect("handed over");
    let remote = Remote::open(&path, access(&server)).expect("a copy");
    until("online", || remote.connection() == Connection::Online);
    drop(remote);
    // The same as if the last answer had been lost.
    std::fs::write(&path, before).expect("written");
    hand_over(&path, &server.url, by("Anna")).expect("the server has it");
    assert!(Remote::open(&path, access(&server)).is_ok());
}
