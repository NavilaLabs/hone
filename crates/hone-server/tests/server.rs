//! The server over HTTP, with the signed histories of `schemas/tests/judge/`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer, SigningKey};
use hone_node::{Node, View};
use hone_protocol::{Hash, Id, canonical_json};
use hone_server::{Config, Handle};
use hone_store::{Batch, EventStore, Local, Selection, wire};
use reqwest::blocking::{Request, RequestBuilder};
use serde_json::{Value, json};

const URL: &str = "https://hone.example";

/// The entries of a case, and who signs with which device. The devices' keys are the SHA-256 of
/// a name.
struct History {
    entries: Vec<Value>,
}

impl History {
    fn new(case: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../schemas/tests/judge/{case}.json"));
        let case: Value =
            serde_json::from_slice(&std::fs::read(path).expect("a case")).expect("JSON");
        Self {
            entries: case["events"].as_array().expect("events").clone(),
        }
    }

    fn tenant(&self) -> &str {
        self.entries[0]["event"]["id"].as_str().expect("ID")
    }

    fn event(&self, position: usize) -> &Value {
        &self.entries[position - 1]["event"]
    }

    /// The position of the first accepted event of a type for which `check` holds.
    fn find(&self, event_type: &str, check: impl Fn(&Value) -> bool) -> usize {
        1 + self
            .entries
            .iter()
            .position(|entry| {
                entry["verdict"] == "accepted"
                    && entry["event"]["type"] == event_type
                    && check(&entry["event"])
            })
            .expect(event_type)
    }

    fn device(&self, key: &'static str) -> Device {
        let signing = signing_key(key);
        let public = STANDARD.encode(signing.verifying_key().to_bytes());
        for entry in &self.entries {
            let payload = &entry["event"]["payload"];
            for (device, account) in [
                (&payload["device"], &payload["account"]["account"]),
                (payload, &payload["account"]),
            ] {
                if device["key"] == public.as_str() && account.is_string() {
                    return Device {
                        id: device["device"].as_str().expect("ID").to_owned(),
                        account: account.as_str().expect("ID").to_owned(),
                        key,
                    };
                }
            }
        }
        panic!("no device has the key {key}")
    }
}

fn signing_key(name: &str) -> SigningKey {
    let hash = Hash::of(name.as_bytes()).to_string();
    let digits = hash.strip_prefix("sha256:").expect("a hash");
    let byte = |index: usize| u8::from_str_radix(&digits[2 * index..2 * index + 2], 16);
    SigningKey::from_bytes(&std::array::from_fn(|index| byte(index).expect("a digit")))
}

fn sign(key: &str, message: &[u8]) -> String {
    STANDARD.encode(signing_key(key).sign(message).to_bytes())
}

#[derive(Clone)]
struct Device {
    id: String,
    account: String,
    key: &'static str,
}

impl Device {
    fn note(&self, scope: &str) -> Value {
        let mut event = json!({
            "id": Id::generate().to_string(),
            "scope": scope,
            "type": "x-note",
            "account": self.account,
            "device": self.id,
            "payload": {},
        });
        let value = sign(self.key, canonical_json(&event).as_bytes());
        event["signatures"] = json!({ "device": { "algorithm": "ed25519", "value": value } });
        event
    }
}

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hone-server-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self { root }
    }

    /// Places the first events of a history as a server would have done before.
    fn holding(self, history: &History, events: usize) -> Self {
        let store = self.store(history);
        for entry in &history.entries[..events] {
            let batch = wire::to_batch(&json!({ "events": [entry["event"]] })).expect("a batch");
            store.submit(&batch).expect("submit");
        }
        self
    }

    fn store(&self, history: &History) -> Local {
        let path = self.root.join(format!("{}.hone", history.tenant()));
        Local::open(&path).expect("a history")
    }

    fn start(&self, creators: &[&str]) -> Server {
        let handle = hone_server::start(Config {
            listen: "127.0.0.1:0".parse().expect("an address"),
            url: URL.into(),
            data: self.root.clone(),
            creators: creators.iter().map(ToString::to_string).collect(),
        })
        .expect("starts");
        Server {
            base: format!("http://{}/v1/tenants", handle.address()),
            handle: Some(handle),
            http: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(40))
                .build()
                .expect("a client"),
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.root).ok();
    }
}

