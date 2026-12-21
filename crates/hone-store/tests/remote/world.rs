//! A tenant on a real server, with accounts and devices that sign for real.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer as _, SigningKey};
use hone_protocol::{Event, Hash, Id, Scope, canonical_json};
use hone_server::{Config, Handle};
use hone_store::{Access, Batch, Connection, EventStore, Local, Outcome, Page, Remote, Selection};
use serde_json::{Value, json};
use ssh_key::private::Ed25519Keypair;
use ssh_key::{HashAlg, PrivateKey};

pub const PATIENCE: Duration = Duration::from_secs(20);

pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hone-remote-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temporary directory");
        Self(root)
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.0.join(format!("{name}.hone"))
    }

    /// Whether a text stands in a file whose name starts like this.
    pub fn holds(&self, name: &str, text: &str) -> bool {
        std::fs::read_dir(&self.0)
            .expect("directory")
            .map(|entry| entry.expect("entry"))
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(name))
            .map(|entry| std::fs::read(entry.path()).expect("readable"))
            .any(|bytes| {
                bytes
                    .windows(text.len())
                    .any(|part| part == text.as_bytes())
            })
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn secret(name: &str) -> [u8; 32] {
    let hash = Hash::of(name.as_bytes()).to_string();
    let digits = hash.strip_prefix("sha256:").expect("a hash");
    std::array::from_fn(|index| {
        u8::from_str_radix(&digits[2 * index..2 * index + 2], 16).expect("a digit")
    })
}

fn device_key(name: &str) -> SigningKey {
    SigningKey::from_bytes(&secret(name))
}

fn public(name: &str) -> String {
    STANDARD.encode(device_key(name).verifying_key().to_bytes())
}

pub fn sign(name: &str, message: &[u8]) -> String {
    STANDARD.encode(device_key(name).sign(message).to_bytes())
}

fn ssh_key(name: &str) -> PrivateKey {
    PrivateKey::from(Ed25519Keypair::from_seed(&secret(name)))
}

pub fn ssh_public(name: &str) -> String {
    ssh_key(name).public_key().to_openssh().expect("a key")
}

/// The signature of an SSH key in the form of an event's member `account`.
pub fn ssh_sign(name: &str, message: &[u8]) -> Value {
    let signature = ssh_key(name).sign("hone", HashAlg::Sha512, message);
    let blob = signature.expect("signs").to_pem(Default::default());
    let blob: String = blob
        .expect("a text")
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    json!({ "algorithm": "ssh-ed25519", "value": blob })
}

/// A person with one device. The name gives the keys.
#[derive(Clone)]
pub struct Person {
    pub name: &'static str,
    pub account: Id,
    pub device: Id,
}

impl Person {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            account: Id::generate(),
            device: Id::generate(),
        }
    }

    fn device_name(&self) -> String {
        format!("device of {}", self.name)
    }

    pub fn event(&self, scope: Scope, event_type: &str, payload: Value) -> Event {
        let mut event = json!({
            "id": Id::generate().to_string(),
            "scope": scope.to_string(),
            "type": event_type,
            "account": self.account.to_string(),
            "device": self.device.to_string(),
            "payload": payload,
        });
        let message = canonical_json(&event).into_bytes();
        let mut signatures = json!({
            "device": { "algorithm": "ed25519", "value": sign(&self.device_name(), &message) }
        });
        if !["x-note", "project.created", "layer.created"].contains(&event_type) {
            signatures["account"] = ssh_sign(self.name, &message);
        }
        if ["tenant.created", "device.certified"].contains(&event_type) {
            signatures["authority"] =
                json!({ "algorithm": "ed25519", "value": sign("authority", &message) });
        }
        event["signatures"] = signatures;
        Event::from_value(event).expect("a valid envelope")
    }

    pub fn note(&self, scope: Scope, text: &str) -> Event {
        self.event(scope, "x-note", json!({ "text": text }))
    }

    pub fn creates_tenant(&self) -> Event {
        self.event(
            Scope::Tenant,
            "tenant.created",
            json!({
                "name": "Acme",
                "protocol": 1,
                "authority": public("authority"),
                "account": {
                    "account": self.account.to_string(),
                    "kind": "person",
                    "name": self.name,
                    "keys": [ssh_public(self.name)],
                },
                "device": {
                    "device": self.device.to_string(),
                    "key": public(&self.device_name()),
                },
            }),
        )
    }

    pub fn creates_account(&self, other: &mut Person) -> Event {
        let event = self.event(
            Scope::Tenant,
            "account.created",
            json!({ "kind": "person", "name": other.name, "keys": [ssh_public(other.name)] }),
        );
        other.account = event.id();
        event
    }

    pub fn requests(&self) -> Event {
        self.event(
            Scope::Tenant,
            "device.requested",
            json!({
                "account": self.account.to_string(),
                "device": self.device.to_string(),
                "key": public(&self.device_name()),
            }),
        )
    }

    pub fn certifies(&self, other: &Person) -> Event {
        self.event(
            Scope::Tenant,
            "device.certified",
            json!({
                "account": other.account.to_string(),
                "device": other.device.to_string(),
                "key": public(&other.device_name()),
            }),
        )
    }

    pub fn changes_member(&self, event_type: &str, layer: Id, member: &Person) -> Event {
        let payload = json!({ "account": member.account.to_string() });
        self.event(Scope::Layer(layer), event_type, payload)
    }

    pub fn access(&self, server: &str, tenant: Id) -> Access {
        let name = self.device_name();
        Access {
            server: server.to_owned(),
            tenant,
            device: self.device,
            sign: Arc::new(move |message| sign(&name, message)),
        }
    }
}

