use hone_protocol::{Hash, Id};
use serde_json::{Map, Value};

use crate::effective::{adopted, adopted_hash, adoptions, effective, omitted};
use crate::failure::{Code, Failure};
use crate::package::{Package, schemas};
use crate::resolve::{Layer, Layers, resolve_path};
use crate::schema::Schema;
use crate::shape::Direction;

/// Where a layer stands in the tree of a tenant (`spec/tenancy.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// The top layer.
    Top,
    /// A layer below the top layer.
    Layer,
    /// A project.
    Project,
    /// The personal layer of an account.
    Personal,
}

/// What judging a configuration needs to know of the tenant at the event's position.
pub struct Context<'a> {
    /// Where the configured layer stands.
    pub standing: Standing,
    /// The protocol version of the tenant.
    pub protocol: u64,
    /// Whether a package is approved for the configured layer (`spec/plugins.md`, rule 15).
    pub approved: &'a dyn Fn(&Hash) -> bool,
    /// Whether a key is claimed for a project (`spec/tenancy.md`, rule 6).
    pub claimed: &'a dyn Fn(&Id) -> bool,
}

/// Judges a new configuration of a layer (`spec/configuration.md`, rule 16) in the order of the
/// checks of the core, up to consistency: the personal layer where `layers` has one, otherwise
/// the last layer of the path, below the other layers of the path.
///
/// # Errors
///
/// Returns the first failure.
pub fn judge(layers: &Layers<'_>, context: &Context<'_>) -> Result<(), Failure> {
    let personal = context.standing == Standing::Personal;
    let path: Vec<Layer<'_>> = match layers.personal {
        Some(layer) => vec![layer],
        None => layers.path.clone(),
    };
    let index = path.len() - 1;
    let layer = path[index];
    settings(layer, context)?;
    for (place, schema) in schemas(layer.configuration) {
        Schema::compile(schema)
            .map_err(|reason| Failure::new(Code::SchemaInvalid, format!("{place}: {reason}")))?;
    }
    let limits = limits(path.iter().map(|layer| layer.configuration));
    for (name, adoption) in adoptions(layer.configuration) {
        let package = adopted(name, adoption, layers.packages)?;
        if package.protocol() > context.protocol {
            return Err(Failure::new(
                Code::PackageInvalid,
                format!("{name}: written for protocol {}", package.protocol()),
            ));
        }
        if !package.plugins().is_empty() && (personal || !(context.approved)(&package.hash())) {
            return Err(Failure::new(
                Code::PackageUnapproved,
                format!("{name}: no approval for this layer"),
            ));
        }
        within(package, &limits)?;
        dependencies(name, package, &path)?;
        omitted(name, adoption, package)?;
    }
    effective(&path, index, layers.packages, !personal)?;
    if personal {
        return Ok(());
    }
    let resolution = resolve_path(&path, layers.packages)?;
    if let Some(conflict) = resolution
        .conflicts
        .iter()
        .find(|conflict| conflict.layer == layer.id)
    {
        return Err(Failure::new(
            Code::Loosens,
            format!("{}: it changes a value set above", conflict.pointer),
        ));
    }
    resolution.inconsistency().cloned().map_or(Ok(()), Err)
}

/// Judges `package.approved` of a package for the last layer of the path (`spec/plugins.md`,
/// rule 14).
///
/// # Errors
///
/// Returns `package-invalid` for a package written for a later protocol, or
/// `capability-forbidden` for requests beyond the limits of the layer.
pub fn judge_approval(path: &[Layer<'_>], package: &Package, protocol: u64) -> Result<(), Failure> {
    if package.protocol() > protocol {
        return Err(Failure::new(
            Code::PackageInvalid,
            format!(
                "{}: written for protocol {}",
                package.name(),
                package.protocol()
            ),
        ));
    }
    within(
        package,
        &limits(path.iter().map(|layer| layer.configuration)),
    )
}

fn settings(layer: Layer<'_>, context: &Context<'_>) -> Result<(), Failure> {
    let configuration = layer.configuration;
    let misplaced = |setting: &str| {
        let allowed = match (setting, context.standing) {
            (_, Standing::Personal) => false,
            ("reads", standing) => standing == Standing::Project,
            ("signatures", standing) => standing == Standing::Top,
            _ => true,
        };
        configuration.get(setting).is_some() && !allowed
    };
    if let Some(setting) = ["weight", "reads", "signatures", "capabilities", "sessions"]
        .into_iter()
        .find(|setting| misplaced(setting))
    {
        return Err(Failure::new(
            Code::SettingMisplaced,
            format!("/{setting}: not a setting of this layer"),
        ));
    }
    for (index, project) in configuration
        .get("reads")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let named = project.as_str().and_then(|text| text.parse::<Id>().ok());
        if !named.is_some_and(|project| project != layer.id && (context.claimed)(&project)) {
            return Err(Failure::new(
                Code::ReadsInvalid,
                format!("/reads/{index}: {project} is no other project with a claimed key"),
            ));
        }
    }
    Ok(())
}