struct Server {
    base: String,
    handle: Option<Handle>,
    http: reqwest::blocking::Client,
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop().expect("stops");
        }
    }
}

impl Server {
    fn send(&self, request: RequestBuilder) -> (u16, Value) {
        let response = request.send().expect("an answer");
        let status = response.status().as_u16();
        let body = response.bytes().expect("a body");
        (status, serde_json::from_slice(&body).expect("JSON"))
    }

    fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        let url = format!("{}{path}", self.base);
        self.send(self.http.post(url).body(body.to_string()))
    }

    fn challenge(&self, tenant: &str) -> String {
        let (status, answer) = self.post(&format!("/{tenant}/challenge"), &json!({}));
        assert_eq!(status, 200, "{answer}");
        answer["challenge"]
            .as_str()
            .expect("a challenge")
            .to_owned()
    }

    fn answer(&self, tenant: &str, device: &Device, url: &str, challenge: &str) -> (u16, Value) {
        let id = |text: &str| text.parse().expect("ID");
        let message = wire::login_message(url, id(tenant), id(&device.id), challenge);
        let body = json!({
            "device": device.id,
            "challenge": challenge,
            "signature": sign(device.key, &message),
        });
        self.post(&format!("/{tenant}/session"), &body)
    }

    fn log_in(&self, tenant: &str, device: &Device) -> String {
        let (status, answer) = self.answer(tenant, device, URL, &self.challenge(tenant));
        assert_eq!(status, 200, "{answer}");
        answer["session"].as_str().expect("a session").to_owned()
    }
}

/// A session of one device at one tenant.
struct Session<'a> {
    server: &'a Server,
    tenant: String,
    key: &'static str,
    name: String,
    number: AtomicU64,
}

impl<'a> Session<'a> {
    fn new(server: &'a Server, history: &History, key: &'static str) -> Self {
        let tenant = history.tenant().to_owned();
        let name = server.log_in(&tenant, &history.device(key));
        Self {
            server,
            tenant,
            key,
            name,
            number: AtomicU64::new(1),
        }
    }

    fn post(&self, path: &str, body: &Value) -> (u16, Value) {
        let body = body.to_string();
        self.server.send(self.signed("POST", path, &body))
    }

    fn signed(&self, method: &str, path: &str, body: &str) -> RequestBuilder {
        let number = self.number.fetch_add(1, Ordering::Relaxed);
        let path = format!("/v1/tenants/{}/{path}", self.tenant);
        let message =
            wire::request_message(URL, &self.name, number, method, &path, body.as_bytes());
        let url = format!("{}{path}", self.server.base.trim_end_matches("/v1/tenants"));
        let method = method.parse().expect("a method");
        let request = self.server.http.request(method, url);
        request
            .header("hone-session", &self.name)
            .header("hone-number", number)
            .header("hone-signature", sign(self.key, &message))
            .body(body.to_owned())
    }

    fn submit(&self, event: &Value) -> Value {
        let (status, answer) = self.post("submit", &json!({ "events": [event] }));
        assert_eq!(status, 200, "{answer}");
        answer
    }

    /// Reads everything, in small pages.
    fn read_all(&self) -> Vec<Value> {
        let mut records = Vec::new();
        let mut after = 0;
        loop {
            let (status, page) = self.post("read", &json!({ "after": after, "limit": 7 }));
            assert_eq!(status, 200, "{page}");
            let found = page["records"].as_array().expect("records");
            if found.is_empty() {
                return records;
            }
            records.extend(found.iter().cloned());
            after = page["through"].as_u64().expect("through");
        }
    }
}

fn error(answer: &(u16, Value)) -> (u16, &str) {
    (answer.0, answer.1["error"].as_str().unwrap_or("none"))
}

fn anna_key(history: &History) -> &str {
    history.event(1)["payload"]["account"]["keys"][0]
        .as_str()
        .expect("a key")
}

/// The key of the person who runs the server.
fn creator() -> ssh_key::PrivateKey {
    ssh_key::private::Ed25519Keypair::from_seed(&[7; 32]).into()
}

fn creator_key() -> String {
    creator().public_key().to_openssh().expect("a key")
}

