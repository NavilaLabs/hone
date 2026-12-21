use std::collections::{BTreeMap, BTreeSet};

use hone_protocol::{Event, Id, Scope};
use hone_store::{Selected, Selection};
use serde_json::{Map, Value, json};

use crate::layers::{ACCOUNT, Holder, Kind, Layer, MEMBER, RIGHTS, TENANT_RIGHTS};

/// The state of a tenant's accounts, devices, and layers at a position.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tenant {
    /// The top layer, once the tenant is created.
    pub(crate) top: Option<Id>,
    /// The account `tenant.created` names.
    pub(crate) creator: Option<Id>,
    pub(crate) protocol: u64,
    pub(crate) authority: String,
    pub(crate) accounts: BTreeMap<Id, Account>,
    pub(crate) devices: BTreeMap<Id, Device>,
    pub(crate) layers: BTreeMap<Id, Layer>,
    pub(crate) project_keys: BTreeMap<String, Id>,
}

#[derive(Debug, Clone)]
pub(crate) struct Account {
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) active: bool,
    pub(crate) keys: Vec<String>,
    /// The configuration of the personal layer.
    pub(crate) configuration: Value,
}

#[derive(Debug, Clone)]
pub(crate) struct Device {
    pub(crate) account: Id,
    pub(crate) key: String,
    pub(crate) name: Option<String>,
    pub(crate) certified: bool,
    pub(crate) revoked: bool,
}

/// The text of a member that the schema of the payload requires.
pub(crate) fn text<'a>(payload: &'a Value, member: &str) -> &'a str {
    payload[member].as_str().unwrap_or_default()
}

/// The ID in a member that the schema of the payload requires.
pub(crate) fn id(payload: &Value, member: &str) -> Id {
    text(payload, member)
        .parse()
        .expect("the schema of the payload requires an ID")
}

pub(crate) fn list(payload: &Value, member: &str) -> Vec<String> {
    let entries = payload[member].as_array().into_iter().flatten();
    entries
        .filter_map(|entry| entry.as_str().map(str::to_owned))
        .collect()
}

pub(crate) fn ids(payload: &Value, member: &str) -> Vec<Id> {
    list(payload, member)
        .iter()
        .filter_map(|text| text.parse().ok())
        .collect()
}

pub(crate) fn holder(payload: &Value) -> Holder {
    match payload["group"].as_str() {
        Some(group) => Holder::Group(group.to_owned()),
        None => Holder::Account(id(payload, "account")),
    }
}

impl Account {
    fn new(kind: &str, name: &str, keys: Vec<String>) -> Self {
        Self {
            kind: kind.to_owned(),
            name: name.to_owned(),
            active: true,
            keys,
            configuration: json!({}),
        }
    }
}

impl Tenant {
    /// The layers from a layer up to the top layer, both included, or `None` where a layer on the
    /// way is unknown.
    pub(crate) fn path(&self, layer: Id) -> Option<Vec<Id>> {
        let mut path = vec![layer];
        let mut current = self.layers.get(&layer)?;
        while let Some(parent) = current.parent {
            if path.contains(&parent) {
                return None;
            }
            path.push(parent);
            current = self.layers.get(&parent)?;
        }
        (path.last() == self.top.as_ref()).then_some(path)
    }

    fn layers_of<'a>(&'a self, path: &'a [Id]) -> impl DoubleEndedIterator<Item = &'a Layer> {
        path.iter().filter_map(|layer| self.layers.get(layer))
    }

    pub(crate) fn is_member(&self, account: Id, path: &[Id]) -> bool {
        self.layers_of(path)
            .any(|layer| layer.members.contains(&account))
    }

    /// Whether a layer of the path defines the role.
    pub(crate) fn defines_role(&self, path: &[Id], role: &str) -> bool {
        self.layers_of(path)
            .any(|layer| layer.roles.contains_key(role))
    }

    pub(crate) fn defines_group(&self, path: &[Id], group: &str) -> bool {
        self.layers_of(path)
            .any(|layer| layer.groups.contains_key(group))
    }

