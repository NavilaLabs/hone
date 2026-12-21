//! The contract of the port, and what a connection that comes and goes, and rights that change,
//! add to it.

use std::sync::Arc;
use std::time::Duration;

use crate::contract::{self, Fixture, batch, settle};
use crate::world::{Person, World, everything, notes, place_all, until};
use hone_node::{Node, Verdict, View};
use hone_protocol::{Event, Hash, Id, Part, Scope};
use hone_store::{
    Batch, Condition, Connection, EventStore, Local, Outcome, Refusal, Remote, Revision, Selected,
    Selection, StoreError,
};
use serde_json::{Value, json};

struct OnServer {
    store: Remote,
    world: World,
}

impl Fixture for OnServer {
    fn store(&self) -> &dyn EventStore {
        &self.store
    }

    fn projects(&self) -> [Id; 2] {
        self.world.projects
    }

    fn note(&self, scope: Scope, payload: Value) -> Event {
        self.world.anna.event(scope, "x-note", payload)
    }
}

#[test]
fn remote_keeps_the_contract() {
    contract::run("remote", |case| {
        let world = World::new(&format!("contract-{case}"));
        OnServer {
            store: world.join(&world.anna),
            world,
        }
    });
}

fn revision(store: &dyn EventStore) -> Revision {
    store
        .wait(Revision::default(), Duration::ZERO)
        .expect("wait")
}

fn guarded(event: &Event, scope: Scope, after: u64) -> Batch {
    Batch {
        condition: Some(Condition {
            unchanged: Selection::Of(vec![Selected::Within(scope)]),
            after,
        }),
        ..batch(&[event])
    }
}

/// A partial view decides like the whole one or not at all.
fn agrees(remote: &Arc<Remote>, whole: Local) {
    let mut whole = Node::new(Arc::new(whole), View::Whole);
    whole.advance().expect("advance");
    let mut part = Node::new(Arc::clone(remote) as Arc<dyn EventStore>, View::Partial);
    part.advance().expect("advance");
    for record in everything(remote.as_ref()).records {
        let verdict = part.verdict(record.position).expect("a verdict");
        if !matches!(verdict, Verdict::Undecided { .. }) {
            assert_eq!(Some(verdict), whole.verdict(record.position));
        }
    }
}

#[test]
fn work_without_a_connection_is_handed_over_later() {
    let mut world = World::new("offline");
    let [one, two] = world.projects.map(Scope::Project);
    let anna = world.join(&world.anna);
    let known = everything(&anna).through;
    world.server.stop();
    let first = world.anna.note(one, "first");
    let guarded_by_one = guarded(&world.anna.note(two, "overtaken"), one, known);
    let last = world.anna.note(two, "last");
    for batch in [batch(&[&first]), guarded_by_one.clone(), batch(&[&last])] {
        assert_eq!(anna.submit(&batch), Ok(Outcome::Waiting));
        assert_eq!(anna.submit(&batch), Ok(Outcome::Waiting), "kept once");
    }
    until("offline", || {
        matches!(anna.connection(), Connection::Offline(_))
    });
    assert_eq!(everything(&anna).through, known, "still readable");
    drop(anna);

    // What another device wrote meanwhile fails the condition.
    place_all(&world.whole(), vec![world.bob.note(one, "from Bob")]);
    let anna = world.open(&world.anna);
    let waiting = anna.unsettled().expect("unsettled");
    assert_eq!(waiting.len(), 3, "a restart loses nothing");
    assert!(waiting.iter().all(|waiting| waiting.refusal.is_none()));
    assert_eq!(anna.dismiss(first.id()), Ok(()));
    assert_eq!(anna.unsettled().expect("unsettled").len(), 3, "it waits");

    world.server.resume();
    until("handed over", || {
        let left = anna.unsettled().expect("unsettled");
        left.len() == 1 && left[0].refusal.is_some()
    });
    assert_eq!(notes(&anna), ["from Bob", "first", "last"]);
    let left = anna.unsettled().expect("unsettled").remove(0);
    assert_eq!(left.batch, guarded_by_one);
    assert_eq!(left.refusal, Some(Refusal::ConditionFailed));
    anna.dismiss(left.batch.events[0].id()).expect("dismiss");
    assert_eq!(anna.unsettled(), Ok(Vec::new()));
}

#[test]
fn a_lost_answer_is_asked_for_again() {
    let mut world = World::new("lost-answer");
    let one = Scope::Project(world.projects[0]);
    let anna = world.join(&world.anna);
    let known = everything(&anna).through;
    world.server.stop();
    // The server placed the batch and somebody wrote after it, but the device never heard.
    let batch = guarded(&world.anna.note(one, "mine"), one, known);
    assert_eq!(anna.submit(&batch), Ok(Outcome::Waiting));
    let whole = world.whole();
    assert_eq!(
        whole.submit(&batch),
        Ok(Outcome::Positioned(vec![known + 1]))
    );
    place_all(&whole, vec![world.bob.note(one, "later")]);
    drop(whole);
    world.server.resume();
    until("settled", || {
        anna.unsettled().expect("unsettled").is_empty()
    });
    assert_eq!(
        anna.submit(&batch),
        Ok(Outcome::Positioned(vec![known + 1]))
    );
}