/// Positioned records of a history as one part, changed by `change`.
fn part(history: &History, events: usize, change: impl Fn(&mut Vec<Value>)) -> String {
    let record = |entry: &Value| {
        let event = &entry["event"];
        json!({
            "position": entry["position"],
            "time": entry["time"],
            "id": event["id"],
            "hash": Hash::of(canonical_json(event).as_bytes()).to_string(),
            "scope": event["scope"],
            "event": event,
        })
    };
    let mut records: Vec<Value> = history.entries[..events].iter().map(record).collect();
    change(&mut records);
    let through = records.last().map(|record| record["position"].clone());
    json!({ "records": records, "through": through }).to_string()
}

fn announcement(key: &ssh_key::PrivateKey, url: &str, tenant: &str, parts: &[&str]) -> Value {
    let hashes: Vec<Hash> = parts.iter().map(|part| Hash::of(part.as_bytes())).collect();
    let message = wire::history_message(url, tenant.parse().expect("ID"), &hashes);
    let signature = key.sign("hone", ssh_key::HashAlg::Sha512, &message);
    let blob = signature.expect("signs").to_pem(Default::default());
    let blob = blob.expect("a text");
    let blob: String = blob.lines().filter(|line| !line.starts_with('-')).collect();
    wire::from_announcement(
        &hashes,
        &json!({ "algorithm": "ssh-ed25519", "value": blob }),
    )
}

impl Server {
    fn announce(&self, tenant: &str, announcement: &Value) -> (u16, Value) {
        self.post(&format!("/{tenant}/history"), announcement)
    }

    fn part(&self, tenant: &str, part: &str) -> (u16, Value) {
        let url = format!("{}/{tenant}/history", self.base);
        self.send(self.http.put(url).body(part.to_owned()))
    }
}

/// Whoever knows a history, or a part of it, cannot place it without a fresh signature of a
/// listed key for exactly this server and these parts.
#[test]
fn only_a_listed_key_brings_a_history() {
    let history = History::new("identity");
    let tenant = history.tenant();
    let scratch = Scratch::new("arriving");
    let server = scratch.start(&[&creator_key()]);
    let whole = part(&history, 20, |_| {});
    let shortened = part(&history, 5, |_| {});
    let refused = (403, "not-allowed");
    let stranger = ssh_key::private::Ed25519Keypair::from_seed(&[8; 32]).into();
    let by_stranger = announcement(&stranger, URL, tenant, &[&whole]);
    assert_eq!(error(&server.announce(tenant, &by_stranger)), refused);
    let elsewhere = announcement(&creator(), "https://other.example", tenant, &[&whole]);
    assert_eq!(error(&server.announce(tenant, &elsewhere)), refused);
    let valid = announcement(&creator(), URL, tenant, &[&whole]);
    let mut exchanged = valid.clone();
    exchanged["parts"] = announcement(&stranger, URL, tenant, &[&shortened])["parts"].clone();
    assert_eq!(error(&server.announce(tenant, &exchanged)), refused);
    let other = Id::generate().to_string();
    assert_eq!(error(&server.announce(&other, &valid)), refused);
    assert_eq!(error(&server.part(tenant, &whole)), (404, "not-found"));
    let files = || std::fs::read_dir(&scratch.root).expect("readable").count();
    assert_eq!(files(), 0, "a refused announcement leaves no file");

    let missing = |part: usize| (200, json!({ "missing": part }));
    let complete = (200, json!({ "complete": true }));
    assert_eq!(server.announce(tenant, &valid), missing(0));
    assert_eq!(error(&server.part(tenant, &shortened)), (404, "not-found"));
    let challenge = format!("/{tenant}/challenge");
    let hidden = server.post(&challenge, &json!({}));
    assert_eq!(error(&hidden), (404, "not-found"), "not before it is whole");
    assert_eq!(server.part(tenant, &whole), complete);
    assert_eq!(files(), 1, "only the tenant is left");
    let anna = Session::new(&server, &history, "device-anna");
    assert_eq!(anna.read_all().len(), 20);
    anna.submit(&history.device("device-anna").note("tenant"));

    assert_eq!(server.announce(tenant, &valid), complete, "a lost answer");
    let another = announcement(&creator(), URL, tenant, &[&shortened]);
    assert_eq!(
        error(&server.announce(tenant, &another)),
        (409, "tenant-exists")
    );
    assert_eq!(anna.read_all().len(), 21);
}

