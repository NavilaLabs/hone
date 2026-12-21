// The standard gates that call language plugins (spec/gates.md of the tag design-1, items 20 and 21):
// `module-anchors-resolve` and `public-api-has-decision`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use hone_protocol::canonical_json;
use serde_json::{Value, json};

use super::{Scope, TicketCall, id_list};
use crate::anchor;
use crate::finding::{Code, Finding};
use crate::host::LanguageCall;
use crate::log;

// The public API of a file: per symbol, its entries in the projection of spec/plugins.md item
// 34, each as canonical JSON.
type Api = BTreeMap<String, BTreeSet<String>>;

// One anchor to check: the artifact's path, the pointer of the anchor, its kind and reference.
struct Anchor<'a> {
    artifact: &'a str,
    pointer: String,
    kind: &'a str,
    reference: &'a str,
}

impl Scope<'_> {
    pub(super) fn module_anchors_resolve(
        &self,
        params: &Value,
        call: &TicketCall<'_>,
    ) -> Vec<Finding> {
        let kind = params["kind"].as_str().unwrap_or("module");
        let root = call.host.project_root();
        let languages = languages(self.config);
        let mut findings = Vec::new();
        // Per language plugin: the anchors whose symbols it resolves.
        let mut batches: BTreeMap<&str, Vec<(Anchor<'_>, &str, &str)>> = BTreeMap::new();
        for anchor in self.anchors_of_kind(kind) {
            let problem = |level: fn(Code, String) -> Finding, code: Code, message: String| {
                level(code, message)
                    .at_path(anchor.artifact)
                    .at_pointer(&anchor.pointer)
            };
            let reference = anchor.reference;
            if reference
                .split('#')
                .next()
                .unwrap_or_default()
                .contains(':')
            {
                findings.push(problem(
                    Finding::warning,
                    Code::OtherRepository,
                    format!(
                        "`{reference}` lies in another repository, which this check cannot see"
                    ),
                ));
                continue;
            }
            match anchor.kind {
                "path" => {
                    if !exists_below(root, reference.trim_end_matches('/'), false) {
                        findings.push(problem(
                            Finding::error,
                            Code::AnchorMissing,
                            format!("no file or directory `{reference}`"),
                        ));
                    }
                }
                "glob" => {
                    if !glob_matches(root, reference) {
                        findings.push(problem(
                            Finding::error,
                            Code::AnchorMissing,
                            format!("no file matches `{reference}`"),
                        ));
                    }
                }
                "symbol" => {
                    let (file, symbol) = reference.split_once('#').unwrap_or((reference, ""));
                    if !exists_below(root, file, true) {
                        findings.push(problem(
                            Finding::error,
                            Code::AnchorMissing,
                            format!("no file `{file}`"),
                        ));
                    } else if symbol.is_empty() {
                        // `path#` without a symbol names only the file, which exists.
                    } else if let Some(plugin) = language_of(&languages, file) {
                        batches
                            .entry(plugin)
                            .or_default()
                            .push((anchor, file, symbol));
                    } else {
                        findings.push(problem(
                            Finding::warning,
                            Code::SymbolUnchecked,
                            format!("`{symbol}` in `{file}` is not checked: no language plugin handles the file"),
                        ));
                    }
                }
                _ => {}
            }
        }
        for (plugin, anchors) in batches {
            let symbols: Vec<Value> = anchors
                .iter()
                .map(|(_, path, symbol)| json!({ "path": path, "symbol": symbol }))
                .collect();
            let input = json!({ "protocol": 1, "state": "project", "symbols": symbols });
            let results = match call.host.language(
                self.config,
                plugin,
                LanguageCall::Resolve,
                &input,
                anchors.len(),
            ) {
                Ok(results) => results,
                Err(failed) => {
                    findings.push(failed);
                    continue;
                }
            };
            for ((anchor, file, symbol), result) in anchors.iter().zip(results) {
                let finding = match result["status"].as_str() {
                    Some("missing") => Finding::error(
                        Code::SymbolMissing,
                        format!("no symbol `{symbol}` in `{file}`"),
                    ),
                    Some("unparsable") => Finding::error(
                        Code::Unparsable,
                        format!(
                            "`{file}`: {}",
                            result["message"].as_str().unwrap_or_default()
                        ),
                    ),
                    _ => continue,
                };
                findings.push(finding.at_path(anchor.artifact).at_pointer(&anchor.pointer));
            }
        }
        findings
    }

    pub(super) fn public_api_has_decision(
        &self,
        params: &Value,
        call: &TicketCall<'_>,
    ) -> Vec<Finding> {
        let Some(changed) = call.changed_paths else {
            return vec![Finding::error(
                Code::ChangedPathsMissing,
                "the caller supplied no changed paths",
            )];
        };
        let Some(base) = call.host.base() else {
            return vec![Finding::error(
                Code::BaseMissing,
                "the caller supplied no base state to compare the public API with",
            )];
        };
        let root = call.host.project_root();
        let anchored = params["anchored"].as_str().unwrap_or_default();
        let binding = params["binding"].as_str().unwrap_or_default();
        let languages = languages(self.config);
        let mut findings = Vec::new();
        // Per changed file: the IDs of the anchored artifacts whose anchors hit it.
        let mut hits: Vec<(&str, Vec<&str>)> = Vec::new();
        for path in changed.iter().filter(|path| !path.contains(':')) {
            let ids: Vec<&str> = self
                .artifacts()
                .filter(|(_, artifact)| artifact.type_name() == Some(anchored))
                .filter(|(_, artifact)| {
                    artifact
                        .content
                        .data
                        .get("anchors")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .any(|anchor| anchor::hits(anchor, path))
                })
                .filter_map(|(_, artifact)| artifact.id())
                .collect();
            if !ids.is_empty() {
                hits.push((path, ids));
            }
        }
        let mut by_plugin: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (index, (path, _)) in hits.iter().enumerate() {
            match language_of(&languages, path) {
                Some(plugin) => by_plugin.entry(plugin).or_default().push(index),
                None => findings.push(
                    Finding::warning(
                        Code::ApiUnchecked,
                        format!("the public API of `{path}` is not checked: no language plugin handles the file"),
                    )
                    .at_path(path),
                ),
            }
        }
        for (plugin, indices) in by_plugin {
            let paths: Vec<&str> = indices.iter().map(|index| hits[*index].0).collect();
            let checked = match self.public_api(call, plugin, "project", root, &paths) {
                Ok(apis) => apis,
                Err(failed) => {
                    findings.push(failed);
                    continue;
                }
            };
            let base_apis = match self.public_api(call, plugin, "base", base, &paths) {
                Ok(apis) => apis,
                Err(failed) => {
                    findings.push(failed);
                    continue;
                }
            };
            for ((index, now), before) in indices.iter().zip(checked).zip(base_apis) {
                let (path, ids) = &hits[*index];
                let now = match now {
                    Ok(symbols) => symbols,
                    Err(message) => {
                        findings.push(Finding::error(Code::Unparsable, message).at_path(path));
                        continue;
                    }
                };
                // A base that does not parse counts as an empty API: every public item is new.
                let before = before.unwrap_or_default();
                if now == before {
                    continue;
                }
                let unbound: Vec<&str> = ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        !self.artifacts().any(|(candidate_index, candidate)| {
                            candidate.type_name() == Some(binding)
                                && id_list(candidate, "affects").any(|target| target == *id)
                                && self.effectively_binding(candidate_index)
                        })
                    })
                    .collect();
                if !unbound.is_empty() {
                    findings.push(
                        Finding::error(
                            Code::PublicApiUnbound,
                            format!(
                                "the public API changed ({}) without a binding `{binding}` that affects {}",
                                difference(&now, &before),
                                unbound.join(", ")
                            ),
                        )
                        .at_path(path),
                    );
                }
            }
        }
        findings
    }

    // The public API of every path in `state`, one entry per path: the API, or the message of a
    // file that does not parse. A file missing in the state has an empty API and is not
    // passed to the plugin.
    fn public_api(
        &self,
        call: &TicketCall<'_>,
        plugin: &str,
        state: &str,
        root: &Path,
        paths: &[&str],
    ) -> Result<Vec<Result<Api, String>>, Finding> {
        let present: Vec<&str> = paths
            .iter()
            .copied()
            .filter(|path| exists_below(root, path, true))
            .collect();
        let mut apis: BTreeMap<&str, Result<Api, String>> = BTreeMap::new();
        if !present.is_empty() {
            let input = json!({ "protocol": 1, "state": state, "paths": present });
            let results = call.host.language(
                self.config,
                plugin,
                LanguageCall::PublicApi,
                &input,
                present.len(),
            )?;
            for (path, result) in present.iter().zip(results) {
                let api = if result["status"] == "ok" {
                    let mut api = Api::new();
                    let entries = result["symbols"].as_array().into_iter().flatten();
                    for (symbol, projected) in entries.filter_map(project) {
                        api.entry(symbol).or_default().insert(projected);
                    }
                    Ok(api)
                } else {
                    Err(format!(
                        "`{path}`: {}",
                        result["message"].as_str().unwrap_or_default()
                    ))
                };
                apis.insert(path, api);
            }
        }
        Ok(paths
            .iter()
            .map(|path| apis.remove(path).unwrap_or_else(|| Ok(Api::new())))
            .collect())
    }

    fn anchors_of_kind<'s>(&'s self, kind: &str) -> Vec<Anchor<'s>> {
        let mut anchors = Vec::new();
        for (_, artifact) in self.artifacts() {
            if artifact.type_name() != Some(kind) {
                continue;
            }
            let data = &artifact.content.data;
            let listed = data
                .get("anchors")
                .and_then(Value::as_array)
                .into_iter()
                .flatten();
            for (index, anchor) in listed.enumerate() {
                if let (Some(kind), Some(reference)) =
                    (anchor["kind"].as_str(), anchor["ref"].as_str())
                {
                    anchors.push(Anchor {
                        artifact: &artifact.path,
                        pointer: format!("/anchors/{index}"),
                        kind,
                        reference,
                    });
                }
            }
            if let Some(reference) = data
                .get("interface")
                .and_then(|interface| interface.get("code"))
                .and_then(Value::as_str)
            {
                anchors.push(Anchor {
                    artifact: &artifact.path,
                    pointer: "/interface/code".into(),
                    kind: "symbol",
                    reference,
                });
            }
        }
        anchors
    }
}

