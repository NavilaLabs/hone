use std::collections::BTreeMap;

use hone_protocol::{Hash, Id};
use serde_json::{Map, Value, json};

use crate::node::{Content, Node};
use crate::package::Package;
use crate::schema::{Schema, escape};
use crate::shape::{Direction, Shape};

/// Where a value of the resolved configuration comes from (`spec/configuration.md`, rule 17).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Origin {
    /// The place of the layer in the order of resolving.
    pub(crate) place: usize,
    pub(crate) layer: Id,
    pub(crate) package: Option<String>,
    pub(crate) above: Vec<Value>,
}

impl Origin {
    pub(crate) fn data(&self) -> Value {
        let mut data = Map::new();
        data.insert("layer".to_owned(), json!(self.layer.to_string()));
        if let Some(package) = &self.package {
            data.insert("package".to_owned(), json!(package));
        }
        if !self.above.is_empty() {
            data.insert("above".to_owned(), Value::Array(self.above.clone()));
        }
        Value::Object(data)
    }
}

/// The schemas of one place: the directions from the schema of a layer's configuration, the
/// defaults from the schema of the resolved configuration, or both from a parameter schema.
#[derive(Debug, Clone)]
pub(crate) struct Place<'a> {
    rules: Shape<'a>,
    defaults: Shape<'a>,
}

impl<'a> Place<'a> {
    pub(crate) fn root() -> Self {
        Self {
            rules: Shape::layer(),
            defaults: Shape::resolved(),
        }
    }

    pub(crate) fn params(schema: &'a Schema) -> Self {
        Self {
            rules: Shape::params(schema),
            defaults: Shape::params(schema),
        }
    }

    fn child(&self, key: &str, enclosing: &Value) -> Self {
        Self {
            rules: self.rules.child(key),
            defaults: self.defaults.given(enclosing).child(key),
        }
    }

    fn item(&self, index: usize) -> Self {
        Self {
            rules: self.rules.item(index),
            defaults: self.defaults.item(index),
        }
    }
}

/// The resolution so far, into which lower values are merged (`spec/configuration.md`,
/// rule 15).
#[derive(Debug)]
pub(crate) struct Merge<'a> {
    pub(crate) origins: BTreeMap<String, Origin>,
    /// Each conflict with the place of its lower layer and its pointer.
    pub(crate) conflicts: Vec<(usize, String)>,
    packages: &'a BTreeMap<Hash, Package>,
    /// The layers in the order of resolving.
    layers: Vec<Id>,
    place: usize,
}

impl<'a> Merge<'a> {
    pub(crate) fn new(packages: &'a BTreeMap<Hash, Package>, layers: Vec<Id>) -> Self {
        Self {
            origins: BTreeMap::new(),
            conflicts: Vec::new(),
            packages,
            layers,
            place: 0,
        }
    }

    /// The layer at a place in the order of resolving.
    pub(crate) fn layer_at(&self, place: usize) -> Id {
        self.layers[place]
    }

