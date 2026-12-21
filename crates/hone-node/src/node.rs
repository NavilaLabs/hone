use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use hone_protocol::{Event, Id, Scope};
use hone_store::{Effect, EventStore, Position, Record, Revision, Selected, Selection, StoreError};
use serde_json::{Map, Value, json};

use crate::judge::{PROTOCOL, judge};
use crate::tenant::Tenant;
use crate::verdict::Verdict;

const PAGE: usize = 500;
const ACCEPTED: &str = "accepted";
const UNDECIDED: &str = "undecided";

/// How much of the history a store holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Every scope: what is not in the store does not exist.
    Whole,
    /// The scopes one account may read.
    Partial,
}

/// A device that acts for an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// The account.
    pub account: Id,
    /// The device's public key.
    pub key: String,
    /// Whether the device may write. Without a certificate it can only wait for one.
    pub certified: bool,
}

/// The judged history of one tenant.
pub struct Node {
    store: Arc<dyn EventStore>,
    view: View,
    seen: Revision,
    through: Position,
    tenant: Tenant,
    verdicts: BTreeMap<Position, Verdict>,
}

impl Node {
    /// A node over a store that has judged nothing yet.
    #[must_use]
    pub fn new(store: Arc<dyn EventStore>, view: View) -> Self {
        Self {
            store,
            view,
            seen: Revision::default(),
            through: 0,
            tenant: Tenant::default(),
            verdicts: BTreeMap::new(),
        }
    }

    /// Judges every event the store holds and applies what follows from them to the store.
    ///
    /// # Errors
    ///
    /// Fails when the store cannot be used. What was judged before stays judged.
    pub fn advance(&mut self) -> Result<(), StoreError> {
        let revision = self.store.wait(Revision::default(), Duration::ZERO)?;
        if !revision.continues(self.seen) {
            *self = Self::new(Arc::clone(&self.store), self.view);
        }
        self.seen = revision;
        loop {
            let page = self.store.read(&Selection::All, self.through, PAGE)?;
            for record in &page.records {
                self.take(record)?;
                self.through = record.position;
            }
            if page.records.len() < PAGE {
                self.through = page.through;
                return Ok(());
            }
        }
    }

    fn take(&mut self, record: &Record) -> Result<(), StoreError> {
        if let Some(remains) = &record.remains {
            self.restore(remains);
        }
        let Some(event) = &record.event else {
            self.verdicts
                .entry(record.position)
                .or_insert_with(|| Verdict::Undecided {
                    reason: "the event is erased".into(),
                });
            return Ok(());
        };
        let verdict = judge(&self.tenant, self.view, event);
        let accepted = verdict == Verdict::Accepted;
        self.verdicts.insert(record.position, verdict);
        if self.tenant.is_deleted(record.scope) {
            return self.erase(&[record.scope], record);
        }
        if !accepted {
            return Ok(());
        }
        self.tenant.apply(event);
        let deleted = (event.event_type() == "scope.deleted")
            .then(|| event.payload()["scope"].as_str()?.parse::<Scope>().ok())
            .flatten();
        if let Some(scope @ Scope::Project(project)) = deleted {
            self.keep_key(project, record.remains.as_ref());
            self.erase(&[Scope::Layer(project), scope], record)?;
        }
        Ok(())
    }

    /// Takes back the verdicts of erased events, which cannot be judged again.
    fn restore(&mut self, remains: &Value) {
        for (position, verdict) in remains["verdicts"].as_object().into_iter().flatten() {
            let (Ok(position), Some(code)) = (position.parse(), verdict.as_str()) else {
                continue;
            };
            let verdict = match code {
                ACCEPTED => Verdict::Accepted,
                UNDECIDED => Verdict::Undecided {
                    reason: "the event was erased before it could be judged".into(),
                },
                code => Verdict::Rejected {
                    code: code.to_owned(),
                    message: "the event is erased".into(),
                },
            };
            self.verdicts.insert(position, verdict);
        }
    }

    /// The key of a deleted project, whose events are erased when the history is judged again.
    fn keep_key(&mut self, project: Id, remains: Option<&Value>) {
        let key = remains.and_then(|remains| remains["key"].as_str());
        if let (Some(key), Some(layer)) = (key, self.tenant.layers.get_mut(&project)) {
            layer.key = Some(key.to_owned());
        }
    }