#[test]
fn a_gained_project_comes_whole_and_a_lost_one_goes() {
    let world = World::new("rights");
    let two = world.projects[1];
    let ticket = Scope::Part {
        project: two,
        part: Part::Ticket(Id::generate()),
    };
    let anna = world.join(&world.anna);
    let older: Vec<Event> = (0..150)
        .map(|number| world.anna.note(ticket, &format!("secret-{number}")))
        .collect();
    for chunk in older.chunks(50) {
        settle(&anna, &batch(&chunk.iter().collect::<Vec<_>>()));
    }
    let bob = Arc::new(world.join(&world.bob));
    until("complete", || {
        everything(bob.as_ref()).through == everything(&anna).through
    });
    assert_eq!(notes(bob.as_ref()), [""; 0]);
    assert!(!world.scratch.holds("Bob", "secret-"));
    let before = revision(bob.as_ref());

    let added = world.anna.changes_member("member.added", two, &world.bob);
    settle(&anna, &batch(&[&added]));
    until("the project", || !notes(bob.as_ref()).is_empty());
    assert_eq!(notes(bob.as_ref()).len(), 150, "never a part of it");
    let gained = revision(bob.as_ref());
    assert!(!gained.continues(before), "older records came in");
    until("the event", || {
        everything(bob.as_ref()).through == everything(&anna).through
    });
    agrees(&bob, world.whole());
    assert!(world.scratch.holds("Bob", "secret-149"));

    let removed = world.anna.changes_member("member.removed", two, &world.bob);
    let after = world.anna.note(ticket, "secret-after");
    settle(&anna, &batch(&[&removed, &after]));
    until("gone", || notes(bob.as_ref()).is_empty());
    assert!(!revision(bob.as_ref()).continues(gained));
    until("overwritten", || !world.scratch.holds("Bob", "secret-"));
    let scope = Scope::Project(two);
    let records = everything(bob.as_ref()).records;
    assert!(records.iter().all(|record| !scope.contains(&record.scope)));
    agrees(&bob, world.whole());

    // What the removed member still writes there is refused, and the rest works on.
    let refused = world.bob.note(scope, "too late");
    assert_eq!(
        settle(bob.as_ref(), &batch(&[&refused])),
        Outcome::Refused(Refusal::NotAllowed(refused.id()))
    );
    let own = world.bob.note(Scope::Project(world.projects[0]), "mine");
    assert!(matches!(
        settle(bob.as_ref(), &batch(&[&own])),
        Outcome::Positioned(_)
    ));

    let again = world.anna.changes_member("member.added", two, &world.bob);
    settle(&anna, &batch(&[&again]));
    until("again", || notes(bob.as_ref()).len() == 152);
}

#[test]
fn a_revoked_device_keeps_what_it_has_and_gets_nothing_more() {
    let world = World::new("revoked");
    let one = Scope::Project(world.projects[0]);
    let anna = world.join(&world.anna);
    let bob = world.join(&world.bob);
    settle(&anna, &batch(&[&world.anna.note(one, "before")]));
    until("before", || notes(&bob) == ["before"]);
    let revoked = world.anna.event(
        Scope::Tenant,
        "device.revoked",
        json!({ "device": world.bob.device.to_string(), "reason": "Lost" }),
    );
    settle(&anna, &batch(&[&revoked]));
    until("turned away", || bob.connection() == Connection::TurnedAway);
    settle(&anna, &batch(&[&world.anna.note(one, "after")]));
    let waiting = batch(&[&world.bob.note(one, "from the lost device")]);
    assert_eq!(bob.submit(&waiting), Ok(Outcome::Waiting));
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(bob.connection(), Connection::TurnedAway);
    assert_eq!(notes(&bob), ["before"]);
    assert_eq!(notes(&world.whole()), ["before", "after"]);
    assert_eq!(bob.unsettled().expect("unsettled")[0].batch, waiting);
}

#[test]
fn a_new_device_asks_and_waits_until_it_is_certified() {
    let world = World::new("asking");
    let anna = world.join(&world.anna);
    let laptop = Person {
        device: Id::generate(),
        ..world.bob.clone()
    };
    // Another device of the same name would have the same key; only its ID counts here.
    let bob = world.open(&laptop);
    until("turned away", || bob.connection() == Connection::TurnedAway);
    let note = batch(&[&laptop.note(Scope::Project(world.projects[0]), "early")]);
    assert_eq!(
        bob.submit(&batch(&[&laptop.requests()])),
        Ok(Outcome::Waiting)
    );
    until("asked", || bob.unsettled().expect("unsettled").is_empty());
    until("online", || bob.connection() == Connection::Online);
    assert_eq!(bob.submit(&note), Ok(Outcome::Waiting));
    let scopes = |remote: &Remote| -> Vec<Scope> {
        let mut scopes: Vec<_> = everything(remote)
            .records
            .iter()
            .map(|record| record.scope)
            .collect();
        scopes.sort_unstable();
        scopes.dedup();
        scopes
    };
    assert_eq!(scopes(&bob), [Scope::Tenant]);
    settle(&anna, &batch(&[&world.anna.certifies(&laptop)]));
    until("written", || notes(&bob) == ["early"]);
    assert!(scopes(&bob).contains(&Scope::Layer(world.tenant)));
}

