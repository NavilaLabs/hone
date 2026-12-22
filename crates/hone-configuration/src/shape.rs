use std::sync::LazyLock;

use hone_protocol::check_schema;
use serde_json::{Map, Value};

use crate::pattern::translate;
use crate::schema::{Schema, escape, target};

static LAYER: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../schemas/config/layer.schema.json"))
        .expect("the schema of a layer's configuration is JSON")
});
static RESOLVED: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../schemas/config/resolved.schema.json"))
        .expect("the schema of the resolved configuration is JSON")
});

/// The direction of a value (`spec/configuration.md`, rule 7).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Direction {
    Higher,
    Lower,
    True,
    False,
    Order(Vec<Value>),
    Subset,
    Add,
}

impl Direction {
    /// Reads the value of a keyword `tighten`.
    pub(crate) fn read(value: &Value) -> Option<Self> {
        Some(match value {
            Value::String(name) => match name.as_str() {
                "higher" => Self::Higher,
                "lower" => Self::Lower,
                "subset" => Self::Subset,
                "add" => Self::Add,
                _ => return None,
            },
            Value::Bool(true) => Self::True,
            Value::Bool(false) => Self::False,
            Value::Object(entries) if entries.len() == 1 => {
                let order = entries.get("order")?.as_array()?;
                let names: Vec<&str> = order.iter().map(Value::as_str).collect::<Option<_>>()?;
                let unique = names
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                if names.is_empty() || unique != names.len() {
                    return None;
                }
                Self::Order(order.clone())
            }
            _ => return None,
        })
    }