#[test]
fn a_history_arrives_in_parts_also_after_a_restart() {
    let history = History::new("identity");
    let tenant = history.tenant();
    let scratch = Scratch::new("parts");
    let first = part(&history, 9, |_| {});
    let second = part(&history, 20, |records| drop(records.drain(..9)));
    let announced = announcement(&creator(), URL, tenant, &[&first, &second]);
    let missing = |part: usize| (200, json!({ "missing": part }));
    let server = scratch.start(&[&creator_key()]);
    assert_eq!(server.announce(tenant, &announced), missing(0));
    assert_eq!(error(&server.part(tenant, &second)), (404, "not-found"));
    assert_eq!(server.part(tenant, &first), missing(1));
    assert_eq!(server.part(tenant, &first), missing(1), "a lost answer");
    assert_eq!(server.announce(tenant, &announced), missing(1));
    drop(server);
    let server = scratch.start(&[&creator_key()]);
    assert_eq!(server.announce(tenant, &announced), missing(0));
    assert_eq!(server.part(tenant, &first), missing(1));
    let complete = (200, json!({ "complete": true }));
    assert_eq!(server.part(tenant, &second), complete);
    let anna = Session::new(&server, &history, "device-anna");
    let found = anna.read_all();
    assert_eq!(found.len(), 20);
    for (record, entry) in found.iter().zip(&history.entries) {
        assert_eq!(record["position"], entry["position"]);
        assert_eq!(record["time"], entry["time"]);
        assert_eq!(record["event"], entry["event"]);
    }
}

type Change = fn(&mut Vec<Value>);

#[test]
fn a_history_that_cannot_be_continued_is_rejected() {
    let history = History::new("identity");
    let tenant = history.tenant();
    let scratch = Scratch::new("unfit");
    let server = scratch.start(&[&creator_key()]);
    let changes: [(&str, Change); 7] = [
        ("position 2 follows 0", |records| drop(records.remove(0))),
        ("position 5 follows 3", |records| drop(records.remove(3))),
        ("the time goes back at position 6", |records| {
            records[5]["time"] = records[0]["time"].clone();
        }),
        ("comes twice", |records| {
            let position = records[7]["position"].clone();
            records[7] = records[6].clone();
            records[7]["position"] = position;
        }),
        ("is not the one named", |records| {
            records[2]["event"]["payload"]["name"] = json!("Other");
        }),
        ("the event at position 9 is missing", |records| {
            records[8]
                .as_object_mut()
                .expect("a record")
                .remove("event");
        }),
        ("creates no tenant", |records| {
            let forged = &mut records[0]["event"];
            forged["payload"]["name"] = json!("Other");
            let hash = Hash::of(canonical_json(forged).as_bytes()).to_string();
            records[0]["hash"] = json!(hash);
        }),
    ];
    for (reason, change) in changes {
        let part = part(&history, 20, change);
        let announced = announcement(&creator(), URL, tenant, &[&part]);
        assert_eq!(server.announce(tenant, &announced).0, 200);
        let (status, answer) = server.part(tenant, &part);
        assert_eq!((status, &answer["error"]), (422, &json!("rejected")));
        let message = answer["message"].as_str().expect("a message");
        assert!(message.contains(reason), "{reason}: {message}");
        let files = std::fs::read_dir(&scratch.root).expect("readable").count();
        assert_eq!(files, 0, "{reason}");
    }
    let other = History::new("tenancy");
    let part = part(&other, 5, |_| {});
    let announced = announcement(&creator(), URL, tenant, &[&part]);
    assert_eq!(server.announce(tenant, &announced).0, 200);
    let (_, answer) = server.part(tenant, &part);
    let message = answer["message"].as_str().expect("a message");
    assert!(message.contains("another tenant"), "{message}");
}