// The language plugins of the configuration by extension.
pub(crate) fn languages(config: &Value) -> BTreeMap<String, &str> {
    let mut map = BTreeMap::new();
    for (name, plugin) in config["plugins"].as_object().into_iter().flatten() {
        for extension in plugin["language"]["extensions"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(extension) = extension.as_str() {
                map.insert(extension.to_owned(), name.as_str());
            }
        }
    }
    map
}

pub(crate) fn language_of<'c>(
    languages: &BTreeMap<String, &'c str>,
    path: &str,
) -> Option<&'c str> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (_, extension) = name.rsplit_once('.')?;
    languages.get(&extension.to_lowercase()).copied()
}

// A path of the untrusted checked state: relative, without `..`, and below the root after
// following symbolic links.
fn exists_below(root: &Path, relative: &str, file: bool) -> bool {
    let relative = Path::new(relative);
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return false;
    }
    let Ok(canonical) = root.join(relative).canonicalize() else {
        return false;
    };
    log::below(&canonical, root) && (!file || canonical.is_file())
}

// Walks only below the pattern's literal prefix, and follows no symbolic link to a directory.
fn glob_matches(root: &Path, pattern: &str) -> bool {
    let segments: Vec<&str> = pattern.split('/').collect();
    let literal = segments
        .iter()
        .take_while(|segment| !segment.contains(['*', '?']))
        .count()
        .min(segments.len().saturating_sub(1));
    let prefix = segments[..literal].join("/");
    if !prefix.is_empty() && !exists_below(root, &prefix, false) {
        return false;
    }
    let mut files = Vec::new();
    walk(root, &prefix, &mut files);
    files.iter().any(|file| anchor::glob_matches(pattern, file))
}