/// A server that can be stopped and started again at the same address.
pub struct Server {
    pub url: String,
    config: Config,
    handle: Option<Handle>,
}

impl Server {
    pub fn start(data: &Path, creators: &[&str]) -> Self {
        let free = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let listen = free.local_addr().expect("an address");
        drop(free);
        let url = format!("http://{listen}");
        let config = Config {
            listen,
            url: url.clone(),
            data: data.to_owned(),
            creators: creators.iter().map(|name| ssh_public(name)).collect(),
        };
        let mut server = Self {
            url,
            config,
            handle: None,
        };
        server.resume();
        server
    }

    pub fn resume(&mut self) {
        let deadline = Instant::now() + PATIENCE;
        while self.handle.is_none() {
            match hone_server::start(self.config.clone()) {
                Ok(handle) => self.handle = Some(handle),
                Err(error) => assert!(Instant::now() < deadline, "{error}"),
            }
        }
    }

    pub fn stop(&mut self) {
        if let Some(handle) = self.handle.take() {
            handle.stop().expect("stops");
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Anna's tenant with two projects, on a server, and Bob, who is a member of the first.
pub struct World {
    pub tenant: Id,
    pub projects: [Id; 2],
    pub anna: Person,
    pub bob: Person,
    pub server: Server,
    pub scratch: Scratch,
}

impl World {
    pub fn new(name: &str) -> Self {
        let scratch = Scratch::new(name);
        let anna = Person::new("Anna");
        let mut bob = Person::new("Bob");
        let created = anna.creates_tenant();
        let tenant = created.id();
        let top = Scope::Layer(tenant);
        let projects =
            ["One", "Two"].map(|name| anna.event(top, "project.created", json!({ "name": name })));
        let ids = projects.each_ref().map(Event::id);
        let member = json!({ "role": "member", "rights": ["project.read", "project.create"] });
        let mut events = vec![created];
        events.extend(projects);
        events.push(anna.event(top, "role.defined", member));
        events.push(anna.creates_account(&mut bob));
        events.push(bob.requests());
        events.push(anna.certifies(&bob));
        events.push(anna.changes_member("member.added", ids[0], &bob));
        let store = Local::open(&scratch.file(&format!("server/{tenant}"))).or_else(|_| {
            std::fs::create_dir_all(scratch.0.join("server")).expect("a directory");
            Local::open(&scratch.file(&format!("server/{tenant}")))
        });
        place_all(&store.expect("a history"), events);
        let server = Server::start(&scratch.0.join("server"), &["Anna"]);
        Self {
            tenant,
            projects: ids,
            anna,
            bob,
            server,
            scratch,
        }
    }

    /// Opens the copy of a person's device, without waiting for the server.
    pub fn open(&self, person: &Person) -> Remote {
        let access = person.access(&self.server.url, self.tenant);
        Remote::open(&self.scratch.file(person.name), access).expect("a copy")
    }

    /// Opens the copy of a person's device and waits until it is complete.
    pub fn join(&self, person: &Person) -> Remote {
        let remote = self.open(person);
        until("online", || remote.connection() == Connection::Online);
        remote
    }

    /// The history as the server holds it.
    pub fn whole(&self) -> Local {
        Local::open(&self.scratch.file(&format!("server/{}", self.tenant))).expect("a history")
    }
}

pub fn place_all(store: &dyn EventStore, events: Vec<Event>) {
    for event in events {
        let batch = Batch {
            events: vec![event],
            condition: None,
        };
        let outcome = store.submit(&batch).expect("submit");
        assert!(matches!(outcome, Outcome::Positioned(_)), "{outcome:?}");
    }
}

pub fn until(what: &str, holds: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !holds() {
        assert!(Instant::now() < deadline, "not in time: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn everything(store: &dyn EventStore) -> Page {
    store
        .read(&Selection::All, 0, usize::MAX)
        .expect("readable")
}

/// The texts of the notes a store holds.
pub fn notes(store: &dyn EventStore) -> Vec<String> {
    everything(store)
        .records
        .iter()
        .filter_map(|record| record.event.as_ref())
        .filter_map(|event| Some(event.payload()["text"].as_str()?.to_owned()))
        .collect()
}