#[test]
fn logging_in_needs_a_fresh_challenge_signed_for_this_server() {
    let history = History::new("identity");
    let revoked = history.find("device.revoked", |_| true);
    let scratch = Scratch::new("login").holding(&history, revoked);
    let server = scratch.start(&[]);
    let tenant = history.tenant();
    let anna = history.device("device-anna");
    let refused = (401, "login-needed");

    let challenge = server.challenge(tenant);
    let elsewhere = server.answer(tenant, &anna, "https://evil.example", &challenge);
    assert_eq!(error(&elsewhere), refused);
    let bob = history.device("device-bob");
    let thief = Device {
        key: bob.key,
        ..anna.clone()
    };
    assert_eq!(
        error(&server.answer(tenant, &thief, URL, &challenge)),
        refused
    );
    assert_eq!(server.answer(tenant, &anna, URL, &challenge).0, 200);
    assert_eq!(
        error(&server.answer(tenant, &anna, URL, &challenge)),
        refused
    );
    let invented = "1.00.sha256:00";
    assert_eq!(error(&server.answer(tenant, &anna, URL, invented)), refused);
    let dan = history.device("device-dan");
    let challenge = server.challenge(tenant);
    assert_eq!(
        error(&server.answer(tenant, &dan, URL, &challenge)),
        refused
    );

    let read = format!("/{tenant}/read");
    assert_eq!(error(&server.post(&read, &json!({}))), refused);
    let nowhere = format!("/{}/challenge", Id::generate());
    assert_eq!(
        error(&server.post(&nowhere, &json!({}))),
        (404, "not-found")
    );
}

