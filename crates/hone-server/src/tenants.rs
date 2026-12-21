use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use hone_node::{Device, Node, Verdict, View};
use hone_protocol::{Event, Hash, Id, Scope};
use hone_store::{
    Batch, Condition, EventStore, Local, Outcome, Page, Position, Refusal, Selected, Selection,
    StoreError,
};
use tokio::sync::watch;

/// The most events a page holds. An event may be large, and a page is built in memory.
const PAGE: usize = 100;

/// The tenants of a directory, opened when they are first asked for.
pub(crate) struct Tenants {
    data: PathBuf,
    open: Mutex<HashMap<Id, Arc<Tenant>>>,
}

/// One tenant: its history and the node that judges it.
pub(crate) struct Tenant {
    store: Arc<Local>,
    /// Empty while a call uses the node, and after one that failed. The next call then judges the
    /// history again.
    node: Mutex<Option<Node>>,
    judged: watch::Sender<Position>,
}

/// What a device reads.
pub(crate) struct Reading {
    pub(crate) page: Page,
    /// Every scope the device may read now.
    pub(crate) readable: Selection,
}

impl Tenants {
    pub(crate) fn new(data: PathBuf) -> Self {
        Self {
            data,
            open: Mutex::default(),
        }
    }

    /// A tenant this server has.
    pub(crate) fn find(&self, tenant: Id) -> Result<Option<Arc<Tenant>>, StoreError> {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = open.get(&tenant) {
            return Ok(Some(Arc::clone(found)));
        }
        let path = self.path(tenant);
        if !path.exists() {
            return Ok(None);
        }
        let found = Arc::new(Tenant::new(Local::open(&path)?));
        open.insert(tenant, Arc::clone(&found));
        Ok(Some(found))
    }

    pub(crate) fn path(&self, tenant: Id) -> PathBuf {
        self.data.join(format!("{tenant}.hone"))
    }
}

impl Tenant {
    fn new(store: Local) -> Self {
        Self {
            store: Arc::new(store),
            node: Mutex::new(None),
            judged: watch::channel(0).0,
        }
    }

    /// Changes whenever more of the history is judged.
    pub(crate) fn judged(&self) -> watch::Receiver<Position> {
        self.judged.subscribe()
    }

    pub(crate) fn store(&self) -> &Local {
        &self.store
    }

    /// Calls `work` with a node that judged the whole history. Calls take turns.
    fn with<T>(
        &self,
        work: impl FnOnce(&mut Node) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut slot = self.node.lock().unwrap_or_else(PoisonError::into_inner);
        let mut node = slot
            .take()
            .unwrap_or_else(|| Node::new(Arc::clone(&self.store) as Arc<_>, View::Whole));
        node.advance()?;
        let result = work(&mut node)?;
        self.judged.send_replace(node.through());
        *slot = Some(node);
        Ok(result)
    }

    /// A device that may log in.
    pub(crate) fn device(&self, device: Id) -> Result<Option<Device>, StoreError> {
        self.with(|node| Ok(node.device(device)))
    }

    /// Takes the request of a device that cannot log in yet. It must be valid, because anybody
    /// can send one.
    pub(crate) fn request(&self, event: Event) -> Result<Result<Outcome, Verdict>, StoreError> {
        self.with(|node| {
            let batch = Batch {
                events: vec![event],
                condition: None,
            };
            let event = &batch.events[0];
            let verdict = node.judge(event);
            // A device may ask again after a lost answer. Its signatures are verified before this
            // code, so a stranger cannot make the server search.
            let repeated =
                matches!(&verdict, Verdict::Rejected { code, .. } if code == "device-taken")
                    && self.holds(event)?;
            if verdict != Verdict::Accepted && !repeated {
                return Ok(Err(verdict));
            }
            let outcome = self.store.submit(&batch)?;
            node.advance()?;
            Ok(Ok(outcome))
        })
    }

    /// Whether exactly this event has a position.
    fn holds(&self, event: &Event) -> Result<bool, StoreError> {
        let selection = Selection::Of(vec![Selected::Only(Scope::Tenant)]);
        let page = self.store.read(&selection, 0, usize::MAX)?;
        Ok(page
            .records
            .iter()
            .any(|record| record.event.as_ref() == Some(event)))
    }