/// The limits of a layer: the `capabilities` of the layers of its path, the top first, merged by
/// their directions (`spec/plugins.md`, rule 18).
fn limits<'a>(configurations: impl Iterator<Item = &'a Value>) -> Map<String, Value> {
    let mut limits = Map::new();
    for capabilities in configurations.filter_map(|configuration| configuration.get("capabilities"))
    {
        for (name, value) in capabilities.as_object().into_iter().flatten() {
            let direction = match name.as_str() {
                "hosts" | "paths" | "commands" | "env" => Direction::Subset,
                "memory" | "fuel" | "time" => Direction::Lower,
                _ => continue,
            };
            let taken = limits
                .get(name)
                .is_none_or(|upper| direction.allows(upper, value));
            if taken {
                limits.insert(name.clone(), value.clone());
            }
        }
    }
    limits
}

/// Whether every request of every plugin of a package stays within limits
/// (`spec/plugins.md`, rule 18).
fn within(package: &Package, limits: &Map<String, Value>) -> Result<(), Failure> {
    for (name, plugin) in package.plugins() {
        let requests = plugin.requests();
        let listed = |limit, entries, fits| outside(limits, limit, entries, fits);
        let field = |list: &str, key: &str| -> Vec<&str> {
            requests[list]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|entry| entry[key].as_str())
                .collect()
        };
        let programs: Vec<&str> = requests["commands"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(_, command)| command["argv"][0].as_str())
            .collect();
        let equal = |allowed: &str, entry: &str| allowed == entry;
        let below = |allowed: &str, entry: &str| {
            entry == allowed || entry.starts_with(&format!("{}/", allowed.trim_end_matches('/')))
        };
        let beyond = listed("hosts", field("hosts", "host"), &equal)
            .or_else(|| listed("paths", field("paths", "path"), &below))
            .or_else(|| listed("commands", programs, &equal))
            .or_else(|| listed("env", field("env", "name"), &equal))
            .map(str::to_owned)
            .or_else(|| {
                ["memory", "fuel", "time"].into_iter().find_map(|limit| {
                    let most = limits.get(limit)?.as_i64()?;
                    let wanted = requests[limit]["value"].as_i64()?;
                    (wanted > most).then(|| format!("{limit} {wanted}"))
                })
            });
        if let Some(beyond) = beyond {
            return Err(Failure::new(
                Code::CapabilityForbidden,
                format!(
                    "{}/{name}: requests {beyond} beyond the limits",
                    package.name()
                ),
            ));
        }
    }
    Ok(())
}

/// The first entry that no entry of the list `limit` of the limits allows; none where there is no
/// such list.
fn outside<'a>(
    limits: &Map<String, Value>,
    limit: &str,
    entries: Vec<&'a str>,
    fits: &dyn Fn(&str, &str) -> bool,
) -> Option<&'a str> {
    let allowed = limits.get(limit)?.as_array()?;
    entries.into_iter().find(|entry| {
        !allowed
            .iter()
            .filter_map(Value::as_str)
            .any(|allowed| fits(allowed, entry))
    })
}

/// Every dependency is adopted, by the nearest layer of the path that adopts it, in a compatible
/// version (`spec/plugins.md`, rule 10).
fn dependencies(name: &str, package: &Package, path: &[Layer<'_>]) -> Result<(), Failure> {
    for (dependency, least) in package.dependencies() {
        let adopted = path.iter().rev().find_map(|layer| {
            let adoption = layer.configuration.get("packages")?.get(dependency)?;
            adopted_hash(adoption)?;
            adoption["version"].as_str()
        });
        if !adopted.is_some_and(|version| compatible(version, least)) {
            return Err(Failure::new(
                Code::DependencyMissing,
                format!("{name}: needs {dependency} {least}"),
            ));
        }
    }
    Ok(())
}

/// The same major version and at least the version named; for a major version `0`, the same
/// minor version too.
fn compatible(version: &str, least: &str) -> bool {
    let parts = |text: &str| -> Option<(u64, u64, u64)> {
        let mut numbers = text.split('.').map(|part| part.parse::<u64>().ok());
        Some((numbers.next()??, numbers.next()??, numbers.next()??))
    };
    let (Some(version), Some(least)) = (parts(version), parts(least)) else {
        return false;
    };
    version.0 == least.0 && (least.0 != 0 || version.1 == least.1) && version >= least
}

#[cfg(test)]
mod tests {
    use super::compatible;

    #[test]
    fn compatible_versions_keep_the_major_version() {
        assert!(compatible("1.4.0", "1.2.3"));
        assert!(compatible("1.2.3", "1.2.3"));
        assert!(!compatible("1.2.2", "1.2.3"));
        assert!(!compatible("2.0.0", "1.2.3"));
        assert!(compatible("0.2.5", "0.2.1"));
        assert!(!compatible("0.3.0", "0.2.1"));
    }
}
