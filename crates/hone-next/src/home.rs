use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hone_node::{Node, Verdict, View};
use hone_protocol::{Event, Id, Scope, canonical_json, parse_json};
use hone_store::{
    Access, Batch, Connection, EventStore, Local, NotHandedOver, Outcome, Position, Remote,
    Revision, StoreError, hand_over,
};
use serde_json::{Value, json};

use crate::keys;

const PATIENCE: Duration = Duration::from_secs(10);

/// A directory with what one device knows of one tenant: its keys and its history.
pub(crate) struct Home {
    directory: PathBuf,
    context: Value,
}

/// How an event is signed besides by its device.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Signed {
    ByAccount,
    ByAccountAndAuthority,
}

/// The history of a home, open.
pub(crate) enum History {
    Here(Arc<Local>),
    OnServer(Arc<Remote>),
}

impl History {
    pub(crate) fn store(&self) -> Arc<dyn EventStore> {
        match self {
            Self::Here(store) => Arc::clone(store) as _,
            Self::OnServer(store) => Arc::clone(store) as _,
        }
    }

    /// Judges what is there. A copy catches up with its server first, as far as it answers soon.
    pub(crate) fn judged(&self) -> Result<Node, String> {
        let mut view = View::Whole;
        if let Self::OnServer(remote) = self {
            view = View::Partial;
            let deadline = Instant::now() + PATIENCE;
            while matches!(remote.connection(), Connection::Offline(_)) && Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            match remote.connection() {
                Connection::Online | Connection::Elsewhere => {}
                Connection::Offline(reason) => eprintln!("offline: {reason}"),
                Connection::TurnedAway => eprintln!("the server does not let this device in"),
            }
        }
        let mut node = Node::new(self.store(), view);
        node.advance().map_err(|error| error.to_string())?;
        Ok(node)
    }
}

impl Home {
    pub(crate) fn open(directory: &Path) -> Result<Self, String> {
        let path = directory.join("context.json");
        let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let context = parse_json(&bytes).map_err(|error| error.to_string())?;
        Ok(Self {
            directory: directory.to_owned(),
            context,
        })
    }

    /// A home for a new device. `context` names the tenant and the account where they exist.
    fn new(directory: &Path, ssh_key: &Path, context: Value) -> Result<Self, String> {
        std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
        if directory.join("context.json").exists() {
            return Err(format!("{} has a tenant already", directory.display()));
        }
        let ssh_key = ssh_key.canonicalize().map_err(|error| error.to_string())?;
        let mut home = Self {
            directory: directory.to_owned(),
            context,
        };
        home.context["ssh-key"] = json!(ssh_key.to_str().ok_or("the path is no UTF-8")?);
        home.context["device"] = json!(Id::generate().to_string());
        home.context["device-key"] = json!(keys::generate());
        Ok(home)
    }

    /// Creates a tenant on this machine.
    pub(crate) fn create(
        directory: &Path,
        ssh_key: &Path,
        tenant: &str,
        person: &str,
    ) -> Result<Self, String> {
        let authority = keys::generate();
        let account = Id::generate().to_string();
        let mut home = Self::new(
            directory,
            ssh_key,
            json!({ "authority-key": authority, "account": account }),
        )?;
        let payload = json!({
            "name": tenant,
            "protocol": 1,
            "authority": keys::public(&authority)?,
            "account": {
                "account": account,
                "kind": "person",
                "name": person,
                "keys": [keys::ssh_public(ssh_key)?],
            },
            "device": {
                "device": home.text("device")?,
                "key": keys::public(home.text("device-key")?)?,
            },
        });
        let event = home.event(
            Scope::Tenant,
            "tenant.created",
            &payload,
            Signed::ByAccountAndAuthority,
        )?;
        home.context["tenant"] = json!(event.id().to_string());
        home.save()?;
        home.write(event)?;
        Ok(home)
    }

    /// Prepares a device for a tenant on a server. It still has to ask to be certified.
    pub(crate) fn join(
        directory: &Path,
        ssh_key: &Path,
        server: &str,
        tenant: Id,
        account: Id,
    ) -> Result<Self, String> {
        let context = json!({
            "server": server,
            "tenant": tenant.to_string(),
            "account": account.to_string(),
        });
        let home = Self::new(directory, ssh_key, context)?;
        home.save()?;
        Ok(home)
    }

    /// Moves the history to a server.
    pub(crate) fn hand_over(&mut self, server: &str) -> Result<(), String> {
        if let Some(known) = self.context["server"].as_str() {
            return Err(format!("the tenant lives on {known} already"));
        }
        let ssh_key = self.ssh_key()?;
        let moved = hand_over(&self.file(), server, |message| {
            keys::ssh_sign(&ssh_key, message)
        });
        // It is a copy already where the program ended before it noted the server.
        if let Err(error) = moved
            && error != NotHandedOver::Store(StoreError::HandedOver)
        {
            return Err(error.to_string());
        }
        self.context["server"] = json!(server);
        self.save()
    }