    /// Gives the events of a certified device positions, or refuses them. `None` where the device
    /// may not write any more.
    pub(crate) fn submit(
        &self,
        device: Id,
        mut batch: Batch,
    ) -> Result<Option<Outcome>, StoreError> {
        self.with(|node| {
            let Some(writer) = node.device(device).filter(|writer| writer.certified) else {
                return Ok(None);
            };
            let readable = node.readable(writer.account);
            let mut created = BTreeSet::new();
            for event in &batch.events {
                let own = event.device() == device && event.account() == writer.account;
                if !own || !may_write(node, &readable, &created, event) {
                    return Ok(Some(Outcome::Refused(Refusal::NotAllowed(event.id()))));
                }
                // One created before may lie where the account reads no more.
                if matches!(event.event_type(), "layer.created" | "project.created")
                    && node.layer(event.id()).is_none()
                {
                    created.insert(event.id());
                }
            }
            if let Some(condition) = &mut batch.condition
                && !narrow(condition, &readable)
            {
                return Ok(Some(Outcome::Refused(Refusal::ConditionFailed)));
            }
            let outcome = self.store.submit(&batch)?;
            node.advance()?;
            Ok(Some(outcome))
        })
    }

    /// Whether the history has a record with this hash at a position.
    pub(crate) fn continues(&self, position: Position, hash: Hash) -> Result<bool, StoreError> {
        let Some(before) = position.checked_sub(1) else {
            return Ok(false);
        };
        let page = self.store.read(&Selection::All, before, 1)?;
        Ok(page
            .records
            .first()
            .is_some_and(|record| record.hash == hash))
    }

    /// Reads scopes for a device, all it may read or some of them. `None` where the device may not
    /// read what it asks for.
    pub(crate) fn read(
        &self,
        device: Id,
        scopes: &Selection,
        after: Position,
        limit: usize,
    ) -> Result<Option<Reading>, StoreError> {
        self.with(|node| {
            let Some(reader) = node.device(device) else {
                return Ok(None);
            };
            let readable = if reader.certified {
                node.readable(reader.account)
            } else {
                Selection::Of(vec![Selected::Only(Scope::Tenant)])
            };
            let Some(chosen) = chosen(scopes, &readable) else {
                return Ok(None);
            };
            let page = self.store.read(&chosen, after, limit.clamp(1, PAGE))?;
            Ok(Some(Reading { page, readable }))
        })
    }
}

/// Whether the store takes the event from its writer. What the writer cannot read it cannot
/// judge, and nobody writes in the personal layer of another. Everything else is decided at the
/// position.
fn may_write(node: &Node, readable: &Selection, created: &BTreeSet<Id>, event: &Event) -> bool {
    let scope = event.scope();
    let object = match scope {
        Scope::Tenant => return true,
        Scope::Layer(layer) => layer,
        Scope::Project(project) | Scope::Part { project, .. } => project,
    };
    if node.account(object).is_some() && object != event.account() {
        return false;
    }
    created.contains(&object) || covers(readable, Selected::Only(scope))
}

/// Limits a condition to what its writer may read, so that it tells nothing about the rest.
/// Returns whether it names nothing else.
fn narrow(condition: &mut Condition, readable: &Selection) -> bool {
    let chosen = chosen(&condition.unchanged, readable);
    let allowed = chosen.is_some();
    if let Some(chosen) = chosen {
        condition.unchanged = chosen;
    }
    allowed
}

/// The scopes asked for, or `None` where one of them is not readable.
fn chosen(asked: &Selection, readable: &Selection) -> Option<Selection> {
    match asked {
        Selection::All => Some(readable.clone()),
        Selection::Of(entries) => entries
            .iter()
            .all(|entry| covers(readable, *entry))
            .then(|| asked.clone()),
    }
}

fn covers(readable: &Selection, asked: Selected) -> bool {
    let Selection::Of(entries) = readable else {
        return true;
    };
    entries.iter().any(|entry| match (entry, asked) {
        (Selected::Within(whole), Selected::Only(scope) | Selected::Within(scope)) => {
            whole.contains(&scope)
        }
        (Selected::Only(one), Selected::Only(scope)) => *one == scope,
        (Selected::Only(_), Selected::Within(_)) => false,
    })
}
