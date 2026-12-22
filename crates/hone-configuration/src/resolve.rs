use std::collections::BTreeMap;

use hone_protocol::{Hash, Id};
use serde_json::{Map, Value, json};

use crate::consistency::consistency;
use crate::effective::effective;
use crate::failure::Failure;
use crate::merge::{Merge, Place};
use crate::node::Node;
use crate::package::Package;
use crate::schema::escape;
use crate::shape::Shape;

/// A layer, project, or personal layer with its configuration as `layer.configured` wrote it.
#[derive(Debug, Clone, Copy)]
pub struct Layer<'a> {
    /// The layer's ID.
    pub id: Id,
    /// Its configuration.
    pub configuration: &'a Value,
}

/// The layers a ticket is resolved from (`spec/configuration.md`, rule 14).
#[derive(Debug, Clone)]
pub struct Layers<'a> {
    /// The layers of the project's path, from the top layer down to the project.
    pub path: Vec<Layer<'a>>,
    /// The personal layer of the account that created the ticket.
    pub personal: Option<Layer<'a>>,
    /// Every package the layers adopt, by its hash.
    pub packages: &'a BTreeMap<Hash, Package>,
}

/// A conflict: a lower layer's value that the merge did not take (`spec/configuration.md`,
/// rule 15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// The JSON Pointer of the value; `""` for a personal layer left out whole.
    pub pointer: String,
    /// The lower layer.
    pub layer: Id,
}

/// A resolved configuration with its origins and conflicts.
#[derive(Debug, Clone)]
pub struct Resolution {
    /// The resolved configuration, every default written out.
    pub resolved: Value,
    /// The origins, a map from a JSON Pointer to an origin
    /// (`schemas/config/resolved.schema.json`, `#/$defs/Origins`).
    pub origins: Value,
    /// The conflicts, by the place of the lower layer in the order of resolving, then by the
    /// UTF-8 bytes of the pointer.
    pub conflicts: Vec<Conflict>,
    inconsistency: Option<Failure>,
}

impl Resolution {
    /// The first rule of consistency the resolution breaks (`spec/configuration.md`, rule 14),
    /// none where it is consistent.
    #[must_use]
    pub fn inconsistency(&self) -> Option<&Failure> {
        self.inconsistency.as_ref()
    }
}

/// Resolves the configuration of a ticket (`spec/configuration.md`, rules 13 to 17). Where only
/// the personal layer makes resolving fail or the result inconsistent, it is left out and
/// reported as a conflict at the pointer `""`.
///
/// # Errors
///
/// Returns the first failure of an effective configuration.
pub fn resolve(layers: &Layers<'_>) -> Result<Resolution, Failure> {
    let Some(personal) = layers.personal else {
        return resolve_path(&layers.path, layers.packages);
    };
    let mut all = layers.path.clone();
    all.push(personal);
    let with = resolve_path(&all, layers.packages);
    let broken = |resolution: &Result<Resolution, Failure>| {
        resolution
            .as_ref()
            .map_or(true, |resolution| resolution.inconsistency.is_some())
    };
    if !broken(&with) {
        return with;
    }
    let without = resolve_path(&layers.path, layers.packages);
    match without {
        Ok(mut resolution) if !broken(&Ok(resolution.clone())) => {
            resolution.conflicts.push(Conflict {
                pointer: String::new(),
                layer: personal.id,
            });
            Ok(resolution)
        }
        _ => with,
    }
}

/// Resolves the layers in their order, without leaving any out.
pub(crate) fn resolve_path(
    layers: &[Layer<'_>],
    packages: &BTreeMap<Hash, Package>,
) -> Result<Resolution, Failure> {
    let mut merge = Merge::new(packages, layers.iter().map(|layer| layer.id).collect());
    let mut root = Value::Object(Map::new());
    for index in 0..layers.len() {
        let lower = effective(layers, index, packages, true)?;
        merge.layer(&mut root, &lower, index);
    }
    merge_step_done(&mut root, &mut merge);
    Shape::resolved().write_defaults(&mut root);
    let inconsistency = consistency(&root, packages).err();
    let mut conflicts = merge.conflicts.clone();
    conflicts.sort_by(|one, other| (one.0, one.1.as_bytes()).cmp(&(other.0, other.1.as_bytes())));
    Ok(Resolution {
        resolved: root,
        origins: Value::Object(
            merge
                .origins
                .iter()
                .map(|(pointer, origin)| (pointer.clone(), origin.data()))
                .collect(),
        ),
        conflicts: conflicts
            .into_iter()
            .map(|(place, pointer)| Conflict {
                pointer,
                layer: merge.layer_at(place),
            })
            .collect(),
        inconsistency,
    })
}

/// Merges the `done` of every step into the `params` of the slot `done` and replaces it by the
/// result (`spec/configuration.md`, rules 14 and 17).
fn merge_step_done(root: &mut Value, merge: &mut Merge<'_>) {
    const PARAMS: &str = "/slots/done/params";
    let Some(slot) = root.pointer("/slots/done").cloned() else {
        return;
    };
    let Some(schema) = merge.schema_of(&slot) else {
        return;
    };
    let params = slot.get("params").cloned().unwrap_or_else(|| json!({}));
    let (_, params_origin) = merge
        .origin_of(PARAMS)
        .expect("a filled slot has an origin");
    let below: Vec<_> = merge
        .origins
        .iter()
        .filter_map(|(pointer, origin)| {
            let suffix = pointer.strip_prefix(PARAMS)?;
            suffix
                .starts_with('/')
                .then(|| (suffix.to_owned(), origin.clone()))
        })
        .collect();
    let steps: Vec<String> = root
        .get("steps")
        .and_then(Value::as_object)
        .map(|steps| steps.keys().cloned().collect())
        .unwrap_or_default();
    for step in steps {
        let at = format!("/steps/{}/done", escape(&step));
        let (_, before) = merge.origin_of(&at).expect("a step has an origin");
        let done = root.pointer(&at).cloned().unwrap_or_else(|| json!({}));
        let lower = Node::new(&done, before.package.as_deref());
        merge.clear(&at);
        merge.origins.insert(at.clone(), params_origin.clone());
        for (suffix, origin) in &below {
            merge
                .origins
                .insert(format!("{at}{suffix}"), origin.clone());
        }
        let mut upper = params.clone();
        merge.value(
            &mut upper,
            &lower,
            &at,
            &Place::params(schema),
            before.place,
        );
        root["steps"][&step]["done"] = upper;
    }
}