fn walk(root: &Path, relative: &str, files: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(root.join(relative)) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let path = if relative.is_empty() {
            name
        } else {
            format!("{relative}/{name}")
        };
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(root, &path, files),
            Ok(kind) if kind.is_file() => files.push(path),
            _ => {}
        }
    }
}

// The symbol of `entry` and the entry without what the comparison ignores: the line, the text,
// `extra`, parameter defaults, and the names of positional parameters. `modifiers` and
// `attributes` are sets.
fn project(entry: &Value) -> Option<(String, String)> {
    let mut entry = entry.as_object()?.clone();
    let symbol = entry.get("symbol")?.as_str()?.to_owned();
    for ignored in ["line", "text", "extra"] {
        entry.remove(ignored);
    }
    for set in ["modifiers", "attributes"] {
        if let Some(Value::Array(items)) = entry.get_mut(set) {
            items.sort_by(|left, right| left.as_str().cmp(&right.as_str()));
        }
    }
    if let Some(Value::Array(parameters)) = entry.get_mut("parameters") {
        for parameter in parameters.iter_mut().filter_map(Value::as_object_mut) {
            parameter.remove("default");
            if parameter.get("passing").and_then(Value::as_str) == Some("positional") {
                parameter.remove("name");
            }
        }
    }
    Some((symbol, canonical_json(&Value::Object(entry))))
}