#[test]
fn a_request_that_is_not_valid_is_refused() {
    let world = World::new("bad-request");
    let stranger = Person::new("Mallory");
    let mallory = world.open(&stranger);
    let request = stranger.requests();
    assert_eq!(
        settle(&mallory, &batch(&[&request])),
        Outcome::Refused(Refusal::NotAllowed(request.id()))
    );
}

#[test]
fn one_of_several_exchanges_and_another_takes_its_place() {
    let world = World::new("several");
    let one = Scope::Project(world.projects[0]);
    let first = world.join(&world.anna);
    let second = world.open(&world.anna);
    until("elsewhere", || second.connection() == Connection::Elsewhere);
    let outcome = settle(
        &second,
        &batch(&[&world.anna.note(one, "through the first")]),
    );
    assert!(matches!(outcome, Outcome::Positioned(_)));
    drop(first);
    until("its turn", || second.connection() == Connection::Online);
    settle(&second, &batch(&[&world.anna.note(one, "alone")]));
    assert_eq!(notes(&world.whole()), ["through the first", "alone"]);
}

#[test]
fn content_reaches_other_devices() {
    let mut world = World::new("content");
    let anna = world.join(&world.anna);
    let bob = world.join(&world.bob);
    let hash = anna.keep(b"a plugin").expect("kept");
    // An event is sent after the content it may name.
    settle(&anna, &batch(&[&world.anna.note(Scope::Tenant, "uses it")]));
    assert_eq!(bob.content(&hash), Ok(Some(b"a plugin".to_vec())));
    let missing = Hash::of(b"never kept");
    assert_eq!(bob.content(&missing), Ok(None));
    let damaged = anna.keep(b"another plugin").expect("kept");
    settle(&anna, &batch(&[&world.anna.note(Scope::Tenant, "too")]));
    let file = world.scratch.file(&format!("server/{}", world.tenant));
    rusqlite::Connection::open(file)
        .and_then(|file| {
            let change = "UPDATE contents SET bytes = x'00' WHERE hash = ?1";
            file.execute(change, [damaged.to_string()])
        })
        .expect("changed");
    assert!(matches!(
        bob.content(&damaged),
        Err(StoreError::Unreachable(_))
    ));
    world.server.stop();
    assert_eq!(bob.content(&hash), Ok(Some(b"a plugin".to_vec())), "kept");
    assert!(matches!(
        bob.content(&missing),
        Err(StoreError::Unreachable(_))
    ));
}

#[test]
fn a_file_belongs_to_one_tenant_and_one_role() {
    let world = World::new("roles");
    drop(world.join(&world.anna));
    let copy = world.scratch.file("Anna");
    assert_eq!(Local::open(&copy).err(), Some(StoreError::HandedOver));
    let elsewhere = world.anna.access(&world.server.url, Id::generate());
    assert!(matches!(
        Remote::open(&copy, elsewhere).err(),
        Some(StoreError::Unreadable(_))
    ));
    let own = world.scratch.file("own");
    place_all(
        &Local::open(&own).expect("a history"),
        vec![world.anna.creates_tenant()],
    );
    let access = world.anna.access(&world.server.url, world.tenant);
    assert!(matches!(
        Remote::open(&own, access).err(),
        Some(StoreError::Unreadable(_))
    ));
}

/// A server restored from an old backup gives positions a second time.
#[test]
fn another_history_is_not_mixed_in() {
    let mut world = World::new("restored");
    let one = Scope::Project(world.projects[0]);
    let anna = world.join(&world.anna);
    let known = everything(&anna).through;
    world.server.stop();
    let file = world.scratch.file(&format!("server/{}", world.tenant));
    let backup = std::fs::read(&file).expect("readable");
    world.server.resume();
    let note = batch(&[&world.anna.note(one, "lost by the backup")]);
    assert_eq!(settle(&anna, &note), Outcome::Positioned(vec![known + 1]));
    world.server.stop();
    std::fs::write(&file, backup).expect("restored");
    let whole = world.whole();
    let others = ["other", "more"].map(|text| world.bob.note(one, text));
    place_all(&whole, others.to_vec());
    let before = everything(&anna);
    let waiting = batch(&[&world.anna.note(one, "new")]);
    assert_eq!(anna.submit(&waiting), Ok(Outcome::Waiting));
    world.server.resume();
    until(
        "declined",
        || matches!(anna.connection(), Connection::Offline(reason) if reason.contains("another-history")),
    );
    assert_eq!(everything(&anna), before);
    assert_eq!(anna.unsettled().expect("unsettled")[0].batch, waiting);
    assert_eq!(notes(&whole), ["other", "more"]);
}
