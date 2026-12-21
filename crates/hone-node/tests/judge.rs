//! The histories of `schemas/tests/judge/`, with real signatures: a node reaches the expected
//! verdicts and states by itself.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use hone_node::{Node, Verdict, View};
use hone_protocol::Hash;
use hone_protocol::{Event, Id, Scope, check_schema};
use hone_store::{
    Batch, Effect, EventStore, Local, Outcome, Page, Position, Revision, Selected, Selection,
    StoreError, Unsettled,
};
use serde_json::Value;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hone-node-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }

    fn store(&self) -> Arc<dyn EventStore> {
        Arc::new(Local::open(&self.0.join("tenant.hone")).expect("a history"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn case(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../schemas/tests/judge/{name}.json"));
    let bytes = std::fs::read(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
    serde_json::from_slice(&bytes).expect("JSON")
}

fn submit(store: &dyn EventStore, entry: &Value) {
    let event = Event::from_value(entry["event"].clone()).expect("a valid envelope");
    let batch = Batch {
        events: vec![event],
        condition: None,
    };
    let position = entry["position"].as_u64().expect("position");
    assert_eq!(
        store.submit(&batch),
        Ok(Outcome::Positioned(vec![position]))
    );
}

fn check_verdicts(name: &str, node: &Node, case: &Value) {
    let mut wrong = Vec::new();
    for entry in case["events"].as_array().expect("events") {
        let position = entry["position"].as_u64().expect("position");
        let verdict = node.verdict(position).expect("a verdict");
        let expected = entry["code"].as_str().unwrap_or("accepted");
        let found = match verdict {
            Verdict::Accepted => "accepted",
            Verdict::Rejected { code, .. } => code,
            Verdict::Undecided { .. } => "undecided",
        };
        if found != expected {
            wrong.push(format!(
                "{name} at {position} ({}): {expected} expected, {verdict}",
                entry["event"]["type"]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn check_states(name: &str, node: &Node, case: &Value) {
    let named = |member: &str| -> Vec<(Id, Value)> {
        let states = case[member].as_object().expect(member);
        states
            .iter()
            .map(|(id, state)| (id.parse().expect("ID"), state.clone()))
            .collect()
    };
    let (accounts, layers) = (named("accounts"), named("layers"));
    let ids = |states: &[(Id, Value)]| states.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    assert_eq!(
        node.accounts().collect::<Vec<_>>(),
        ids(&accounts),
        "{name}"
    );
    assert_eq!(node.layers().collect::<Vec<_>>(), ids(&layers), "{name}");
    for (id, expected) in accounts {
        assert_eq!(check_schema("state/account.schema.json", &expected), Ok(()));
        assert_eq!(node.account(id), Some(expected), "{name}: account {id}");
    }
    for (id, expected) in layers {
        assert_eq!(check_schema("state/layer.schema.json", &expected), Ok(()));
        assert_eq!(node.layer(id), Some(expected), "{name}: layer {id}");
    }
}

fn judges(name: &str) {
    let case = case(name);
    let scratch = Scratch::new(name);
    let store = scratch.store();
    let mut node = Node::new(Arc::clone(&store), View::Whole);
    for entry in case["events"].as_array().expect("events") {
        submit(store.as_ref(), entry);
        node.advance().expect("advance");
    }
    check_verdicts(name, &node, &case);
    check_states(name, &node, &case);

    // Judging the stored history again, after what it erased is gone, gives the same.
    let mut again = Node::new(Arc::clone(&store), View::Whole);
    again.advance().expect("advance");
    check_verdicts(name, &again, &case);
    check_states(name, &again, &case);
    assert_eq!(again.through(), node.through());
}

#[test]
fn identity_is_judged() {
    judges("identity");
}

#[test]
fn tenancy_is_judged() {
    judges("tenancy");
}

#[test]
fn moves_are_judged() {
    judges("moves");
}

#[test]
fn a_deleted_project_leaves_no_payload() {
    let case = case("tenancy");
    let scratch = Scratch::new("deleted");
    let store = scratch.store();
    let mut node = Node::new(Arc::clone(&store), View::Whole);
    let mut deleted = None;
    let mut erased = 0;
    for entry in case["events"].as_array().expect("events") {
        submit(store.as_ref(), entry);
        if entry["verdict"] == "accepted" && entry["event"]["type"] == "scope.deleted" {
            let scope = entry["event"]["payload"]["scope"].as_str().expect("scope");
            deleted = scope.strip_prefix("project/");
        }
        let Some(project) = deleted else { continue };
        node.advance().expect("advance");
        erased = 0;
        for record in read_all(store.as_ref()).records {
            let inside = record.scope.to_string().ends_with(project);
            assert_eq!(record.event.is_none(), inside, "at {}", record.position);
            erased += usize::from(inside);
        }
    }
    assert!(erased > 5, "the case writes in the project");
}

fn read_all(store: &dyn EventStore) -> Page {
    store
        .read(&Selection::All, 0, usize::MAX)
        .expect("readable")
}

/// Carl is a member of the path of the project Web, where no role gives `project.read`.
#[test]
fn a_member_without_the_right_reads_no_project() {
    let case = case("moves");
    let scratch = Scratch::new("unread");
    let store = scratch.store();
    for entry in case["events"].as_array().expect("events") {
        submit(store.as_ref(), entry);
    }
    let mut node = Node::new(Arc::clone(&store), View::Whole);
    node.advance().expect("advance");
    let named = |member: &str, name: &str| -> Id {
        let states = case[member].as_object().expect(member);
        let found = states.iter().find(|(_, state)| state["name"] == name);
        found.expect(name).0.parse().expect("ID")
    };
    let Selection::Of(entries) = node.readable(named("accounts", "Carl")) else {
        panic!("an account never reads everything");
    };
    let web = named("layers", "Web");
    assert!(entries.contains(&Selected::Only(Scope::Layer(web))));
    assert!(!entries.contains(&Selected::Within(Scope::Project(web))));
}

/// What a reader of some scopes gets of a history, with the positions unchanged.
struct Part {
    whole: Arc<dyn EventStore>,
    readable: Selection,
    until: Position,
}

impl EventStore for Part {
    fn read(&self, _: &Selection, after: Position, limit: usize) -> Result<Page, StoreError> {
        let mut page = self.whole.read(&self.readable, after, limit)?;
        page.records.retain(|record| record.position <= self.until);
        page.through = page.through.min(self.until);
        // What an erasure leaves for judging again stays with the node that erased.
        for record in &mut page.records {
            record.remains = None;
        }
        Ok(page)
    }

    fn wait(&self, known: Revision, longest: Duration) -> Result<Revision, StoreError> {
        self.whole.wait(known, longest)
    }

    fn apply(&self, _: &Effect) -> Result<(), StoreError> {
        Ok(())
    }

    fn submit(&self, _: &Batch) -> Result<Outcome, StoreError> {
        unreachable!("judging submits nothing")
    }

    fn unsettled(&self) -> Result<Vec<Unsettled>, StoreError> {
        unreachable!("judging submits nothing")
    }

    fn dismiss(&self, _: Id) -> Result<(), StoreError> {
        unreachable!("judging submits nothing")
    }

    fn content(&self, _: &Hash) -> Result<Option<Vec<u8>>, StoreError> {
        unreachable!("judging reads no content")
    }

    fn keep(&self, _: &[u8]) -> Result<Hash, StoreError> {
        unreachable!("judging keeps no content")
    }
}

/// Every reader, at several points of the history, decides like the whole node or not at all.
#[test]
fn a_partial_view_never_contradicts_the_whole() {
    std::thread::scope(|scope| {
        scope.spawn(|| compares("tenancy", 10));
        scope.spawn(|| compares("moves", 2));
    });
}

/// `share`: at least this many verdicts are decided for each one left open.
fn compares(name: &str, share: usize) {
    let case = case(name);
    let scratch = Scratch::new(&format!("partial-{name}"));
    let store = scratch.store();
    let entries = case["events"].as_array().expect("events");
    let mut whole = Node::new(Arc::clone(&store), View::Whole);
    let (mut decided, mut open) = (0, 0);
    for (index, entry) in entries.iter().enumerate() {
        submit(store.as_ref(), entry);
        whole.advance().expect("advance");
        if index % 28 != 27 && index + 1 != entries.len() {
            continue;
        }
        let whole = &whole;
        let counts: Vec<_> = std::thread::scope(|scope| {
            let readers: Vec<_> = whole
                .accounts()
                .map(|account| {
                    let part = Part {
                        whole: Arc::clone(&store),
                        readable: whole.readable(account),
                        until: whole.through(),
                    };
                    scope.spawn(move || compare(part, whole))
                })
                .collect();
            readers
                .into_iter()
                .map(|reader| reader.join().expect("no contradiction"))
                .collect()
        });
        for counted in counts {
            decided += counted.0;
            open += counted.1;
        }
    }
    assert!(
        open > 0 && decided > share * open,
        "{name}: {decided} and {open}"
    );
}

/// How many verdicts of a partial view are the whole node's, and how many it leaves open.
fn compare(part: Part, whole: &Node) -> (usize, usize) {
    let mut node = Node::new(Arc::new(part), View::Partial);
    node.advance().expect("advance");
    let (mut decided, mut open) = (0, 0);
    for position in 1..=whole.through() {
        match node.verdict(position) {
            None => {}
            Some(Verdict::Undecided { .. }) => open += 1,
            verdict => {
                decided += 1;
                assert_eq!(verdict, whole.verdict(position), "at {position}");
            }
        }
    }
    (decided, open)
}

#[test]
fn an_account_reads_its_paths_and_its_projects() {
    let case = case("tenancy");
    let scratch = Scratch::new("readable");
    let store = scratch.store();
    let mut node = Node::new(Arc::clone(&store), View::Whole);
    let events = case["events"].as_array().expect("events");
    let id = |name: &str| {
        let event = &events
            .iter()
            .find(|entry| {
                entry["verdict"] == "accepted"
                    && entry["event"]["type"]
                        .as_str()
                        .is_some_and(|event_type| event_type.ends_with(".created"))
                    && (entry["event"]["payload"]["name"] == name)
            })
            .expect(name)["event"];
        event["id"].as_str().expect("ID").to_owned()
    };
    let (bob, carl, shop) = (id("Bob"), id("Carl"), id("Shop"));
    let (team_a, team_b, squad) = (id("Team A"), id("Team B"), id("Squad"));
    let reads = |node: &Node, account: &str, scope: String| {
        let scope = scope.parse().expect("a scope");
        let Selection::Of(entries) = node.readable(account.parse().expect("ID")) else {
            panic!("an account never reads everything");
        };
        entries.iter().any(|entry| match entry {
            Selected::Only(readable) => *readable == scope,
            Selected::Within(readable) => readable.contains(&scope),
        })
    };
    let ticket = format!("project/{shop}/ticket/{bob}");
    let mut seen = Vec::new();
    for entry in events {
        submit(store.as_ref(), entry);
        node.advance().expect("advance");
        let access = [&bob, &carl].map(|account| reads(&node, account, ticket.clone()));
        if seen.last() != Some(&access) {
            seen.push(access);
        }
    }
    // Created in Squad, moved to Team B, deleted.
    let expected = [[false, false], [true, false], [false, true], [false, false]];
    assert_eq!(seen, expected);
    let parsed = |id: &str| id.parse().expect("ID");
    let anna = parsed(events[0]["event"]["account"].as_str().expect("ID"));
    assert!(node.holds(anna, "layer.create", parsed(&team_a)));
    assert!(node.holds(anna, "account.create", node.tenant().expect("a tenant")));
    assert!(!node.holds(anna, "account.create", parsed(&team_a)));
    let layers = [&team_a, &team_b, &squad];
    let of = |account| layers.map(|layer| reads(&node, account, format!("layer/{layer}")));
    assert_eq!(of(&bob), [true, false, true]);
    assert_eq!(of(&carl), [false, true, false]);
    assert!(
        reads(&node, &carl, format!("layer/{bob}")),
        "personal layer"
    );
}