    /// Erases scopes up to the event that demands it, leaving what [`Node::take`] needs later.
    fn erase(&self, scopes: &[Scope], cause: &Record) -> Result<(), StoreError> {
        let at = cause.position;
        let remains = match &cause.remains {
            Some(remains) => remains.clone(),
            None => self.remains(scopes, at)?,
        };
        for scope in scopes {
            self.store.apply(&Effect::Erase {
                scope: *scope,
                at,
                remains: remains.clone(),
            })?;
        }
        Ok(())
    }

    fn remains(&self, scopes: &[Scope], at: Position) -> Result<Value, StoreError> {
        let within = scopes.iter().copied().map(Selected::Within).collect();
        let page = self.store.read(&Selection::Of(within), 0, usize::MAX)?;
        let mut verdicts = Map::new();
        for record in page
            .records
            .iter()
            .take_while(|record| record.position <= at)
        {
            let verdict = match self.verdicts.get(&record.position) {
                Some(Verdict::Accepted) => ACCEPTED,
                Some(Verdict::Rejected { code, .. }) => code,
                Some(Verdict::Undecided { .. }) | None => UNDECIDED,
            };
            verdicts.insert(record.position.to_string(), json!(verdict));
        }
        let mut remains = json!({ "verdicts": verdicts });
        let key = scopes
            .iter()
            .find_map(Scope::project)
            .and_then(|project| self.tenant.layers.get(&project)?.key.clone());
        if let Some(key) = key {
            remains["key"] = json!(key);
        }
        Ok(remains)
    }

    /// The position up to which the history is judged.
    #[must_use]
    pub fn through(&self) -> Position {
        self.through
    }

    /// The revision of the store when the node last read it.
    #[must_use]
    pub fn seen(&self) -> Revision {
        self.seen
    }

    /// The verdict on the event at a position, or `None` where this node holds none.
    #[must_use]
    pub fn verdict(&self, position: Position) -> Option<&Verdict> {
        self.verdicts.get(&position)
    }

    /// The version of the protocol the history follows, where this node does not implement it
    /// and therefore judges nothing more.
    #[must_use]
    pub fn stopped_at(&self) -> Option<u64> {
        let version = self.tenant.protocol;
        (self.tenant.top.is_some() && version != PROTOCOL).then_some(version)
    }

    /// The tenant's ID, which is that of its top layer.
    #[must_use]
    pub fn tenant(&self) -> Option<Id> {
        self.tenant.top
    }

    /// The accounts of the tenant.
    pub fn accounts(&self) -> impl Iterator<Item = Id> {
        self.tenant.accounts.keys().copied()
    }

    /// The state of an account (`schemas/state/account.schema.json`).
    #[must_use]
    pub fn account(&self, account: Id) -> Option<Value> {
        self.tenant.account_state(account)
    }

    /// The layers and projects of the tree, without the personal layers.
    pub fn layers(&self) -> impl Iterator<Item = Id> {
        self.tenant.layers.keys().copied()
    }

    /// The state of a layer, project, or personal layer (`schemas/state/layer.schema.json`).
    #[must_use]
    pub fn layer(&self, layer: Id) -> Option<Value> {
        self.tenant.layer_state(layer)
    }

    /// Whether an account holds a right on a layer or project.
    #[must_use]
    pub fn holds(&self, account: Id, right: &str, layer: Id) -> bool {
        self.tenant
            .path(layer)
            .is_some_and(|path| self.tenant.holds(account, right, &path))
    }

    /// The scopes an account may read.
    #[must_use]
    pub fn readable(&self, account: Id) -> Selection {
        self.tenant.readable(account)
    }

    /// A device that was requested, unless it is revoked or its account deactivated.
    #[must_use]
    pub fn device(&self, device: Id) -> Option<Device> {
        let device = self.tenant.devices.get(&device)?;
        let active = self.tenant.accounts.get(&device.account)?.active;
        (active && !device.revoked).then(|| Device {
            account: device.account,
            key: device.key.clone(),
            certified: device.certified,
        })
    }

    /// The verdict an event would get at the next position.
    #[must_use]
    pub fn judge(&self, event: &Event) -> Verdict {
        judge(&self.tenant, self.view, event)
    }
}
