use hone_protocol::{Event, Id, Scope};
use serde_json::Value;

use crate::layers::{ACCOUNT, Kind, Layer, MEMBER, TENANT_RIGHTS};
use crate::node::View;
use crate::signature::{check_key, verify_account, verify_device};
use crate::tenant::{Device, Tenant, holder, id, ids, list, text};
use crate::verdict::{Check, Verdict, reject, require, undecided};

/// The version of the protocol whose rules this module holds.
pub(crate) const PROTOCOL: u64 = 1;

const TENANT_TYPES: [&str; 13] = [
    "account.created",
    "account.deactivated",
    "account.reactivated",
    "account.renamed",
    "authority.changed",
    "device.certified",
    "device.requested",
    "device.revoked",
    "key.registered",
    "key.revoked",
    "project-key.claimed",
    "protocol.changed",
    "tenant.created",
];

const LAYER_TYPES: [&str; 18] = [
    "group.removed",
    "group.set",
    "layer.arrived",
    "layer.configured",
    "layer.created",
    "layer.moved",
    "layer.renamed",
    "member.added",
    "member.removed",
    "package.approved",
    "project.created",
    "project.renamed",
    "role.assigned",
    "role.defined",
    "role.removed",
    "role.restricted",
    "role.unassigned",
    "scope.deleted",
];

/// The types of [`TENANT_TYPES`] and [`LAYER_TYPES`] that are not of weight.
const WITHOUT_WEIGHT: [&str; 6] = [
    "account.renamed",
    "layer.created",
    "layer.renamed",
    "project-key.claimed",
    "project.created",
    "project.renamed",
];

fn is_extension(event: &Event) -> bool {
    event.event_type().starts_with("x-")
}

fn has_weight(event_type: &str) -> bool {
    (TENANT_TYPES.contains(&event_type) || LAYER_TYPES.contains(&event_type))
        && !WITHOUT_WEIGHT.contains(&event_type)
}

/// Judges an event at the position after the state of `tenant`, in the order of
/// `spec/history.md`, rule 12.
pub(crate) fn judge(tenant: &Tenant, view: View, event: &Event) -> Verdict {
    if tenant.top.is_some() && tenant.protocol != PROTOCOL {
        return Verdict::Undecided {
            reason: format!(
                "the history follows version {} of the protocol, this node version {PROTOCOL}",
                tenant.protocol
            ),
        };
    }
    let judged = Judge {
        tenant,
        view,
        event,
        payload: event.payload(),
    }
    .run();
    match judged {
        Ok(()) => Verdict::Accepted,
        Err(verdict) => verdict,
    }
}

/// Judges an event as the first one of a history. Only a valid `tenant.created` is accepted.
#[must_use]
pub fn judge_creation(event: &Event) -> Verdict {
    judge(&Tenant::default(), View::Whole, event)
}

struct Judge<'a> {
    tenant: &'a Tenant,
    view: View,
    event: &'a Event,
    payload: &'a Value,
}

/// What the scope of an event stands for.
enum Place<'a> {
    Tenant,
    Layer(Id, &'a Layer, Vec<Id>),
    Personal(Id),
    Project(Vec<Id>),
}

impl<'a> Judge<'a> {
    fn run(&self) -> Check {
        if let Err(invalid) = self.event.check() {
            return reject(invalid.code, invalid.message);
        }
        if self.tenant.creator == Some(self.event.id()) {
            return reject(
                "id-taken",
                "the account that created the tenant has this ID",
            );
        }
        if self.event.event_type() == "tenant.created" {
            return self.creation();
        }
        let place = self.place()?;
        self.writer()?;
        match place {
            Place::Tenant => self.in_tenant(),
            Place::Layer(id, layer, path) => self.in_layer(id, layer, &path),
            Place::Personal(account) => self.right_if(
                account == self.event.account(),
                "only its account writes in a personal layer",
            ),
            Place::Project(path) if is_extension(self.event) => self.extension(&path),
            Place::Project(_) => self.undecided_type(),
        }?;
        if self.event.event_type() == "layer.configured" {
            return self.undecided_type();
        }
        Ok(())
    }

    fn undecided_type(&self) -> Check {
        undecided(format!(
            "this version does not judge {} yet",
            self.event.event_type()
        ))
    }

    /// Something this node does not hold: it does not exist, unless the node reads only a part.
    fn missing<T>(&self, what: &str) -> Check<T> {
        match self.view {
            View::Whole => reject("object-unknown", format!("{what} does not exist")),
            View::Partial => undecided(format!("this node does not read where {what} is created")),
        }
    }

