use std::collections::{BTreeMap, BTreeSet};

use hone_protocol::{Hash, check_schema};
use serde_json::Value;

use crate::failure::{Code, Failure};
use crate::package::Package;
use crate::schema::escape;

/// The standard fields of a ticket, which `when` may name without a definition
/// (`spec/tickets.md`).
const STANDARD_FIELDS: [&str; 9] = [
    "title",
    "description",
    "status",
    "priority",
    "responsible",
    "due",
    "estimate",
    "external",
    "profile",
];

/// Judges the rules of consistency of a resolution in their order (`spec/configuration.md`,
/// rule 14): the schema, then `spec/workflow.md` rules 7 and 8, `spec/documents.md` rule 3, and
/// `spec/plugins.md` rule 37.
pub(crate) fn consistency(
    resolved: &Value,
    packages: &BTreeMap<Hash, Package>,
) -> Result<(), Failure> {
    if let Err(violations) = check_schema("config/resolved.schema.json", resolved) {
        return Err(Failure::new(Code::ResolvedInvalid, violations[0].clone()));
    }
    definitions(resolved)?;
    order(resolved)?;
    labels(resolved)?;
    extensions(resolved, packages)
}

fn map(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn names(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// `spec/workflow.md`, rule 7.
fn definitions(resolved: &Value) -> Result<(), Failure> {
    let steps = &resolved["steps"];
    let missing = |at: String, name: &str, kind: &str| {
        Failure::new(
            Code::DefinitionMissing,
            format!("{at}: `{name}` is no {kind} of the configuration"),
        )
    };
    let step = |at: String, name: &str| {
        if steps.get(name).is_some() {
            Ok(())
        } else {
            Err(missing(at, name, "step"))
        }
    };
    for (profile, definition) in map(&resolved["profiles"]) {
        for (name, _) in map(&definition["steps"]) {
            step(
                format!("/profiles/{}/steps/{}", escape(profile), escape(name)),
                name,
            )?;
        }
    }
    for (index, name) in names(&resolved["required-steps"]).enumerate() {
        step(format!("/required-steps/{index}"), name)?;
    }
    for (name, definition) in map(steps) {
        for (index, required) in names(&definition["requires"]).enumerate() {
            step(
                format!("/steps/{}/requires/{index}", escape(name)),
                required,
            )?;
        }
        for (outcome, result) in map(&definition["outcomes"]) {
            if let Some(next) = result["next"].as_str() {
                step(
                    format!("/steps/{}/outcomes/{}/next", escape(name), escape(outcome)),
                    next,
                )?;
            }
        }
    }
    for (index, rule) in resolved["select"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let Some(profile) = rule["profile"].as_str()
            && resolved["profiles"].get(profile).is_none()
        {
            return Err(missing(
                format!("/select/{index}/profile"),
                profile,
                "profile",
            ));
        }
        for (field, _) in map(&rule["when"]) {
            if !STANDARD_FIELDS.contains(&field.as_str()) && resolved["fields"].get(field).is_none()
            {
                return Err(missing(
                    format!("/select/{index}/when/{}", escape(field)),
                    field,
                    "field",
                ));
            }
        }
    }
    for (name, definition) in map(steps) {
        for side in ["inputs", "outputs"] {
            for (index, kind) in names(&definition[side]).enumerate() {
                let ticket = side == "inputs" && kind == "ticket";
                if !ticket && resolved["kinds"].get(kind).is_none() {
                    return Err(missing(
                        format!("/steps/{}/{side}/{index}", escape(name)),
                        kind,
                        "document kind",
                    ));
                }
            }
        }
    }
    Ok(())
}

/// `spec/workflow.md`, rule 8: no step comes before itself among the steps of a profile together
/// with the required steps, nor among the required steps alone.
fn order(resolved: &Value) -> Result<(), Failure> {
    let required: BTreeSet<&str> = names(&resolved["required-steps"]).collect();
    let mut sets = vec![(String::from("/required-steps"), required.clone())];
    for (profile, definition) in map(&resolved["profiles"]) {
        let mut steps = required.clone();
        steps.extend(map(&definition["steps"]).map(|(name, _)| name.as_str()));
        sets.push((format!("/profiles/{}", escape(profile)), steps));
    }
    for (at, steps) in sets {
        let edges: BTreeMap<&str, Vec<&str>> = steps
            .iter()
            .map(|later| {
                let definition = &resolved["steps"][*later];
                let earlier: Vec<&str> = steps
                    .iter()
                    .copied()
                    .filter(|earlier| {
                        names(&definition["requires"]).any(|name| name == *earlier)
                            || names(&definition["inputs"]).any(|kind| {
                                names(&resolved["steps"][*earlier]["outputs"])
                                    .any(|output| output == kind)
                            })
                    })
                    .collect();
                (*later, earlier)
            })
            .collect();
        if let Some(step) = circle(&edges) {
            return Err(Failure::new(
                Code::OrderCycle,
                format!("{at}: the step `{step}` comes before itself"),
            ));
        }
    }
    Ok(())
}

/// A step on a circle of the graph, from each step to the steps that come right before it.
fn circle<'a>(edges: &BTreeMap<&'a str, Vec<&'a str>>) -> Option<&'a str> {
    fn visit<'a>(
        step: &'a str,
        edges: &BTreeMap<&'a str, Vec<&'a str>>,
        path: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
    ) -> Option<&'a str> {
        if path.contains(&step) {
            return Some(step);
        }
        if !done.insert(step) {
            return None;
        }
        path.push(step);
        for earlier in edges.get(step).into_iter().flatten() {
            if let Some(found) = visit(earlier, edges, path, done) {
                return Some(found);
            }
        }
        path.pop();
        None
    }
    let mut done = BTreeSet::new();
    edges
        .keys()
        .find_map(|step| visit(step, edges, &mut Vec::new(), &mut done))
}

/// `spec/documents.md`, rule 3.
fn labels(resolved: &Value) -> Result<(), Failure> {
    let mut seen = BTreeMap::new();
    for (kind, definition) in map(&resolved["kinds"]) {
        if let Some(label) = definition["label"].as_str()
            && let Some(other) = seen.insert(label, kind)
        {
            return Err(Failure::new(
                Code::LabelTaken,
                format!(
                    "/kinds/{}/label: `{label}` is the label of `{other}` too",
                    escape(kind)
                ),
            ));
        }
    }
    Ok(())
}

/// `spec/plugins.md`, rule 37.
fn extensions(resolved: &Value, packages: &BTreeMap<Hash, Package>) -> Result<(), Failure> {
    let mut seen = BTreeMap::new();
    for (language, plugin_use) in map(&resolved["languages"]) {
        let plugin = plugin_use["package"]
            .as_str()
            .and_then(|hash| hash.parse::<Hash>().ok())
            .and_then(|hash| packages.get(&hash))
            .zip(
                plugin_use["plugin"]
                    .as_str()
                    .and_then(|name| name.rsplit_once('/')),
            )
            .and_then(|(package, (_, name))| package.plugins().get(name));
        for extension in plugin.map(|plugin| plugin.extensions()).unwrap_or_default() {
            if let Some(other) = seen.insert(extension.clone(), language) {
                return Err(Failure::new(
                    Code::ExtensionTaken,
                    format!(
                        "/languages/{}: `{extension}` belongs to `{other}` too",
                        escape(language)
                    ),
                ));
            }
        }
    }
    Ok(())
}