    /// The parameter schema of the plugin a resolved form names.
    pub(crate) fn schema_of(&self, plugin_use: &Value) -> Option<&'a Schema> {
        let (package, plugin) = plugin_use.get("plugin")?.as_str()?.rsplit_once('/')?;
        let hash: Hash = plugin_use.get("package")?.as_str()?.parse().ok()?;
        let found = self.packages.get(&hash)?;
        (found.name() == package).then_some(())?;
        Some(found.plugins().get(plugin)?.params())
    }

    /// Merges a layer's effective configuration as the lower value into the root.
    pub(crate) fn layer(&mut self, root: &mut Value, lower: &Node, place: usize) {
        self.place = place;
        let (Value::Object(upper), Some(members)) = (root, lower.members()) else {
            unreachable!("configurations are objects");
        };
        self.object(upper, members, "", &Place::root(), true);
    }

    /// Merges a lower value into an upper value that is present, as a layer's value.
    pub(crate) fn value(
        &mut self,
        upper: &mut Value,
        lower: &Node,
        at: &str,
        place: &Place<'_>,
        layer: usize,
    ) {
        self.place = layer;
        self.present(upper, lower, at, place);
    }

    /// The origin of the value at a pointer: the entry of the longest pointer that is a prefix,
    /// with that pointer.
    pub(crate) fn origin_of(&self, at: &str) -> Option<(String, Origin)> {
        let mut prefix = at;
        loop {
            if let Some(origin) = self.origins.get(prefix) {
                return Some((prefix.to_owned(), origin.clone()));
            }
            prefix = &prefix[..prefix.rfind('/')?];
        }
    }

    /// Removes the entries at a pointer and below it.
    pub(crate) fn clear(&mut self, at: &str) {
        let below = format!("{at}/");
        self.origins
            .retain(|pointer, _| pointer != at && !pointer.starts_with(&below));
    }

    fn object(
        &mut self,
        upper: &mut Map<String, Value>,
        lower: &BTreeMap<String, Node>,
        at: &str,
        place: &Place<'_>,
        takes_new: bool,
    ) {
        let enclosing = Value::Object(upper.clone());
        for (key, node) in lower {
            let here = format!("{at}/{}", escape(key));
            let child = if place.rules.is_plugin_use() && key == "params" {
                self.schema_of(&enclosing).map_or_else(
                    || Place {
                        rules: Shape::none(),
                        defaults: Shape::none(),
                    },
                    Place::params,
                )
            } else {
                place.child(key, &enclosing)
            };
            match upper.get_mut(key) {
                Some(existing) => self.present(existing, node, &here, &child),
                None => {
                    if let Some(taken) = self.absent(node, &here, &child, takes_new) {
                        upper.insert(key.clone(), taken);
                    }
                }
            }
        }
    }

    fn absent(
        &mut self,
        lower: &Node,
        at: &str,
        place: &Place<'_>,
        takes_new: bool,
    ) -> Option<Value> {
        let direction = place.rules.direction();
        if takes_new {
            return Some(self.take(lower, at, place, Vec::new()));
        }
        if let (Some(members), None) = (lower.members(), &direction) {
            let mut upper = Map::new();
            self.object(&mut upper, members, at, place, false);
            return Some(Value::Object(upper));
        }
        if let Some(direction) = direction
            && place
                .defaults
                .default()
                .is_none_or(|default| direction.allows(default, &lower.value()))
        {
            return Some(self.take(lower, at, place, Vec::new()));
        }
        self.conflicts.push((self.place, at.to_owned()));
        None
    }

    fn present(&mut self, upper: &mut Value, lower: &Node, at: &str, place: &Place<'_>) {
        let direction = place.rules.direction();
        match (upper, &lower.content, direction) {
            (Value::Object(upper), Content::Object(members), Some(Direction::Add)) => {
                self.object(upper, members, at, place, true);
            }
            (Value::Object(upper), Content::Object(members), None) => {
                self.object(upper, members, at, place, false);
            }
            (Value::Array(upper), Content::Array(items), Some(Direction::Add)) => {
                for item in items {
                    if !upper.contains(&item.value()) {
                        let index = upper.len();
                        let here = format!("{at}/{index}");
                        let taken = self.take(item, &here, &place.item(index), Vec::new());
                        upper.push(taken);
                    }
                }
            }
            (upper, _, Some(direction)) => {
                let value = lower.value();
                if !direction.allows(upper, &value) {
                    self.conflicts.push((self.place, at.to_owned()));
                } else if *upper != value {
                    let mut above = Vec::new();
                    if let Some((pointer, origin)) = self.origin_of(at) {
                        if pointer == at {
                            above = origin.above.clone();
                        }
                        let mut entry = Map::new();
                        entry.insert("layer".to_owned(), json!(origin.layer.to_string()));
                        if let Some(package) = &origin.package {
                            entry.insert("package".to_owned(), json!(package));
                        }
                        entry.insert("value".to_owned(), upper.clone());
                        above.push(Value::Object(entry));
                    }
                    *upper = self.take(lower, at, place, above);
                }
            }
            (upper, _, None) => {
                if *upper != lower.value() {
                    self.conflicts.push((self.place, at.to_owned()));
                }
            }
        }
    }

    /// Takes a lower value at a pointer: its origin, the origins of its parts whose source
    /// differs, and the defaults of the parameters of every plugin in it.
    fn take(&mut self, lower: &Node, at: &str, place: &Place<'_>, above: Vec<Value>) -> Value {
        self.clear(at);
        self.origins.insert(
            at.to_owned(),
            Origin {
                place: self.place,
                layer: self.layers[self.place],
                package: lower.source.clone(),
                above,
            },
        );
        self.parts(lower, at);
        let mut value = lower.value();
        self.write_params(&mut value, &place.rules);
        value
    }

    fn parts(&mut self, node: &Node, at: &str) {
        for (token, part) in node.parts() {
            let here = format!("{at}/{}", escape(&token));
            if part.source != node.source {
                self.origins.insert(
                    here.clone(),
                    Origin {
                        place: self.place,
                        layer: self.layers[self.place],
                        package: part.source.clone(),
                        above: Vec::new(),
                    },
                );
            }
            self.parts(part, &here);
        }
    }

    /// Writes out the defaults of the parameters of every plugin in a value taken where nothing
    /// above set it (`spec/plugins.md`, rule 13).
    fn write_params(&self, value: &mut Value, rules: &Shape<'_>) {
        if rules.is_plugin_use() {
            if let Some(schema) = self.schema_of(value)
                && let Some(params) = value.get_mut("params")
            {
                Shape::params(schema).write_defaults(params);
            }
            return;
        }
        match value {
            Value::Object(members) => {
                for (key, member) in members {
                    self.write_params(member, &rules.child(key));
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter_mut().enumerate() {
                    self.write_params(item, &rules.item(index));
                }
            }
            _ => {}
        }
    }
}
