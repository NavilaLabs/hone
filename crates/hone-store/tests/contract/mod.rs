//! What every adapter of [`EventStore`] does. An adapter runs the whole suite with [`run`].

use std::time::{Duration, Instant};

use hone_protocol::{Event, Hash, Id, Part, Scope};
use hone_store::{
    Batch, Condition, Effect, EventStore, Outcome, Page, Position, Record, Refusal, Revision,
    Selected, Selection,
};
use serde_json::{Value, json};

const PATIENCE: Duration = Duration::from_secs(10);

/// A history to test, in which events of the type `x-note` may be written in the scope `tenant`
/// and in both projects and below them.
pub trait Fixture {
    /// The store under test.
    fn store(&self) -> &dyn EventStore;
    /// Two projects of the history.
    fn projects(&self) -> [Id; 2];
    /// A new event of the type `x-note`.
    fn note(&self, scope: Scope, payload: Value) -> Event;
}

type Case<F> = (&'static str, fn(&F));

/// Runs the suite, each case with a fixture of its own.
pub fn run<F: Fixture>(name: &str, new: impl Fn(&str) -> F) {
    let cases: [Case<F>; 13] = [
        ("positions", positions_follow_without_gaps),
        ("repeated", repeating_gives_the_same_position),
        ("taken", an_id_is_taken_once),
        ("whole", a_batch_is_placed_whole_or_not_at_all),
        ("condition", a_condition_reads_only_its_scopes),
        ("selection", reading_selects_scopes),
        ("pages", pages_say_how_far_they_reach),
        ("waiting", waiting_ends_with_a_change),
        ("erasing", erasing_leaves_the_positions),
        ("nested", a_wider_erasure_is_final),
        ("moved-condition", a_condition_follows_a_move),
        ("moving", moving_takes_later_events_along),
        ("content", content_is_found_by_its_hash),
    ];
    for (case, check) in cases {
        println!("{name}: {case}");
        check(&new(case));
    }
}

/// Submits a batch and waits until it has positions or is refused.
pub fn settle(store: &dyn EventStore, batch: &Batch) -> Outcome {
    let outcome = store.submit(batch).expect("submit");
    if outcome != Outcome::Waiting {
        return outcome;
    }
    let deadline = Instant::now() + PATIENCE;
    loop {
        assert!(Instant::now() < deadline, "the batch stays unsettled");
        let seen = store
            .wait(Revision::default(), Duration::ZERO)
            .expect("wait");
        let mine = store
            .unsettled()
            .expect("unsettled")
            .into_iter()
            .find(|unsettled| unsettled.batch == *batch);
        match mine {
            None => return store.submit(batch).expect("submit again"),
            Some(unsettled) => {
                if let Some(refusal) = unsettled.refusal {
                    store.dismiss(batch.events[0].id()).expect("dismiss");
                    return Outcome::Refused(refusal);
                }
            }
        }
        store.wait(seen, Duration::from_millis(200)).expect("wait");
    }
}

pub fn batch(events: &[&Event]) -> Batch {
    Batch {
        events: events.iter().map(|event| (*event).clone()).collect(),
        condition: None,
    }
}

fn place(fixture: &impl Fixture, event: &Event) -> Position {
    match settle(fixture.store(), &batch(&[event])) {
        Outcome::Positioned(positions) => positions[0],
        other => panic!("{other:?}"),
    }
}

fn read(fixture: &impl Fixture, selection: &Selection, after: Position, limit: usize) -> Page {
    fixture
        .store()
        .read(selection, after, limit)
        .expect("readable")
}

fn last(fixture: &impl Fixture) -> Position {
    read(fixture, &Selection::All, 0, usize::MAX).through
}

fn ids(records: &[Record]) -> Vec<Id> {
    records.iter().map(|record| record.id).collect()
}

fn ticket(project: Id) -> Scope {
    Scope::Part {
        project,
        part: Part::Ticket(Id::generate()),
    }
}

fn positions_follow_without_gaps(fixture: &impl Fixture) {
    let before = last(fixture);
    let first = fixture.note(Scope::Tenant, json!({"text": "ä\n\u{1f600}"}));
    let second = fixture.note(Scope::Tenant, json!({}));
    let third = fixture.note(Scope::Tenant, json!({}));
    let outcome = settle(fixture.store(), &batch(&[&first, &second]));
    assert_eq!(outcome, Outcome::Positioned(vec![before + 1, before + 2]));
    assert_eq!(place(fixture, &third), before + 3);
    let page = read(fixture, &Selection::All, before, usize::MAX);
    assert_eq!(page.through, before + 3);
    assert_eq!(
        ids(&page.records),
        [first.id(), second.id(), third.id()],
        "in the order of submission"
    );
    assert_eq!(page.records[0].event.as_ref(), Some(&first), "unchanged");
    assert!(
        page.records.is_sorted_by_key(|record| record.time),
        "the time never goes back"
    );
}

fn repeating_gives_the_same_position(fixture: &impl Fixture) {
    let first = fixture.note(Scope::Tenant, json!({}));
    let second = fixture.note(Scope::Tenant, json!({}));
    let position = place(fixture, &first);
    let guarded = Batch {
        condition: Some(Condition {
            unchanged: Selection::All,
            after: position - 1,
        }),
        ..batch(&[&first, &second])
    };
    for _ in 0..2 {
        assert_eq!(
            settle(fixture.store(), &guarded),
            Outcome::Positioned(vec![position, position + 1]),
            "its own events do not fail its condition"
        );
    }
    assert_eq!(last(fixture), position + 1);
    let later = place(fixture, &fixture.note(Scope::Tenant, json!({})));
    assert_eq!(
        settle(fixture.store(), &guarded),
        Outcome::Positioned(vec![position, position + 1]),
        "what came later does not take the positions back"
    );
    assert_eq!(last(fixture), later);
}

fn an_id_is_taken_once(fixture: &impl Fixture) {
    let event = fixture.note(Scope::Tenant, json!({"text": "first"}));
    let position = place(fixture, &event);
    let mut other = fixture
        .note(Scope::Project(fixture.projects()[0]), json!({}))
        .document()
        .clone();
    other["id"] = json!(event.id().to_string());
    let other = Event::from_value(other).expect("a valid envelope");
    assert_eq!(
        settle(fixture.store(), &batch(&[&other])),
        Outcome::Refused(Refusal::IdTaken(event.id())),
        "also in a scope of its own"
    );
    assert_eq!(last(fixture), position);
}

fn a_batch_is_placed_whole_or_not_at_all(fixture: &impl Fixture) {
    let before = last(fixture);
    let small = fixture.note(Scope::Tenant, json!({}));
    let large = fixture.note(Scope::Tenant, json!({"text": "a".repeat(1 << 20)}));
    assert_eq!(
        settle(fixture.store(), &batch(&[&small, &large])),
        Outcome::Refused(Refusal::TooLarge(large.id()))
    );
    assert_eq!(
        settle(fixture.store(), &batch(&[&small, &small])),
        Outcome::Refused(Refusal::IdTaken(small.id()))
    );
    let nearly_large =
        || fixture.note(Scope::Tenant, json!({"text": "a".repeat((1 << 20) - 1000)}));
    let many: Vec<Event> = (0..16).map(|_| nearly_large()).collect();
    assert!(
        matches!(
            settle(fixture.store(), &batch(&many.iter().collect::<Vec<_>>())),
            Outcome::Refused(Refusal::TooLarge(_))
        ),
        "a batch fits in one request"
    );
    assert_eq!(last(fixture), before);
}

fn a_condition_reads_only_its_scopes(fixture: &impl Fixture) {
    let [one, other] = fixture.projects().map(Scope::Project);
    let known = place(fixture, &fixture.note(one, json!({})));
    place(fixture, &fixture.note(other, json!({})));
    let guarded = |after| Batch {
        condition: Some(Condition {
            unchanged: Selection::Of(vec![Selected::Within(one)]),
            after,
        }),
        ..batch(&[&fixture.note(one, json!({}))])
    };
    let Outcome::Positioned(positions) = settle(fixture.store(), &guarded(known)) else {
        panic!("an event in another scope does not fail the condition");
    };
    assert_eq!(
        settle(fixture.store(), &guarded(known)),
        Outcome::Refused(Refusal::ConditionFailed),
        "the accepted event did"
    );
    assert_eq!(last(fixture), positions[0], "nothing was added");
}

fn reading_selects_scopes(fixture: &impl Fixture) {
    let before = last(fixture);
    let [one, other] = fixture.projects();
    let below = ticket(one);
    let events = [
        Scope::Project(one),
        below,
        Scope::Project(other),
        Scope::Tenant,
    ]
    .map(|scope| fixture.note(scope, json!({})));
    for event in &events {
        place(fixture, event);
    }
    let select = |entries: &[Selected]| {
        let selection = Selection::Of(entries.to_vec());
        ids(&read(fixture, &selection, before, usize::MAX).records)
    };
    let [project, part, foreign, tenant] = events.map(|event| event.id());
    assert_eq!(select(&[Selected::Only(Scope::Project(one))]), [project]);
    assert_eq!(
        select(&[Selected::Within(Scope::Project(one))]),
        [project, part]
    );
    assert_eq!(
        select(&[
            Selected::Only(Scope::Tenant),
            Selected::Only(below),
            Selected::Within(Scope::Project(other)),
        ]),
        [part, foreign, tenant]
    );
    assert!(select(&[]).is_empty());
}

fn pages_say_how_far_they_reach(fixture: &impl Fixture) {
    let before = last(fixture);
    let project = Scope::Project(fixture.projects()[0]);
    let scopes = [project, Scope::Tenant, project, project, Scope::Tenant];
    for scope in scopes {
        place(fixture, &fixture.note(scope, json!({})));
    }
    let selection = Selection::Of(vec![Selected::Within(project)]);
    let mut after = before;
    let mut reached = Vec::new();
    loop {
        let page = read(fixture, &selection, after, 2);
        reached.push((page.records.len(), page.through - before));
        if page.records.is_empty() {
            break;
        }
        after = page.through;
    }
    assert_eq!(reached, [(2, 3), (1, 5), (0, 5)]);
}

fn waiting_ends_with_a_change(fixture: &impl Fixture) {
    let store = fixture.store();
    place(fixture, &fixture.note(Scope::Tenant, json!({})));
    let seen = store
        .wait(Revision::default(), Duration::ZERO)
        .expect("wait");
    let started = Instant::now();
    let same = store.wait(seen, Duration::from_millis(100)).expect("wait");
    assert_eq!(same, seen);
    assert!(started.elapsed() >= Duration::from_millis(100));

    let event = fixture.note(Scope::Tenant, json!({}));
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| store.wait(seen, PATIENCE).expect("wait"));
        settle(store, &batch(&[&event]));
        let after = waiting.join().expect("no panic");
        assert_ne!(after, seen);
        assert!(after.continues(seen), "the event came last");
    });
    assert!(started.elapsed() < PATIENCE, "the change ended the wait");
}

