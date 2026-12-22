use std::collections::BTreeMap;

use serde_json::Value;

/// A value of an effective configuration with its source: the package that set it, or none for
/// the layer itself (`spec/configuration.md`, rule 13).
#[derive(Debug, Clone)]
pub(crate) struct Node {
    pub(crate) content: Content,
    pub(crate) source: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum Content {
    Object(BTreeMap<String, Node>),
    Array(Vec<Node>),
    Leaf(Value),
}

impl Node {
    /// A value whose every part has the same source.
    pub(crate) fn new(value: &Value, source: Option<&str>) -> Self {
        let content = match value {
            Value::Object(members) => Content::Object(
                members
                    .iter()
                    .map(|(key, member)| (key.clone(), Self::new(member, source)))
                    .collect(),
            ),
            Value::Array(items) => {
                Content::Array(items.iter().map(|item| Self::new(item, source)).collect())
            }
            leaf => Content::Leaf(leaf.clone()),
        };
        Self {
            content,
            source: source.map(str::to_owned),
        }
    }

    pub(crate) fn value(&self) -> Value {
        match &self.content {
            Content::Object(members) => Value::Object(
                members
                    .iter()
                    .map(|(key, member)| (key.clone(), member.value()))
                    .collect(),
            ),
            Content::Array(items) => Value::Array(items.iter().map(Self::value).collect()),
            Content::Leaf(leaf) => leaf.clone(),
        }
    }

    pub(crate) fn members(&self) -> Option<&BTreeMap<String, Node>> {
        match &self.content {
            Content::Object(members) => Some(members),
            _ => None,
        }
    }

    pub(crate) fn members_mut(&mut self) -> Option<&mut BTreeMap<String, Node>> {
        match &mut self.content {
            Content::Object(members) => Some(members),
            _ => None,
        }
    }

    /// The parts of the value below it, each with its token.
    pub(crate) fn parts(&self) -> Vec<(String, &Node)> {
        match &self.content {
            Content::Object(members) => members
                .iter()
                .map(|(key, member)| (key.clone(), member))
                .collect(),
            Content::Array(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item))
                .collect(),
            Content::Leaf(_) => Vec::new(),
        }
    }
}