    /// Whether an account holds a right on the layer the path leads up from.
    pub(crate) fn holds(&self, account: Id, right: &str, path: &[Id]) -> bool {
        if TENANT_RIGHTS.contains(&right) && path.len() > 1 {
            return false;
        }
        let on_top = path.len() == 1 && self.accounts.contains_key(&account);
        if on_top && self.role_gives(ACCOUNT, right, path) {
            return true;
        }
        if !self.is_member(account, path) {
            return false;
        }
        self.role_gives(MEMBER, right, path)
            || self
                .layers_of(path)
                .flat_map(|layer| &layer.assignments)
                .filter(|(_, holder)| match holder {
                    Holder::Account(holder) => *holder == account,
                    Holder::Group(group) => self.in_group(account, group, path),
                })
                .any(|(role, _)| self.role_gives(role, right, path))
    }

    /// The definition nearest to the top layer counts: a lower one cannot replace it.
    fn in_group(&self, account: Id, group: &str, path: &[Id]) -> bool {
        self.layers_of(path)
            .rev()
            .find_map(|layer| layer.groups.get(group))
            .is_some_and(|accounts| accounts.contains(&account))
    }

    /// Whether a role includes a right after the restrictions from its definition down.
    fn role_gives(&self, role: &str, right: &str, path: &[Id]) -> bool {
        let mut downwards = self
            .layers_of(path)
            .rev()
            .skip_while(|layer| !layer.roles.contains_key(role));
        let Some(definition) = downwards.next() else {
            return false;
        };
        let lists = |rights: &Vec<String>| rights.iter().any(|listed| listed == right);
        definition.roles.get(role).is_some_and(lists)
            && !downwards.any(|layer| layer.restrictions.get(role).is_some_and(lists))
    }

    /// Whether an account that can still sign manages the members of the top layer.
    pub(crate) fn is_managed(&self) -> bool {
        self.top.is_some_and(|top| {
            self.accounts.iter().any(|(id, account)| {
                account.active
                    && !account.keys.is_empty()
                    && self.holds(*id, "layer.manage-members", &[top])
            })
        })
    }

    /// The account a key is registered to and not revoked for.
    pub(crate) fn owner_of_key(&self, key: &str) -> Option<Id> {
        self.accounts
            .iter()
            .find(|(_, account)| account.keys.iter().any(|known| known == key))
            .map(|(id, _)| *id)
    }

    /// Whether a `layer.arrived` in the scope of `target` completes the move of a layer.
    pub(crate) fn completes(&self, target: Id, payload: &Value) -> bool {
        self.layers.get(&id(payload, "layer")).is_some_and(|layer| {
            !layer.deleted
                && layer.leaving == Some(target)
                && layer.parent == Some(id(payload, "from"))
                && layer.kind.is(text(payload, "kind"))
        })
    }

    /// Whether the scope lies in a deleted project.
    pub(crate) fn is_deleted(&self, scope: Scope) -> bool {
        let layer = match scope {
            Scope::Layer(layer) => Some(layer),
            other => other.project(),
        };
        layer
            .and_then(|layer| self.layers.get(&layer))
            .is_some_and(|layer| layer.deleted)
    }

    /// The scopes an account may read.
    pub(crate) fn readable(&self, account: Id) -> Selection {
        let mut scopes = BTreeSet::from([Scope::Tenant]);
        let mut projects = Vec::new();
        scopes.extend(self.top.map(Scope::Layer));
        scopes.extend(self.accounts.keys().copied().map(Scope::Layer));
        for (id, layer) in &self.layers {
            let Some(path) = self.path(*id) else { continue };
            if layer.deleted || !self.is_member(account, &path) {
                continue;
            }
            if layer.kind == Kind::Project && self.holds(account, "project.read", &path) {
                projects.push(Selected::Within(Scope::Project(*id)));
            }
            scopes.extend(path.into_iter().map(Scope::Layer));
        }
        let scopes = scopes.into_iter().map(Selected::Only);
        Selection::Of(scopes.chain(projects).collect())
    }

    /// Takes over an accepted event.
    pub(crate) fn apply(&mut self, event: &Event) {
        let payload = event.payload();
        match event.scope() {
            Scope::Tenant => self.apply_to_tenant(event, payload),
            Scope::Layer(layer) => self.apply_to_layer(event, layer, payload),
            Scope::Project(_) | Scope::Part { .. } => {}
        }
    }