#[test]
fn a_request_counts_once_and_as_signed() {
    let history = History::new("identity");
    let scratch = Scratch::new("signing").holding(&history, 1);
    let server = scratch.start(&[]);
    let anna = Session::new(&server, &history, "device-anna");
    let refused = (401, "login-needed");
    let request = anna.signed("POST", "read", "{}");
    let again = request.try_clone().expect("a copy");
    assert_eq!(server.send(request).0, 200);
    assert_eq!(error(&server.send(again)), refused);
    let changed = anna.signed("POST", "read", "{}").body(r#"{"after":1}"#);
    assert_eq!(error(&server.send(changed)), refused);
    let status = |change: fn(&mut Request)| {
        let mut request = anna.signed("POST", "read", "{}").build().expect("valid");
        change(&mut request);
        let answer = server.http.execute(request).expect("an answer");
        answer.status().as_u16()
    };
    assert_eq!(status(|_| {}), 200);
    let renumbered = |request: &mut Request| {
        request.headers_mut().insert("hone-number", 99.into());
    };
    assert_eq!(status(renumbered), 401);
    let redirected = |request: &mut Request| {
        let path = request.url().path().replace("/read", "/content");
        request.url_mut().set_path(&path);
    };
    assert_eq!(status(redirected), 401);
    let thief = Session {
        key: "device-bob",
        name: anna.name.clone(),
        tenant: anna.tenant.clone(),
        number: AtomicU64::new(50),
        ..Session::new(&server, &history, "device-anna")
    };
    assert_eq!(error(&thief.post("read", &json!({}))), refused);
    assert_eq!(anna.post("read", &json!({})).0, 200);
}

#[test]
fn a_new_device_asks_waits_and_joins() {
    let history = History::new("identity");
    let requested = history.find("device.requested", |_| true);
    let certified = history.find("device.certified", |_| true);
    let scratch = Scratch::new("joining").holding(&history, requested - 1);
    let server = scratch.start(&[]);
    let tenant = history.tenant();
    let path = format!("/{tenant}/request");
    let ask = |event: &Value| server.post(&path, &json!({ "events": [event] }));

    let mut forged = history.event(requested).clone();
    forged["payload"]["name"] = json!("Forged");
    assert_eq!(error(&ask(&forged)), (422, "rejected"));
    assert_eq!(error(&ask(history.event(certified))), (403, "not-allowed"));
    let expected = json!({ "positions": [requested] });
    assert_eq!(ask(history.event(requested)), (200, expected.clone()));
    assert_eq!(ask(history.event(requested)), (200, expected));

    let bob = Session::new(&server, &history, "device-bob");
    let scopes = |records: Vec<Value>| -> BTreeSet<String> {
        let scope = |record: &Value| record["scope"].as_str().expect("scope").to_owned();
        records.iter().map(scope).collect()
    };
    assert_eq!(scopes(bob.read_all()), ["tenant".to_owned()].into());
    let top = format!("layer/{tenant}");
    let chosen = json!({ "scopes": [{ "scope": top }] });
    assert_eq!(error(&bob.post("read", &chosen)), (403, "not-allowed"));
    let note = history.device("device-bob").note("tenant");
    let submission = json!({ "events": [note] });
    assert_eq!(
        error(&bob.post("submit", &submission)),
        (403, "not-allowed")
    );
    assert_eq!(error(&bob.post("content", &json!(1))), (403, "not-allowed"));

    let anna = Session::new(&server, &history, "device-anna");
    anna.submit(history.event(certified));
    assert_eq!(bob.post("read", &chosen).0, 200);
    assert!(bob.submit(&note)["positions"].is_array());
}

/// Every account gets exactly what it may read, also after a move took rights away and gave them.
#[test]
fn a_device_reads_what_its_account_may_read() {
    let history = History::new("tenancy");
    let scratch = Scratch::new("reading").holding(&history, history.entries.len());
    let mut node = Node::new(std::sync::Arc::new(scratch.store(&history)), View::Whole);
    node.advance().expect("advance");
    let server = scratch.start(&[]);
    let mut sizes = BTreeSet::new();
    for key in ["device-anna", "device-bob6", "device-carl", "device-mia"] {
        let account = history.device(key).account.parse().expect("ID");
        let expected: Vec<Value> = scratch
            .store(&history)
            .read(&node.readable(account), 0, usize::MAX)
            .expect("read")
            .records
            .iter()
            .map(|record| json!([record.position, record.scope.to_string()]))
            .collect();
        let found: Vec<Value> = Session::new(&server, &history, key)
            .read_all()
            .iter()
            .map(|record| json!([record["position"], record["scope"]]))
            .collect();
        assert_eq!(found, expected, "{key}");
        sizes.insert(found.len());
    }
    assert!(sizes.len() > 2, "the accounts read different parts");
    let whole = scratch
        .store(&history)
        .read(&Selection::All, 0, usize::MAX)
        .expect("read");
    assert!(sizes.iter().all(|size| *size < whole.records.len()));
}

#[test]
fn a_move_takes_reading_from_one_and_gives_it_to_the_other() {
    let history = History::new("tenancy");
    let project = history.event(history.find("project.created", |_| true))["id"].clone();
    let project = project.as_str().expect("ID");
    let moved = history.find("layer.moved", |_| true);
    let arrived = history.find("project.renamed", |event| {
        event["payload"]["name"] == "Webshop"
    }) - 1;
    let scratch = Scratch::new("moving").holding(&history, moved);
    let server = scratch.start(&[]);
    let bob = Session::new(&server, &history, "device-bob6");
    let carl = Session::new(&server, &history, "device-carl");
    let own = json!({ "scopes": [{ "scope": format!("project/{project}"), "below": true }] });
    assert_eq!(bob.post("read", &own).0, 200);
    assert_eq!(error(&carl.post("read", &own)), (403, "not-allowed"));

    let answer = carl.submit(history.event(arrived));
    assert_eq!(answer, json!({ "positions": [moved + 1] }));
    assert_eq!(error(&bob.post("read", &own)), (403, "not-allowed"));
    let (status, page) = carl.post("read", &own);
    assert_eq!(status, 200);
    let note = &page["records"][0]["event"];
    assert_eq!(note["type"], "x-note", "written before Carl could read");
    let readable = page["readable"].as_array().expect("readable");
    assert!(readable.contains(&own["scopes"][0]));

    let bob_writes = history
        .device("device-bob6")
        .note(&format!("project/{project}"));
    let refused = json!({ "refused": { "code": "not-allowed", "event": bob_writes["id"] } });
    assert_eq!(bob.submit(&bob_writes), refused);
}

#[test]
fn a_device_writes_only_as_itself_and_learns_nothing_from_conditions() {
    let history = History::new("tenancy");
    let scratch = Scratch::new("writing").holding(&history, history.entries.len());
    let server = scratch.start(&[]);
    let mallory = Session::new(&server, &history, "device-mia");
    let device = history.device("device-mia");
    let carl = history.device("device-carl");
    let refusal = |event: &Value| {
        let answer = mallory.submit(event);
        assert_eq!(answer["refused"]["event"], event["id"], "{answer}");
        answer["refused"]["code"].clone()
    };
    assert_eq!(refusal(&carl.note("tenant")), "not-allowed");
    let disguised = Device {
        account: carl.account.clone(),
        ..device.clone()
    };
    assert_eq!(refusal(&disguised.note("tenant")), "not-allowed");
    let borrowed = Device {
        id: carl.id.clone(),
        ..device.clone()
    };
    assert_eq!(refusal(&borrowed.note("tenant")), "not-allowed");
    let below = json!({ "scopes": [{ "scope": "tenant", "below": true }] });
    assert_eq!(error(&mallory.post("read", &below)), (403, "not-allowed"));
    let personal = |account: &str| format!("layer/{account}");
    assert_eq!(
        refusal(&device.note(&personal(&carl.account))),
        "not-allowed"
    );
    assert!(mallory.submit(&device.note(&personal(&device.account)))["positions"].is_array());
    let team_a = history.event(history.find("layer.created", |event| {
        event["payload"]["name"] == "Team A"
    }))["id"]
        .as_str()
        .expect("ID");
    assert_eq!(refusal(&device.note(&personal(team_a))), "not-allowed");

    let guarded = |scope: &str| {
        let body = json!({
            "events": [device.note(&personal(&device.account))],
            "condition": { "unchanged": [{ "scope": scope }], "after": 1000 },
        });
        mallory.post("submit", &body).1
    };
    assert!(guarded("tenant")["positions"].is_array());
    let failed = json!({ "refused": { "code": "condition-failed" } });
    assert_eq!(guarded(&personal(team_a)), failed, "it would hold");
}

#[test]
fn a_waiting_device_hears_of_a_change_and_of_its_revocation() {
    let history = History::new("identity");
    let revoked = history.find("device.revoked", |_| true);
    let scratch = Scratch::new("waiting").holding(&history, revoked - 1);
    let server = scratch.start(&[]);
    let dan = Session::new(&server, &history, "device-dan");
    let anna = Session::new(&server, &history, "device-anna");
    let wait = |after: usize| {
        let started = Instant::now();
        let answer = dan.post("read", &json!({ "after": after, "wait": 20 }));
        (answer, started.elapsed())
    };
    let (answer, elapsed) = wait(0);
    assert!(!answer.1["records"].as_array().expect("records").is_empty());
    assert!(elapsed < Duration::from_secs(5), "records are there");

    let later = |event: Value| {
        std::thread::scope(|scope| {
            let waiting = scope.spawn(|| {
                let known = anna.read_all().last().expect("a record")["position"].clone();
                wait(usize::try_from(known.as_u64().expect("a position")).expect("small"))
            });
            std::thread::sleep(Duration::from_millis(1500));
            let writer = if event["account"] == history.device("device-dan").account.as_str() {
                Session::new(&server, &history, "device-dan")
            } else {
                Session::new(&server, &history, "device-anna")
            };
            writer.submit(&event);
            waiting.join().expect("an answer")
        })
    };
    let note = history.device("device-anna").note("tenant");
    let (answer, elapsed) = later(note.clone());
    assert_eq!(answer.1["records"][0]["id"], note["id"]);
    assert!(elapsed > Duration::from_millis(300) && elapsed < Duration::from_secs(10));
    let (answer, elapsed) = later(history.event(revoked).clone());
    assert_eq!(error(&answer), (401, "login-needed"));
    assert!(elapsed < Duration::from_secs(10));
}

#[test]
fn stopping_answers_those_who_wait() {
    let history = History::new("identity");
    let scratch = Scratch::new("stopping").holding(&history, 1);
    let mut server = scratch.start(&[]);
    let handle = server.handle.take().expect("running");
    let anna = Session::new(&server, &history, "device-anna");
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| anna.post("read", &json!({ "after": 1, "wait": 30 })));
        std::thread::sleep(Duration::from_millis(500));
        let started = Instant::now();
        handle.stop().expect("stops");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(waiting.join().expect("an answer").0, 200);
    });
}