fn erasing_leaves_the_positions(fixture: &impl Fixture) {
    let store = fixture.store();
    let [project, other] = fixture.projects();
    let erased = ticket(project);
    let mut kept = vec![place(
        fixture,
        &fixture.note(Scope::Project(project), json!({})),
    )];
    let event = fixture.note(erased, json!({"text": "secret"}));
    let gone = place(fixture, &event);
    kept.push(place(fixture, &fixture.note(ticket(other), json!({}))));
    let at = place(
        fixture,
        &fixture.note(Scope::Project(project), json!({"text": "the deletion"})),
    );
    let later = place(fixture, &fixture.note(erased, json!({})));
    let effect = Effect::Erase {
        scope: erased,
        at,
        remains: json!({"key": "web"}),
    };
    store.apply(&effect).expect("apply");
    let records = read(fixture, &Selection::All, gone - 1, usize::MAX).records;
    let record = &records[0];
    assert_eq!(record.event, None);
    assert_eq!(record.id, event.id());
    let text = hone_protocol::canonical_json(event.document());
    assert_eq!(record.hash, Hash::of(text.as_bytes()));
    assert_eq!(record.scope, erased);
    for record in read(fixture, &Selection::All, kept[0] - 1, usize::MAX).records {
        assert_eq!(record.event.is_none(), record.position == gone);
        let remains = (record.position == at).then(|| json!({"key": "web"}));
        assert_eq!(record.remains, remains, "at {}", record.position);
    }
    assert!(later > at, "a later event waits for its own effect");
    assert_eq!(place(fixture, &event), gone, "the ID stays taken");

    let seen = store
        .wait(Revision::default(), Duration::ZERO)
        .expect("wait");
    store.apply(&effect).expect("apply again");
    assert_eq!(store.wait(seen, Duration::ZERO), Ok(seen), "no change");
}

