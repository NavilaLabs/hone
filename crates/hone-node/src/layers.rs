use std::collections::{BTreeMap, BTreeSet};

use hone_protocol::Id;
use serde_json::{Map, Value, json};

/// The rights of `spec/tenancy.md`, rule 24, in its order.
pub(crate) const RIGHTS: [&str; 34] = [
    "account.create",
    "account.manage",
    "layer.read",
    "layer.create",
    "layer.configure",
    "layer.manage-members",
    "plugin.approve",
    "exception.grant",
    "project.create",
    "project.read",
    "project-key.claim",
    "ticket.create",
    "ticket.edit",
    "ticket.move",
    "ticket.extend",
    "ticket.switch-profile",
    "ticket.update-configuration",
    "time.record",
    "step.complete",
    "step.skip",
    "variant.approve",
    "document.create",
    "document.edit",
    "document.approve",
    "comment.write",
    "question.ask",
    "question.move",
    "page.copy",
    "session.write",
    "change.record",
    "code.approve",
    "check.record",
    "scope.delete",
    "checkpoint.provide",
];

/// The rights that count only on the top layer.
pub(crate) const TENANT_RIGHTS: [&str; 4] = [
    "account.create",
    "account.manage",
    "project-key.claim",
    "checkpoint.provide",
];

/// The role every member of a layer holds, and the one every account of the tenant holds.
pub(crate) const MEMBER: &str = "member";
pub(crate) const ACCOUNT: &str = "account";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Tenant,
    Layer,
    Project,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Tenant => "tenant",
            Self::Layer => "layer",
            Self::Project => "project",
        }
    }
}

/// Whom a role is assigned to. Accounts sort before groups, as in the state.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Holder {
    Account(Id),
    Group(String),
}

/// What the events of one layer or project wrote.
#[derive(Debug, Clone)]
pub(crate) struct Layer {
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) key: Option<String>,
    pub(crate) parent: Option<Id>,
    pub(crate) leaving: Option<Id>,
    pub(crate) arrivals: Vec<Id>,
    pub(crate) deleted: bool,
    pub(crate) configuration: Value,
    pub(crate) members: BTreeSet<Id>,
    pub(crate) groups: BTreeMap<String, Vec<Id>>,
    pub(crate) roles: BTreeMap<String, Vec<String>>,
    pub(crate) restrictions: BTreeMap<String, Vec<String>>,
    pub(crate) assignments: BTreeSet<(String, Holder)>,
}

impl Layer {
    pub(crate) fn new(kind: Kind, name: &str, parent: Option<Id>) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            key: None,
            parent,
            leaving: None,
            arrivals: Vec::new(),
            deleted: false,
            configuration: json!({}),
            members: BTreeSet::new(),
            groups: BTreeMap::new(),
            roles: BTreeMap::new(),
            restrictions: BTreeMap::new(),
            assignments: BTreeSet::new(),
        }
    }

    /// Everything but the place, the kind, and the key is gone.
    pub(crate) fn delete(&mut self) {
        *self = Self {
            key: self.key.take(),
            deleted: true,
            ..Self::new(self.kind, "", self.parent)
        };
    }

    /// The state as `schemas/state/layer.schema.json` describes it, without the members only the
    /// top layer has.
    pub(crate) fn state(&self, id: Id) -> Map<String, Value> {
        let mut state = Map::new();
        let mut set = |member: &str, value: Value| state.insert(member.to_owned(), value);
        set("layer", json!(id.to_string()));
        set("kind", json!(self.kind.name()));
        if let Some(key) = &self.key {
            set("key", json!(key));
        }
        if let Some(parent) = self.parent {
            set("parent", json!(parent.to_string()));
        }
        if self.deleted {
            set("deleted", json!(true));
            return state;
        }
        set("name", json!(self.name));
        if let Some(leaving) = self.leaving {
            set("leaving", json!(leaving.to_string()));
        }
        if !self.arrivals.is_empty() {
            set("arrivals", texts(&self.arrivals));
        }
        set("configuration", self.configuration.clone());
        set("members", texts(&self.members));
        let groups: Map<String, Value> = self
            .groups
            .iter()
            .map(|(name, accounts)| (name.clone(), texts(accounts)))
            .collect();
        set("groups", Value::Object(groups));
        set("roles", json!(self.roles));
        set("restrictions", json!(self.restrictions));
        let assignments = self.assignments.iter().map(|(role, holder)| match holder {
            Holder::Account(account) => json!({ "role": role, "account": account.to_string() }),
            Holder::Group(group) => json!({ "role": role, "group": group }),
        });
        set("assignments", assignments.collect());
        state
    }
}

fn texts<'a>(ids: impl IntoIterator<Item = &'a Id>) -> Value {
    ids.into_iter().map(ToString::to_string).collect()
}