#[test]
fn content_goes_to_certified_devices_only() {
    let history = History::new("identity");
    let scratch = Scratch::new("content").holding(&history, 1);
    let server = scratch.start(&[]);
    let anna = Session::new(&server, &history, "device-anna");
    let content = json!({ "a": 1 });
    let (_, kept) = anna.post("content", &content);
    let expected = Hash::of(content.to_string().as_bytes()).to_string();
    assert_eq!(kept, json!({ "hash": expected }));
    let get = |request: RequestBuilder| {
        let response = request.send().expect("an answer");
        (response.status().as_u16(), response.text().expect("text"))
    };
    let path = |hash: &str| format!("content/{hash}");
    let found = get(anna.signed("GET", &path(&expected), ""));
    assert_eq!(found, (200, content.to_string()));
    let other = Hash::of(b"other").to_string();
    assert_eq!(get(anna.signed("GET", &path(&other), "")).0, 404);
    let url = format!("{}/{}/{}", server.base, anna.tenant, path(&expected));
    assert_eq!(get(server.http.get(url)).0, 401);
}

#[test]
fn a_malformed_request_is_refused() {
    let history = History::new("identity");
    let scratch = Scratch::new("malformed").holding(&history, 1);
    let server = scratch.start(&[]);
    let anna = Session::new(&server, &history, "device-anna");
    for (path, body) in [
        ("read", json!({ "after": -1 })),
        ("read", json!({ "scopes": [{ "scope": "nowhere" }] })),
        ("submit", json!({ "events": [{}] })),
        ("submit", json!({ "events": 1 })),
        (
            "submit",
            json!({ "events": [], "condition": { "after": 1.5 } }),
        ),
    ] {
        assert_eq!(error(&anna.post(path, &body)), (400, "malformed"), "{body}");
    }
}