fn a_wider_erasure_is_final(fixture: &impl Fixture) {
    let store = fixture.store();
    let project = Scope::Project(fixture.projects()[0]);
    let inner = ticket(fixture.projects()[0]);
    place(fixture, &fixture.note(inner, json!({})));
    let first = place(fixture, &fixture.note(project, json!({})));
    let late = place(fixture, &fixture.note(inner, json!({})));
    let second = place(fixture, &fixture.note(Scope::Tenant, json!({})));
    let effect = |scope, at, remains: &str| Effect::Erase {
        scope,
        at,
        remains: json!(remains),
    };
    let narrow = [
        effect(inner, first, "secret"),
        effect(inner, late, "secret too"),
    ];
    let wide = effect(project, second, "deleted");
    let remains = || -> Vec<Option<Value>> {
        read(fixture, &Selection::All, first - 1, usize::MAX)
            .records
            .into_iter()
            .map(|record| record.remains)
            .collect()
    };
    for erase in &narrow {
        store.apply(erase).expect("apply");
    }
    let kept = [Some(json!("secret")), Some(json!("secret too")), None];
    assert_eq!(remains(), kept);
    let unreadable = Effect::Erase {
        scope: project,
        at: second,
        remains: json!(1.5),
    };
    assert!(store.apply(&unreadable).is_err());
    assert_eq!(remains(), kept, "a refused effect changes nothing");
    store.apply(&wide).expect("apply");
    for erase in &narrow {
        store.apply(erase).expect("apply again");
    }
    assert_eq!(remains(), [None, None, Some(json!("deleted"))]);
}