    /// The path of a layer, where this node can be sure of it. Whether a layer that is leaving
    /// has arrived stands in the scope of its new parent, which a partial view may not hold.
    fn known_path(&self, layer: Id) -> Check<Vec<Id>> {
        let path = self.tenant.path(layer).filter(|path| {
            self.view == View::Whole
                || path
                    .iter()
                    .all(|layer| self.tenant.layers[layer].leaving.is_none())
        });
        path.map_or_else(
            || undecided(format!("this node does not read the whole path of {layer}")),
            Ok,
        )
    }

    /// A layer that an event names. A partial view may not hold where it was created.
    fn named_layer(&self, layer: Id) -> Check<Option<&'a Layer>> {
        let known = self.tenant.layers.get(&layer);
        if known.is_none() && self.view == View::Partial {
            return undecided(format!("this node does not read where {layer} is created"));
        }
        Ok(known)
    }

    fn creation(&self) -> Check {
        let account = &self.payload["account"];
        let device = &self.payload["device"];
        require(
            self.event.scope() == Scope::Tenant,
            "scope-mismatch",
            "a tenant is created in the scope tenant",
        )?;
        require(
            self.tenant.top.is_none(),
            "tenant-exists",
            "the history has a tenant already",
        )?;
        require(
            id(account, "account") != self.event.id(),
            "id-taken",
            "the tenant and its first account have the same ID",
        )?;
        require(
            id(device, "device") == self.event.device(),
            "device-unknown",
            "the event names another device than it creates",
        )?;
        let key = self.signatures(text(device, "key"), text(self.payload, "authority"))?;
        require(
            id(account, "account") == self.event.account(),
            "device-foreign",
            "the event names another account than it creates",
        )?;
        self.no_agent()?;
        let keys = list(account, "keys");
        self.signed_by_one_of(key, &keys)?;
        self.authority_signed()?;
        keys.iter().try_for_each(|key| well_formed(key))
    }

    /// The scope belongs to the type, exists, and is not deleted.
    fn place(&self) -> Check<Place<'a>> {
        let event_type = self.event.event_type();
        let extension = is_extension(self.event);
        let scope = self.event.scope();
        let fits = extension
            || match scope {
                Scope::Tenant => TENANT_TYPES.contains(&event_type),
                Scope::Layer(_) => LAYER_TYPES.contains(&event_type),
                Scope::Project(_) | Scope::Part { .. } => {
                    event_type == "scope.deleted"
                        || !(TENANT_TYPES.contains(&event_type)
                            || LAYER_TYPES.contains(&event_type))
                }
            };
        let mismatch = || {
            reject(
                "scope-mismatch",
                format!("{event_type} does not belong in {scope}"),
            )
        };
        if !fits {
            return mismatch();
        }
        if self.tenant.top.is_none() {
            return reject("object-unknown", "the history has no tenant yet");
        }
        let named = match scope {
            Scope::Tenant => return Ok(Place::Tenant),
            Scope::Layer(layer) => layer,
            Scope::Project(project) | Scope::Part { project, .. } => project,
        };
        let is_layer_scope = matches!(scope, Scope::Layer(_));
        let Some(layer) = self.tenant.layers.get(&named) else {
            if is_layer_scope && self.tenant.accounts.contains_key(&named) {
                return if extension || event_type == "layer.configured" {
                    Ok(Place::Personal(named))
                } else {
                    mismatch()
                };
            }
            return self.missing(&scope.to_string());
        };
        if !is_layer_scope && layer.kind != Kind::Project {
            return reject("object-unknown", format!("{named} is no project"));
        }
        if layer.deleted {
            return reject("scope-deleted", format!("{scope} is deleted"));
        }
        let is_project = layer.kind == Kind::Project;
        if event_type == "layer.renamed" && is_project
            || event_type == "project.renamed" && !is_project
        {
            return mismatch();
        }
        let path = self.known_path(named)?;
        if is_layer_scope {
            return Ok(Place::Layer(named, layer, path));
        }
        if let (Scope::Part { .. }, false) = (scope, extension) {
            return self.undecided_type().map(|()| Place::Project(path));
        }
        Ok(Place::Project(path))
    }

    /// The checks of `spec/identity.md`, rule 19, in its order.
    fn writer(&self) -> Check {
        let requested;
        let requests = self.event.event_type() == "device.requested";
        let device = if requests {
            require(
                id(self.payload, "device") == self.event.device(),
                "device-unknown",
                "a device writes its own request",
            )?;
            requested = Device {
                account: id(self.payload, "account"),
                key: text(self.payload, "key").to_owned(),
                name: None,
                certified: true,
                revoked: false,
            };
            &requested
        } else {
            match self.tenant.devices.get(&self.event.device()) {
                Some(device) => device,
                None => return reject("device-unknown", "the device was never requested"),
            }
        };
        let key = self.signatures(&device.key, &self.tenant.authority)?;
        require(
            device.certified,
            "device-unknown",
            "the device is not certified",
        )?;
        require(!device.revoked, "device-revoked", "the device is revoked")?;
        require(
            device.account == self.event.account(),
            "device-foreign",
            "the device belongs to another account",
        )?;
        if has_weight(self.event.event_type()) {
            self.no_agent()?;
        }
        let account = self.tenant.accounts.get(&self.event.account());
        let keys = account.map_or(&[][..], |account| &account.keys);
        if key.is_some() || has_weight(self.event.event_type()) {
            self.signed_by_one_of(key, keys)?;
        }
        if matches!(
            self.event.event_type(),
            "device.certified" | "authority.changed"
        ) {
            self.authority_signed()?;
        }
        require(
            account.is_some_and(|account| account.active),
            "account-deactivated",
            "the account is deactivated",
        )
    }

    fn signature(&self, member: &str) -> Option<&'a Value> {
        self.event.document()["signatures"].get(member)
    }

    /// Verifies every signature the event carries and returns the SSH key of the member
    /// `account`.
    fn signatures(&self, device: &str, authority: &str) -> Check<Option<String>> {
        let message = self.event.signed_message();
        for (member, key) in [("device", device), ("authority", authority)] {
            if let Some(signature) = self.signature(member)
                && !verify_device(key, &message, text(signature, "value"))
            {
                return reject(
                    "signature-invalid",
                    format!("the signature `{member}` does not verify"),
                );
            }
        }
        self.signature("account")
            .map(|signature| {
                verify_account(signature, &message).or_else(|error| {
                    reject(
                        "signature-invalid",
                        format!("the signature `account` does not verify: {error}"),
                    )
                })
            })
            .transpose()
    }

    fn signed_by_one_of(&self, key: Option<String>, keys: &[String]) -> Check {
        let Some(key) = key else {
            return reject(
                "account-signature-missing",
                "the event needs the signature of an SSH key of its account",
            );
        };
        require(
            keys.contains(&key),
            "key-unknown",
            "the SSH key that signed is not valid for the account",
        )
    }

    fn authority_signed(&self) -> Check {
        require(
            self.signature("authority").is_some(),
            "signature-invalid",
            "the signature of the authority is missing",
        )
    }

    fn no_agent(&self) -> Check {
        require(
            self.event.document().get("agent").is_none(),
            "agent-not-allowed",
            "only a person writes this event",
        )
    }

    fn right_if(&self, holds: bool, message: &str) -> Check {
        require(holds, "right-missing", message)
    }

    fn right(&self, right: &str, path: &[Id]) -> Check {
        self.right_if(
            self.tenant.holds(self.event.account(), right, path),
            &format!("the account does not hold {right}"),
        )
    }

    /// A right on the top layer.
    fn tenant_right(&self, right: &str) -> Check {
        self.right(right, self.tenant.top.as_slice())
    }

    /// The account the event concerns is its writer, or the writer may manage accounts.
    fn own_or_managed(&self, account: Id) -> Check {
        if account == self.event.account() {
            return Ok(());
        }
        self.tenant_right("account.manage")
    }

    fn account_exists(&self, account: Id) -> Check {
        require(
            self.tenant.accounts.contains_key(&account),
            "object-unknown",
            format!("the account {account} does not exist"),
        )
    }

    fn extension(&self, path: &[Id]) -> Check {
        self.right_if(
            self.tenant.is_member(self.event.account(), path),
            "only a member writes here",
        )
    }

    /// The top layer keeps an active account with a key that manages its members.
    fn stays_managed(&self) -> Check {
        let mut after = self.tenant.clone();
        after.apply(self.event);
        require(
            after.is_managed(),
            "last-manager",
            "no active account with a key could manage the members of the top layer",
        )
    }

    fn in_tenant(&self) -> Check {
        let payload = self.payload;
        match self.event.event_type() {
            "account.created" => {
                self.tenant_right("account.create")?;
                list(payload, "keys")
                    .iter()
                    .try_for_each(|key| self.key_free(key, None))
            }
            "account.renamed" => {
                let account = id(payload, "account");
                self.own_or_managed(account)?;
                self.account_exists(account)
            }
            "account.deactivated" => {
                self.tenant_right("account.manage")?;
                self.account_exists(id(payload, "account"))?;
                self.stays_managed()
            }
            "account.reactivated" => {
                self.tenant_right("account.manage")?;
                self.account_exists(id(payload, "account"))
            }
            "key.registered" => {
                let account = id(payload, "account");
                self.own_or_managed(account)?;
                self.account_exists(account)?;
                self.key_free(text(payload, "key"), Some(account))
            }
            "key.revoked" => {
                let account = id(payload, "account");
                self.own_or_managed(account)?;
                self.account_exists(account)?;
                require(
                    self.tenant.owner_of_key(text(payload, "key")) == Some(account),
                    "key-unregistered",
                    "the key is not registered to the account",
                )?;
                self.stays_managed()
            }
            "device.requested" => require(
                !self.tenant.devices.contains_key(&self.event.device()),
                "device-taken",
                "the device ID was requested before",
            ),
            "device.certified" => {
                let device = self.device()?;
                require(
                    device.account == id(payload, "account") && device.key == text(payload, "key"),
                    "certificate-mismatch",
                    "the certificate names another account or key than the request",
                )?;
                require(!device.revoked, "device-revoked", "the device is revoked")
            }
            "device.revoked" => self.own_or_managed(self.device()?.account),
            "protocol.changed" => {
                self.tenant_right("layer.configure")?;
                require(
                    payload["protocol"].as_u64() > Some(self.tenant.protocol),
                    "protocol-not-raised",
                    "the version is not higher than the current one",
                )
            }
            "project-key.claimed" => {
                self.tenant_right("project-key.claim")?;
                let key = text(payload, "key");
                require(
                    !self.tenant.project_keys.contains_key(key),
                    "project-key-taken",
                    format!("the key {key} belongs to a project already"),
                )
            }
            "authority.changed" => Ok(()),
            _ => self.extension(self.tenant.top.as_slice()),
        }
    }

    fn device(&self) -> Check<&'a Device> {
        match self.tenant.devices.get(&id(self.payload, "device")) {
            Some(device) => Ok(device),
            None => reject("object-unknown", "the device was never requested"),
        }
    }

    /// The key is well formed and registered to no other account than `account`.
    fn key_free(&self, key: &str, account: Option<Id>) -> Check {
        well_formed(key)?;
        let owner = self.tenant.owner_of_key(key);
        require(
            owner.is_none() || owner == account,
            "key-taken",
            "the key is registered to another account",
        )
    }

    fn in_layer(&self, id_of_layer: Id, layer: &Layer, path: &[Id]) -> Check {
        let payload = self.payload;
        let name = |member: &str| text(payload, member);
        let above = &path[1..];
        match self.event.event_type() {
            "layer.created" => {
                self.right("layer.create", path)?;
                no_leaf(layer)
            }
            "project.created" => {
                self.right("project.create", path)?;
                no_leaf(layer)
            }
            "layer.renamed" | "layer.configured" => self.right("layer.configure", path),
            "project.renamed" => {
                self.right("layer.configure", path)?;
                let claimed = payload["key"]
                    .as_str()
                    .is_none_or(|key| self.tenant.project_keys.get(key) == Some(&id_of_layer));
                require(
                    claimed,
                    "project-key-unclaimed",
                    "the key is not claimed for the project",
                )
            }
            "layer.moved" => self.moved(id_of_layer, path),
            "layer.arrived" => self.arrived(id_of_layer, layer, path),
            "scope.deleted" => self.deleted(id_of_layer, path),
            "package.approved" => self.undecided_type(),
            _ if is_extension(self.event) => self.extension(path),
            _ => {
                self.right("layer.manage-members", path)?;
                match self.event.event_type() {
                    "member.added" => {
                        let account = id(payload, "account");
                        self.account_exists(account)?;
                        require(
                            !layer.members.contains(&account),
                            "member-exists",
                            "the layer added the account already",
                        )
                    }
                    "member.removed" => require(
                        layer.members.contains(&id(payload, "account")),
                        "member-unknown",
                        "the layer did not add the account",
                    ),
                    "group.set" => {
                        require(
                            !self.tenant.defines_group(above, name("group")),
                            "group-defined-above",
                            "a layer above defines the group",
                        )?;
                        ids(payload, "accounts")
                            .into_iter()
                            .try_for_each(|account| self.account_exists(account))
                    }
                    "group.removed" => require(
                        layer.groups.contains_key(name("group")),
                        "group-unknown",
                        "the layer does not define the group",
                    ),
                    "role.defined" => self.role_defined(layer, above),
                    "role.removed" => require(
                        layer.roles.contains_key(name("role")),
                        "role-unknown",
                        "the layer does not define the role",
                    ),
                    "role.restricted" => require(
                        self.tenant.defines_role(above, name("role")),
                        "role-unknown",
                        "no layer above defines the role",
                    ),
                    "role.assigned" => self.role_assigned(layer, path),
                    _ => require(
                        layer
                            .assignments
                            .contains(&(name("role").to_owned(), holder(payload))),
                        "assignment-unknown",
                        "the layer did not make the assignment",
                    ),
                }?;
                if layer.kind == Kind::Tenant {
                    self.stays_managed()?;
                }
                Ok(())
            }
        }
    }

    fn role_defined(&self, layer: &Layer, above: &[Id]) -> Check {
        let role = text(self.payload, "role");
        let rights = list(self.payload, "rights");
        if role == ACCOUNT {
            let only_tenant_rights = rights
                .iter()
                .all(|right| TENANT_RIGHTS.contains(&right.as_str()));
            return require(
                layer.kind == Kind::Tenant && only_tenant_rights,
                "account-role-invalid",
                "only the top layer defines the role, with rights that count only there",
            );
        }
        require(
            !self.tenant.defines_role(above, role),
            "role-defined-above",
            "a layer above defines the role",
        )?;
        require(
            role != MEMBER || !rights.iter().any(|right| right == "exception.grant"),
            "member-grants-exceptions",
            "the role member cannot grant exceptions",
        )
    }

    fn role_assigned(&self, layer: &Layer, path: &[Id]) -> Check {
        let role = text(self.payload, "role");
        require(
            self.tenant.defines_role(path, role),
            "role-unknown",
            "no layer of the path defines the role",
        )?;
        if let Some(group) = self.payload["group"].as_str() {
            require(
                self.tenant.defines_group(path, group),
                "group-unknown",
                "no layer of the path defines the group",
            )?;
        } else {
            self.account_exists(id(self.payload, "account"))?;
        }
        require(
            !layer
                .assignments
                .contains(&(role.to_owned(), holder(self.payload))),
            "assignment-exists",
            "the layer made the assignment already",
        )
    }

    fn moved(&self, parent: Id, path: &[Id]) -> Check {
        let child = self
            .named_layer(id(self.payload, "layer"))?
            .filter(|child| child.parent == Some(parent) && !child.deleted);
        // Which right is needed depends on the kind, so this rule comes before the right.
        let Some(child) = child.filter(|child| child.leaving.is_none()) else {
            return reject(
                "layer-unknown",
                "no child of the layer that is not leaving has this ID",
            );
        };
        self.right(right_to_create(child.kind == Kind::Project), path)?;
        require(
            id(self.payload, "parent") != parent,
            "layer-same",
            "the new parent is the old one",
        )
    }

    fn arrived(&self, parent: Id, layer: &Layer, path: &[Id]) -> Check {
        let moved = id(self.payload, "layer");
        let from = id(self.payload, "from");
        self.right(
            right_to_create(text(self.payload, "kind") == "project"),
            path,
        )?;
        no_leaf(layer)?;
        require(
            !path.contains(&moved),
            "layer-cycle",
            "the layer would hang below itself",
        )?;
        if path.contains(&from) {
            self.named_layer(moved)?;
        }
        require(
            !path.contains(&from) || self.tenant.completes(parent, self.payload),
            "move-missing",
            "the old parent did not let the layer go to this one",
        )
    }

    fn deleted(&self, parent: Id, path: &[Id]) -> Check {
        self.right("scope.delete", path)?;
        let scope = text(self.payload, "scope");
        let Ok(Scope::Project(project)) = scope.parse() else {
            return reject(
                "scope-mismatch",
                format!("{scope} is not deleted in the scope of a layer"),
            );
        };
        match self.named_layer(project)? {
            Some(child) if child.kind == Kind::Project && child.parent == Some(parent) => require(
                !child.deleted,
                "scope-deleted",
                "the project is deleted already",
            ),
            _ => reject("object-unknown", "the layer has no such project"),
        }
    }
}

fn right_to_create(project: bool) -> &'static str {
    if project {
        "project.create"
    } else {
        "layer.create"
    }
}

fn no_leaf(layer: &Layer) -> Check {
    require(
        layer.kind != Kind::Project,
        "project-leaf",
        "nothing hangs below a project",
    )
}

fn well_formed(key: &str) -> Check {
    check_key(key).or_else(|error| reject("key-invalid", error))
}