fn difference(checked: &Api, base: &Api) -> String {
    let symbols: BTreeSet<&String> = checked.keys().chain(base.keys()).collect();
    symbols
        .into_iter()
        .filter_map(|symbol| match (checked.get(symbol), base.get(symbol)) {
            (Some(_), None) => Some(format!("`{symbol}` added")),
            (None, Some(_)) => Some(format!("`{symbol}` removed")),
            (Some(now), Some(before)) if now != before => Some(format!("`{symbol}` changed")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Api, difference, project};

    fn api(entries: &[serde_json::Value]) -> Api {
        let mut api = Api::new();
        for (symbol, projected) in entries.iter().filter_map(project) {
            api.entry(symbol).or_default().insert(projected);
        }
        api
    }

    #[test]
    fn the_projection_keeps_only_what_callers_depend_on() {
        let base = json!({ "symbol": "pay", "kind": "function", "modifiers": ["async", "const"], "parameters": [
            { "name": "amount", "passing": "positional", "default": "1" },
            { "name": "note", "passing": "both" }
        ], "line": 1, "text": "a", "extra": { "doc": "a" } });
        let moved = json!({ "symbol": "pay", "kind": "function", "modifiers": ["const", "async"], "parameters": [
            { "name": "sum", "passing": "positional", "default": "2" },
            { "name": "note", "passing": "both" }
        ], "line": 9, "text": "b", "extra": { "doc": "b" } });
        let renamed = json!({ "symbol": "pay", "kind": "function", "modifiers": ["async", "const"], "parameters": [
            { "name": "amount", "passing": "positional" },
            { "name": "memo", "passing": "both" }
        ], "line": 1, "text": "a" });
        assert_eq!(project(&base), project(&moved));
        assert_ne!(project(&base), project(&renamed));
    }

    #[test]
    fn the_message_names_added_removed_and_changed_symbols() {
        let before = api(&[
            json!({ "symbol": "Fee.add", "kind": "method", "line": 1, "text": "" }),
            json!({ "symbol": "Fee.of", "kind": "method", "line": 2, "text": "" }),
            json!({ "symbol": "Fee", "kind": "class", "line": 3, "text": "" }),
        ]);
        let now = api(&[
            json!({ "symbol": "Fee.add", "kind": "method", "static": true, "line": 1, "text": "" }),
            json!({ "symbol": "Fee.new", "kind": "method", "line": 2, "text": "" }),
            json!({ "symbol": "Fee", "kind": "class", "line": 4, "text": "" }),
        ]);
        assert_eq!(
            difference(&now, &before),
            "`Fee.add` changed, `Fee.new` added, `Fee.of` removed"
        );
    }
}