    // Written beside and renamed, so that a crash never leaves half a file: it holds the only
    // copy of the keys.
    fn save(&self) -> Result<(), String> {
        let path = self.directory.join("context.json");
        let new = self.directory.join("context.json.new");
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = options.open(&new).and_then(|mut file| {
            file.write_all(canonical_json(&self.context).as_bytes())?;
            file.sync_all()?;
            std::fs::rename(&new, &path)
        });
        written.map_err(|error| format!("{}: {error}", path.display()))
    }

    fn text(&self, member: &str) -> Result<&str, String> {
        let found = self.context[member].as_str();
        found.ok_or_else(|| format!("this home has no {member}"))
    }

    fn id(&self, member: &str) -> Result<Id, String> {
        let text = self.text(member)?;
        text.parse()
            .map_err(|_| format!("the {member} of this home is no ID"))
    }

    pub(crate) fn tenant(&self) -> Result<Id, String> {
        self.id("tenant")
    }

    pub(crate) fn device(&self) -> Result<Id, String> {
        self.id("device")
    }

    fn ssh_key(&self) -> Result<PathBuf, String> {
        Ok(PathBuf::from(self.text("ssh-key")?))
    }

    fn file(&self) -> PathBuf {
        self.directory.join("tenant.hone")
    }

    pub(crate) fn history(&self) -> Result<History, String> {
        let Some(server) = self.context["server"].as_str() else {
            let store = Local::open(&self.file()).map_err(|error| error.to_string())?;
            return Ok(History::Here(Arc::new(store)));
        };
        let secret = self.text("device-key")?.to_owned();
        keys::public(&secret)?;
        let access = Access {
            server: server.to_owned(),
            tenant: self.tenant()?,
            device: self.device()?,
            sign: Arc::new(move |message| {
                keys::sign(&secret, message).expect("the key was readable before")
            }),
        };
        let store = Remote::open(&self.file(), access).map_err(|error| error.to_string())?;
        Ok(History::OnServer(Arc::new(store)))
    }

    /// The request of this device to be certified.
    pub(crate) fn request(&self) -> Result<Event, String> {
        let payload = json!({
            "device": self.text("device")?,
            "account": self.text("account")?,
            "key": keys::public(self.text("device-key")?)?,
        });
        self.event(
            Scope::Tenant,
            "device.requested",
            &payload,
            Signed::ByAccount,
        )
    }

    pub(crate) fn event(
        &self,
        scope: Scope,
        event_type: &str,
        payload: &Value,
        signed: Signed,
    ) -> Result<Event, String> {
        let mut event = json!({
            "id": Id::generate().to_string(),
            "scope": scope.to_string(),
            "type": event_type,
            "account": self.text("account")?,
            "device": self.text("device")?,
            "payload": payload,
        });
        let message = canonical_json(&event).into_bytes();
        let by = |member: &str| -> Result<Value, String> {
            let value = keys::sign(self.text(member)?, &message)?;
            Ok(json!({ "algorithm": "ed25519", "value": value }))
        };
        let mut signatures = json!({ "device": by("device-key")? });
        if signed == Signed::ByAccountAndAuthority {
            signatures["authority"] = by("authority-key")?;
        }
        signatures["account"] = keys::ssh_sign(&self.ssh_key()?, &message)?;
        event["signatures"] = signatures;
        Event::from_value(event).map_err(|error| error.message)
    }

    /// Submits an event and says what became of it. An event that would be rejected is not
    /// submitted.
    pub(crate) fn write(&self, event: Event) -> Result<(), String> {
        let history = self.history()?;
        let mut node = history.judged()?;
        // The device of a request is unknown until then, and it reads nothing to judge by.
        let request = event.event_type() == "device.requested";
        if let (false, Verdict::Rejected { code, message }) = (request, node.judge(&event)) {
            return Err(format!("{code}: {message}"));
        }
        let batch = Batch {
            events: vec![event],
            condition: None,
        };
        let Some(position) = settle(history.store().as_ref(), &batch)? else {
            println!("waiting for the server");
            return Ok(());
        };
        node.advance().map_err(|error| error.to_string())?;
        match node.verdict(position) {
            Some(verdict) => println!("position {position}, {verdict}"),
            None => println!("position {position}"),
        }
        Ok(())
    }
}

/// The position of a single event, or `None` where it still waits after a while.
fn settle(store: &dyn EventStore, batch: &Batch) -> Result<Option<Position>, String> {
    let deadline = Instant::now() + PATIENCE;
    let text = |error: StoreError| error.to_string();
    let id = batch.events[0].id();
    loop {
        let seen = store
            .wait(Revision::default(), Duration::ZERO)
            .map_err(text)?;
        let unsettled = store.unsettled().map_err(text)?;
        let own = unsettled
            .into_iter()
            .find(|unsettled| unsettled.batch == *batch);
        if let Some(refusal) = own.and_then(|own| own.refusal) {
            store.dismiss(id).map_err(text)?;
            return Err(format!("the server refused the event: {refusal:?}"));
        }
        match store.submit(batch).map_err(text)? {
            Outcome::Positioned(positions) => return Ok(positions.first().copied()),
            Outcome::Refused(refusal) => return Err(format!("the event is refused: {refusal:?}")),
            Outcome::Waiting => {}
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        store.wait(seen, left.min(PATIENCE / 50)).map_err(text)?;
    }
}