#[test]
fn the_configuration_names_its_first_problem() {
    let scratch = Scratch::new("configuration");
    let path = scratch.root.join("server.yaml");
    let load = |text: &str| {
        std::fs::write(&path, text).expect("writable");
        Config::load(&path)
    };
    let history = History::new("identity");
    let valid = format!(
        "listen: 127.0.0.1:8470\nurl: https://hone.example\ndata: tenants\ncreators:\n  - {}\n",
        anna_key(&history)
    );
    let config = load(&valid).expect("a configuration");
    assert_eq!(config.data, scratch.root.join("tenants"));
    assert_eq!(config.creators, [anna_key(&history).to_owned()].into());
    for (from, to, message) in [
        (
            "listen: 127.0.0.1:8470",
            "listen: here",
            "`listen` is no address",
        ),
        ("https://hone.example", "hone.example", "`url` starts with"),
        (
            "https://hone.example",
            "https://hone.example/",
            "`url` starts with",
        ),
        ("data: tenants\n", "", "`data` is missing"),
        ("data:", "date:", "`date` is unknown"),
        ("ssh-ed25519 ", "ssh-dss ", "is no SSH key"),
    ] {
        let error = load(&valid.replace(from, to)).expect_err(to);
        assert!(error.contains(message), "{error}");
        assert!(error.contains("server.yaml"), "{error}");
    }
}

#[test]
fn a_batch_may_write_in_the_project_it_creates() {
    let history = History::new("tenancy");
    let created = history.find("project.created", |_| true);
    let scratch = Scratch::new("offline").holding(&history, created - 1);
    let server = scratch.start(&[]);
    let bob = Session::new(&server, &history, "device-bob6");
    let project = history.event(created)["id"].as_str().expect("ID");
    let note = history
        .device("device-bob6")
        .note(&format!("project/{project}"));
    assert_eq!(bob.submit(&note)["refused"]["code"], "not-allowed");
    let batch = Batch {
        condition: None,
        ..wire::to_batch(&json!({ "events": [history.event(created), note] })).expect("a batch")
    };
    let (_, answer) = bob.post("submit", &wire::from_batch(&batch));
    assert_eq!(answer, json!({ "positions": [created, created + 1] }));

    // Later the project hangs below a layer that Bob does not read. Naming its creation again
    // gives no way back in.
    let scratch = Scratch::new("no-way-back").holding(&history, 73);
    let server = scratch.start(&[]);
    let bob = Session::new(&server, &history, "device-bob6");
    let (_, answer) = bob.post("submit", &wire::from_batch(&batch));
    let refused = json!({ "code": "not-allowed", "event": batch.events[1].id().to_string() });
    assert_eq!(answer, json!({ "refused": refused }));
}

#[test]
fn a_device_that_knows_another_history_is_declined() {
    let history = History::new("identity");
    let scratch = Scratch::new("restored").holding(&history, 5);
    let server = scratch.start(&[]);
    let anna = Session::new(&server, &history, "device-anna");
    let hash = |position: usize| {
        let event = canonical_json(history.event(position));
        Hash::of(event.as_bytes()).to_string()
    };
    let read = |position: usize, hash: String| {
        let latest = json!({ "position": position, "hash": hash });
        anna.post("read", &json!({ "latest": latest }))
    };
    assert_eq!(read(5, hash(5)).0, 200);
    let declined = (409, "another-history");
    for (position, hash) in [(5, hash(4)), (6, hash(6)), (0, hash(1))] {
        assert_eq!(error(&read(position, hash)), declined, "{position}");
    }
}