    fn apply_to_tenant(&mut self, event: &Event, payload: &Value) {
        match event.event_type() {
            "tenant.created" => self.create(event.id(), payload),
            "account.created" => {
                let created = Account::new(
                    text(payload, "kind"),
                    text(payload, "name"),
                    list(payload, "keys"),
                );
                self.accounts.insert(event.id(), created);
            }
            "account.renamed" => {
                if let Some(account) = self.accounts.get_mut(&id(payload, "account")) {
                    text(payload, "name").clone_into(&mut account.name);
                }
            }
            "account.deactivated" | "account.reactivated" => {
                if let Some(account) = self.accounts.get_mut(&id(payload, "account")) {
                    account.active = event.event_type() == "account.reactivated";
                }
            }
            "key.registered" => {
                let key = text(payload, "key").to_owned();
                if let Some(account) = self.accounts.get_mut(&id(payload, "account"))
                    && !account.keys.contains(&key)
                {
                    account.keys.push(key);
                }
            }
            "key.revoked" => {
                if let Some(account) = self.accounts.get_mut(&id(payload, "account")) {
                    account.keys.retain(|key| key != text(payload, "key"));
                }
            }
            "device.requested" => {
                self.devices
                    .insert(id(payload, "device"), requested(payload));
            }
            "device.certified" | "device.revoked" => {
                if let Some(device) = self.devices.get_mut(&id(payload, "device")) {
                    match event.event_type() {
                        "device.certified" => device.certified = true,
                        _ => device.revoked = true,
                    }
                }
            }
            "authority.changed" => text(payload, "key").clone_into(&mut self.authority),
            "protocol.changed" => self.protocol = payload["protocol"].as_u64().unwrap_or_default(),
            "project-key.claimed" => {
                self.project_keys
                    .insert(text(payload, "key").to_owned(), id(payload, "project"));
            }
            _ => {}
        }
    }

    fn create(&mut self, tenant: Id, payload: &Value) {
        let account = &payload["account"];
        let creator = id(account, "account");
        self.top = Some(tenant);
        self.creator = Some(creator);
        self.protocol = payload["protocol"].as_u64().unwrap_or_default();
        text(payload, "authority").clone_into(&mut self.authority);
        self.accounts.insert(
            creator,
            Account::new(
                text(account, "kind"),
                text(account, "name"),
                list(account, "keys"),
            ),
        );
        let device = &payload["device"];
        self.devices.insert(
            id(device, "device"),
            Device {
                account: creator,
                certified: true,
                ..requested(&json!({
                    "account": creator.to_string(),
                    "key": device["key"],
                    "name": device["name"],
                }))
            },
        );
        let mut top = Layer::new(Kind::Tenant, text(payload, "name"), None);
        top.members.insert(creator);
        top.roles
            .insert("owner".into(), RIGHTS.map(str::to_owned).to_vec());
        top.assignments
            .insert(("owner".into(), Holder::Account(creator)));
        self.layers.insert(tenant, top);
    }

    fn apply_to_layer(&mut self, event: &Event, scope: Id, payload: &Value) {
        let name = || text(payload, "name");
        match event.event_type() {
            "layer.created" | "project.created" => {
                let kind = match event.event_type() {
                    "layer.created" => Kind::Layer,
                    _ => Kind::Project,
                };
                self.layers
                    .insert(event.id(), Layer::new(kind, name(), Some(scope)));
                return;
            }
            "layer.moved" => {
                if let Some(layer) = self.layers.get_mut(&id(payload, "layer")) {
                    layer.leaving = Some(id(payload, "parent"));
                }
                return;
            }
            "layer.arrived" => {
                let completes = self.completes(scope, payload);
                if let Some(layer) = self.layers.get_mut(&id(payload, "layer")) {
                    if completes {
                        layer.parent = Some(scope);
                        layer.leaving = None;
                        layer.arrivals.clear();
                    } else {
                        layer.arrivals.push(scope);
                    }
                }
                return;
            }
            "scope.deleted" => {
                let deleted = text(payload, "scope").parse::<Scope>();
                if let Ok(Scope::Project(project)) = deleted
                    && let Some(layer) = self.layers.get_mut(&project)
                {
                    layer.delete();
                }
                return;
            }
            "layer.configured" => {
                let configuration = payload["configuration"].clone();
                if let Some(layer) = self.layers.get_mut(&scope) {
                    layer.configuration = configuration;
                } else if let Some(account) = self.accounts.get_mut(&scope) {
                    account.configuration = configuration;
                }
                return;
            }
            _ => {}
        }
        if let Some(layer) = self.layers.get_mut(&scope) {
            apply_within(layer, event.event_type(), payload);
        }
    }