fn a_condition_follows_a_move(fixture: &impl Fixture) {
    let store = fixture.store();
    let [from, to] = fixture.projects();
    let old = ticket(from);
    let Scope::Part { part, .. } = old else {
        unreachable!("a ticket")
    };
    let new = Scope::Part { project: to, part };
    let known = place(fixture, &fixture.note(old, json!({})));
    let at = place(fixture, &fixture.note(Scope::Project(to), json!({})));
    let guarded = |scope, after| {
        let batch = Batch {
            condition: Some(Condition {
                unchanged: Selection::Of(vec![Selected::Only(scope)]),
                after,
            }),
            ..batch(&[&fixture.note(Scope::Tenant, json!({}))])
        };
        settle(store, &batch)
    };
    store
        .apply(&Effect::Move {
            from: old,
            to: new,
            at,
        })
        .expect("apply");
    let failed = Outcome::Refused(Refusal::ConditionFailed);
    for scope in [old, new] {
        assert_eq!(guarded(scope, known), failed, "the move is unknown");
        assert!(matches!(guarded(scope, at), Outcome::Positioned(_)));
    }
    assert!(matches!(
        guarded(ticket(from), known),
        Outcome::Positioned(_)
    ));
    place(fixture, &fixture.note(old, json!({})));
    assert_eq!(guarded(old, at), failed, "the event lies in the new scope");
}

fn moving_takes_later_events_along(fixture: &impl Fixture) {
    let store = fixture.store();
    let [from, to] = fixture.projects();
    let id = Id::generate();
    let ticket = |project| Scope::Part {
        project,
        part: Part::Ticket(id),
    };
    let session = |project| Scope::Part {
        project,
        part: Part::Session {
            ticket: id,
            session: id,
        },
    };
    let before = last(fixture);
    let moved = fixture.note(ticket(from), json!({}));
    let below = fixture.note(session(from), json!({}));
    let at = {
        place(fixture, &moved);
        place(fixture, &below);
        place(fixture, &fixture.note(Scope::Project(from), json!({})));
        place(fixture, &fixture.note(Scope::Project(to), json!({})))
    };
    let effect = Effect::Move {
        from: ticket(from),
        to: ticket(to),
        at,
    };
    store.apply(&effect).expect("apply");
    let late = fixture.note(session(from), json!({}));
    place(fixture, &late);
    let same = fixture.note(ticket(from), json!({}));
    place(fixture, &same);
    let scopes = |project| -> Vec<(Id, Scope)> {
        let selection = Selection::Of(vec![Selected::Within(ticket(project))]);
        read(fixture, &selection, before, usize::MAX)
            .records
            .iter()
            .map(|record| (record.id, record.scope))
            .collect()
    };
    assert_eq!(scopes(from), []);
    assert_eq!(
        scopes(to),
        [
            (moved.id(), ticket(to)),
            (below.id(), session(to)),
            (late.id(), session(to)),
            (same.id(), ticket(to))
        ]
    );
    let records = read(fixture, &Selection::All, before, 1).records;
    assert_eq!(records[0].event.as_ref(), Some(&moved), "not rewritten");
    let back = Effect::Move {
        from: ticket(to),
        to: ticket(from),
        at: at + 1,
    };
    store.apply(&back).expect("apply");
    store.apply(&effect).expect("apply again");
    assert_eq!(scopes(from).len(), 4);
    let after = fixture.note(ticket(from), json!({}));
    place(fixture, &after);
    assert_eq!(scopes(from).len(), 5, "moved there and back");
}

fn content_is_found_by_its_hash(fixture: &impl Fixture) {
    let store = fixture.store();
    let content = b"\x00asm\xff";
    let hash = Hash::of(content);
    assert_eq!(store.content(&hash), Ok(None));
    assert_eq!(store.keep(content), Ok(hash));
    assert_eq!(store.keep(content), Ok(hash));
    assert_eq!(store.content(&hash), Ok(Some(content.to_vec())));
    assert!(store.keep(&vec![0; (16 << 20) + 1]).is_err());
}