    /// Whether a lower value may stand where the upper value stands.
    pub(crate) fn allows(&self, upper: &Value, lower: &Value) -> bool {
        if upper == lower {
            return true;
        }
        let number = |value: &Value| value.as_i64();
        match (self, upper, lower) {
            (Self::Higher, _, _) => number(upper)
                .zip(number(lower))
                .is_some_and(|(upper, lower)| lower >= upper),
            (Self::Lower, _, _) => number(upper)
                .zip(number(lower))
                .is_some_and(|(upper, lower)| lower <= upper),
            (Self::True, Value::Bool(_), Value::Bool(lower)) => *lower,
            (Self::False, Value::Bool(_), Value::Bool(lower)) => !lower,
            (Self::Order(order), _, _) => {
                let place = |value: &Value| order.iter().position(|entry| entry == value);
                place(upper)
                    .zip(place(lower))
                    .is_some_and(|(upper, lower)| lower >= upper)
            }
            (Self::Subset, Value::Array(upper), Value::Array(lower)) => {
                lower.iter().all(|entry| upper.contains(entry))
            }
            (Self::Add, _, _) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Document<'a> {
    Layer,
    Resolved,
    Params(&'a Schema),
}

impl Document<'_> {
    fn root(&self) -> &Value {
        match self {
            Self::Layer => &LAYER,
            Self::Resolved => &RESOLVED,
            Self::Params(schema) => schema.document(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Layer, Self::Layer) | (Self::Resolved, Self::Resolved) => true,
            (Self::Params(one), Self::Params(other)) => std::ptr::eq(*one, *other),
            _ => false,
        }
    }

    fn matches(&self, pointer: &str, value: &Value) -> bool {
        match self {
            Self::Layer => {
                check_schema(&format!("config/layer.schema.json#{pointer}"), value).is_ok()
            }
            Self::Resolved => {
                check_schema(&format!("config/resolved.schema.json#{pointer}"), value).is_ok()
            }
            Self::Params(schema) => schema.matches_at(pointer, value),
        }
    }

    /// The place a `$ref` names; none for a schema outside the configuration, such as the common
    /// definitions, which hold neither directions nor defaults.
    fn follow(self, reference: &str) -> Option<(Self, String)> {
        let (file, fragment) = reference.split_once('#')?;
        let document = match (self, file) {
            (_, "") => self,
            (Self::Layer | Self::Resolved, "layer.schema.json") => Self::Layer,
            (Self::Layer | Self::Resolved, "resolved.schema.json") => Self::Resolved,
            _ => return None,
        };
        Some((document, target(&format!("#{fragment}"))?))
    }
}

/// The schemas that apply to one value: the places in a schema document that reach it
/// (`spec/configuration.md`, rule 7).
#[derive(Debug, Clone)]
pub(crate) struct Shape<'a> {
    places: Vec<(Document<'a>, String)>,
}

impl<'a> Shape<'a> {
    /// The schema of a layer's configuration, for directions.
    pub(crate) fn layer() -> Self {
        Self::at(vec![(Document::Layer, String::new())])
    }

    /// The schema of the resolved configuration, for defaults.
    pub(crate) fn resolved() -> Self {
        Self::at(vec![(Document::Resolved, String::new())])
    }

    /// The parameter schema of a plugin.
    pub(crate) fn params(schema: &'a Schema) -> Self {
        Self::at(vec![(Document::Params(schema), String::new())])
    }

    /// No schema: every value is fixed and has no default.
    pub(crate) fn none() -> Self {
        Self { places: Vec::new() }
    }

    fn at(places: Vec<(Document<'a>, String)>) -> Self {
        let mut shape = Self { places: Vec::new() };
        for (document, pointer) in places {
            shape.add(document, pointer);
        }
        shape
    }

    /// Adds a place and every place it reaches through `$ref` and `allOf`.
    fn add(&mut self, document: Document<'a>, pointer: String) {
        if self
            .places
            .iter()
            .any(|(known, place)| known.same(&document) && *place == pointer)
        {
            return;
        }
        let Some(Value::Object(keywords)) = document.root().pointer(&pointer) else {
            self.places.push((document, pointer));
            return;
        };
        let reference = keywords.get("$ref").and_then(Value::as_str);
        let all = keywords
            .get("allOf")
            .and_then(Value::as_array)
            .map(Vec::len);
        self.places.push((document, pointer.clone()));
        if let Some((document, place)) = reference.and_then(|reference| document.follow(reference))
        {
            self.add(document, place);
        }
        for index in 0..all.unwrap_or(0) {
            self.add(document, format!("{pointer}/allOf/{index}"));
        }
    }

    fn keywords(&self) -> impl Iterator<Item = (Document<'a>, &String, &Map<String, Value>)> {
        self.places.iter().filter_map(|(document, pointer)| {
            let Some(Value::Object(keywords)) = document.root().pointer(pointer) else {
                return None;
            };
            Some((*document, pointer, keywords))
        })
    }

    /// The shape with the `then` or `else` of every `if`, by whether the value matches it.
    pub(crate) fn given(&self, value: &Value) -> Self {
        let mut shape = self.clone();
        let mut seen = 0;
        while seen < shape.places.len() {
            let (document, pointer) = shape.places[seen].clone();
            seen += 1;
            let Some(Value::Object(keywords)) = document.root().pointer(&pointer) else {
                continue;
            };
            if !keywords.contains_key("if") {
                continue;
            }
            let branch = if document.matches(&format!("{pointer}/if"), value) {
                "then"
            } else {
                "else"
            };
            if keywords.contains_key(branch) {
                shape.add(document, format!("{pointer}/{branch}"));
            }
        }
        shape
    }

    /// The shape of the member `key` of an object.
    pub(crate) fn child(&self, key: &str) -> Self {
        let escaped = escape(key);
        let mut places = Vec::new();
        for (document, pointer, keywords) in self.keywords() {
            let mut named = false;
            if keywords
                .get("properties")
                .and_then(Value::as_object)
                .is_some_and(|properties| properties.contains_key(key))
            {
                places.push((document, format!("{pointer}/properties/{escaped}")));
                named = true;
            }
            for pattern in keywords
                .get("patternProperties")
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(Map::keys)
            {
                let matches = translate(pattern)
                    .ok()
                    .and_then(|translated| regex::Regex::new(&translated).ok())
                    .is_some_and(|expression| expression.is_match(key));
                if matches {
                    let pattern = escape(pattern);
                    places.push((document, format!("{pointer}/patternProperties/{pattern}")));
                    named = true;
                }
            }
            if !named && keywords.contains_key("additionalProperties") {
                places.push((document, format!("{pointer}/additionalProperties")));
            }
        }
        Self::at(places)
    }

    /// The shape of the item at `index` of an array.
    pub(crate) fn item(&self, index: usize) -> Self {
        let mut places = Vec::new();
        for (document, pointer, keywords) in self.keywords() {
            let prefix = keywords.get("prefixItems").and_then(Value::as_array);
            if prefix.is_some_and(|prefix| index < prefix.len()) {
                places.push((document, format!("{pointer}/prefixItems/{index}")));
            } else if keywords.contains_key("items") {
                places.push((document, format!("{pointer}/items")));
            }
        }
        Self::at(places)
    }

    /// The direction of the value, none where it is fixed.
    pub(crate) fn direction(&self) -> Option<Direction> {
        self.keywords()
            .find_map(|(_, _, keywords)| keywords.get("tighten"))
            .and_then(Direction::read)
    }

    /// The default of the value.
    pub(crate) fn default(&self) -> Option<&'a Value> {
        self.places.iter().find_map(|(document, pointer)| {
            let root: &'a Value = match document {
                Document::Layer => &LAYER,
                Document::Resolved => &RESOLVED,
                Document::Params(schema) => schema.document(),
            };
            root.pointer(pointer)?.get("default")
        })
    }

    /// Whether the value is a plugin with its parameters (`#/$defs/PluginUse`).
    pub(crate) fn is_plugin_use(&self) -> bool {
        self.places.iter().any(|(document, pointer)| {
            matches!(document, Document::Layer | Document::Resolved)
                && pointer == "/$defs/PluginUse"
        })
    }

    /// Writes out every absent value that has a default, in nested values too, a default written
    /// out included.
    pub(crate) fn write_defaults(&self, value: &mut Value) {
        match value {
            Value::Object(members) => {
                let shape = self.given(&Value::Object(members.clone()));
                let names: Vec<String> = shape
                    .keywords()
                    .filter_map(|(_, _, keywords)| keywords.get("properties")?.as_object())
                    .flat_map(Map::keys)
                    .cloned()
                    .collect();
                for name in names {
                    if !members.contains_key(&name)
                        && let Some(default) = shape.child(&name).default()
                    {
                        members.insert(name, default.clone());
                    }
                }
                for (name, member) in members.iter_mut() {
                    shape.child(name).write_defaults(member);
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter_mut().enumerate() {
                    self.item(index).write_defaults(item);
                }
            }
            _ => {}
        }
    }
}