    /// The state of an account as `schemas/state/account.schema.json` describes it.
    pub(crate) fn account_state(&self, account: Id) -> Option<Value> {
        let state = self.accounts.get(&account)?;
        let devices: Map<String, Value> = self
            .devices
            .iter()
            .filter(|(_, device)| device.account == account && !device.revoked)
            .map(|(id, device)| {
                let mut state = json!({ "key": device.key, "certified": device.certified });
                if let Some(name) = &device.name {
                    state["name"] = json!(name);
                }
                (id.to_string(), state)
            })
            .collect();
        Some(json!({
            "account": account.to_string(),
            "kind": state.kind,
            "name": state.name,
            "active": state.active,
            "keys": state.keys,
            "devices": devices,
        }))
    }

    /// The state of a layer, project, or personal layer as `schemas/state/layer.schema.json`
    /// describes it.
    pub(crate) fn layer_state(&self, id: Id) -> Option<Value> {
        let Some(layer) = self.layers.get(&id) else {
            let account = self.accounts.get(&id)?;
            return Some(json!({
                "layer": id.to_string(),
                "kind": "personal",
                "configuration": account.configuration,
            }));
        };
        let mut state = layer.state(id);
        if self.top == Some(id) {
            let keys: Map<String, Value> = self
                .project_keys
                .iter()
                .map(|(key, project)| (key.clone(), json!(project.to_string())))
                .collect();
            state.insert("protocol".into(), json!(self.protocol));
            state.insert("authority".into(), json!(self.authority));
            state.insert("project-keys".into(), Value::Object(keys));
        }
        Some(Value::Object(state))
    }
}

impl Kind {
    pub(crate) fn is(self, name: &str) -> bool {
        matches!(
            (self, name),
            (Self::Layer, "layer") | (Self::Project, "project")
        )
    }
}

fn requested(payload: &Value) -> Device {
    Device {
        account: id(payload, "account"),
        key: text(payload, "key").to_owned(),
        name: payload["name"].as_str().map(str::to_owned),
        certified: false,
        revoked: false,
    }
}

fn apply_within(layer: &mut Layer, event_type: &str, payload: &Value) {
    let name = |member: &str| text(payload, member).to_owned();
    match event_type {
        "layer.renamed" | "project.renamed" => {
            if let Some(new) = payload["name"].as_str() {
                new.clone_into(&mut layer.name);
            }
            if let Some(key) = payload["key"].as_str() {
                layer.key = Some(key.to_owned());
            }
        }
        "member.added" => {
            layer.members.insert(id(payload, "account"));
        }
        "member.removed" => {
            layer.members.remove(&id(payload, "account"));
        }
        "group.set" => {
            layer.groups.insert(name("group"), ids(payload, "accounts"));
        }
        "group.removed" => {
            layer.groups.remove(text(payload, "group"));
        }
        "role.defined" => {
            layer.roles.insert(name("role"), list(payload, "rights"));
        }
        "role.removed" => {
            layer.roles.remove(text(payload, "role"));
        }
        "role.restricted" => {
            let rights = list(payload, "rights");
            if rights.is_empty() {
                layer.restrictions.remove(text(payload, "role"));
            } else {
                layer.restrictions.insert(name("role"), rights);
            }
        }
        "role.assigned" => {
            layer.assignments.insert((name("role"), holder(payload)));
        }
        "role.unassigned" => {
            layer.assignments.remove(&(name("role"), holder(payload)));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use hone_protocol::Event;
    use serde_json::Value;

    use super::Tenant;

    /// The cases of `schemas/tests/state/` about accounts and layers, with the verdicts given.
    #[test]
    fn the_state_follows_from_the_accepted_events() {
        let cases = [
            "accounts",
            "layers",
            "layer-moves",
            "project-deleted",
            "project-keys",
        ];
        for name in cases {
            let path = format!(
                "{}/../../schemas/tests/state/{name}.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let case: Value =
                serde_json::from_slice(&std::fs::read(path).expect("a case")).expect("JSON");
            let mut tenant = Tenant::default();
            for entry in case["events"].as_array().expect("events") {
                if entry["verdict"] == "accepted" {
                    tenant.apply(&Event::from_value(entry["event"].clone()).expect("an event"));
                }
            }
            for (id, expected) in case["accounts"].as_object().expect("accounts") {
                let state = tenant.account_state(id.parse().expect("ID"));
                assert_eq!(state.as_ref(), Some(expected), "{name}: account {id}");
            }
            for (id, expected) in case["layers"].as_object().expect("layers") {
                let state = tenant.layer_state(id.parse().expect("ID"));
                assert_eq!(state.as_ref(), Some(expected), "{name}: layer {id}");
            }
        }
    }
}
