use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};

use jsonschema::{PatternOptions, Registry, Validator};
use serde_json::{Map, Value, json};

use crate::pattern::translate;

const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";
const FORBIDDEN: [&str; 7] = [
    "$id",
    "$anchor",
    "$dynamicRef",
    "$dynamicAnchor",
    "$recursiveRef",
    "$recursiveAnchor",
    "$vocabulary",
];
const BASE: &str = "urn:hone:schema";
const DATE: &str = "hone-date";
const TIME: &str = "hone-date-time";

/// A JSON Schema that follows the profile of `spec/data.md`, rule 22, compiled for evaluation by
/// rule 23: `pattern` with the meaning of I-Regexp, `format` asserting only `date` and
/// `date-time`.
pub struct Schema {
    document: Value,
    /// The place of every schema of `document` in the compiled form, by its place in `document`.
    places: BTreeMap<String, String>,
    compiled: Value,
    validator: Validator,
    conditions: Mutex<BTreeMap<String, Arc<Validator>>>,
}

impl std::fmt::Debug for Schema {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("Schema")
            .field(&self.document)
            .finish()
    }
}

impl Schema {
    /// Checks a schema against the profile and compiles it.
    ///
    /// # Errors
    ///
    /// Returns why the schema is outside the profile.
    pub fn compile(document: &Value) -> Result<Self, String> {
        if !jsonschema::draft202012::meta::is_valid(document) {
            return Err("the meta-schema of JSON Schema 2020-12 rejects it".to_owned());
        }
        let mut walk = Walk::default();
        walk.visit(document, &mut Vec::new())?;
        walk.check_references(document)?;
        walk.check_circles()?;
        let mut places = BTreeMap::new();
        let mut compiled = rewrite(document, "", "", &mut places)?;
        redirect(&mut compiled, &places);
        let validator = options()
            .build(&compiled)
            .map_err(|error| format!("it does not compile: {error}"))?;
        Ok(Self {
            document: document.clone(),
            places,
            compiled,
            validator,
            conditions: Mutex::default(),
        })
    }

    /// The schema as it was given.
    #[must_use]
    pub fn document(&self) -> &Value {
        &self.document
    }

    /// Whether a value conforms to the schema.
    #[must_use]
    pub fn is_valid(&self, value: &Value) -> bool {
        self.validator.is_valid(value)
    }

    /// The first mismatch of a value, with its place in the value, or none where it conforms.
    #[must_use]
    pub fn mismatch(&self, value: &Value) -> Option<String> {
        self.validator.iter_errors(value).next().map(|error| {
            match error.instance_path().to_string() {
                place if place.is_empty() => error.to_string(),
                place => format!("{place}: {error}"),
            }
        })
    }

    /// Whether a value conforms to the schema at a JSON Pointer into the schema.
    pub(crate) fn matches_at(&self, pointer: &str, value: &Value) -> bool {
        let Some(place) = self.places.get(pointer) else {
            return true;
        };
        let known = self
            .conditions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(place)
            .cloned();
        let validator = known.unwrap_or_else(|| {
            let registry = Registry::new()
                .add(BASE, self.compiled.clone())
                .and_then(|registry| registry.prepare())
                .expect("a compiled schema registers");
            let reference = json!({ "$ref": format!("{BASE}#{}", fragment(place)) });
            let validator = Arc::new(
                options()
                    .with_registry(&registry)
                    .build(&reference)
                    .expect("every schema of a compiled schema compiles"),
            );
            self.conditions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(place.clone(), Arc::clone(&validator));
            validator
        });
        validator.is_valid(value)
    }
}

fn options<'a>() -> jsonschema::ValidationOptions<'a> {
    jsonschema::draft202012::options()
        .should_validate_formats(true)
        .with_format(DATE, is_date)
        .with_format(TIME, is_time)
        .with_pattern_options(PatternOptions::regex())
}

/// What a keyword that holds schemas applies them to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// The value itself.
    Here,
    /// A member or an item of the value.
    Below,
    /// Nothing; the schemas are only there to be referred to.
    Nowhere,
}

/// The keywords of 2020-12 that hold one schema, a map of schemas, or a list of schemas.
pub(crate) fn single(keyword: &str) -> Option<Reach> {
    Some(match keyword {
        "additionalProperties"
        | "unevaluatedProperties"
        | "propertyNames"
        | "items"
        | "contains"
        | "unevaluatedItems" => Reach::Below,
        "not" | "if" | "then" | "else" => Reach::Here,
        "contentSchema" => Reach::Nowhere,
        _ => return None,
    })
}

pub(crate) fn map(keyword: &str) -> Option<Reach> {
    Some(match keyword {
        "properties" | "patternProperties" => Reach::Below,
        "dependentSchemas" => Reach::Here,
        "$defs" => Reach::Nowhere,
        _ => return None,
    })
}

pub(crate) fn list(keyword: &str) -> Option<Reach> {
    Some(match keyword {
        "prefixItems" => Reach::Below,
        "allOf" | "anyOf" | "oneOf" => Reach::Here,
        _ => return None,
    })
}

/// The schemas a schema holds, each with the tokens of its place below it and its reach.
pub(crate) fn children(schema: &Value) -> Vec<(Vec<String>, &Value, Reach)> {
    let Value::Object(keywords) = schema else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (keyword, value) in keywords {
        if let Some(reach) = single(keyword) {
            found.push((vec![keyword.clone()], value, reach));
        } else if let (Some(reach), Value::Object(entries)) = (map(keyword), value) {
            for (key, entry) in entries {
                found.push((vec![keyword.clone(), key.clone()], entry, reach));
            }
        } else if let (Some(reach), Value::Array(entries)) = (list(keyword), value) {
            for (index, entry) in entries.iter().enumerate() {
                found.push((vec![keyword.clone(), index.to_string()], entry, reach));
            }
        }
    }
    found
}

#[derive(Default)]
struct Walk {
    /// Every place of a schema, as a JSON Pointer.
    places: BTreeSet<String>,
    /// Every `$ref`: the place that holds it and its target.
    references: Vec<(String, String)>,
    /// Edges between places whose schemas apply to the same value.
    here: BTreeMap<String, Vec<String>>,
}

impl Walk {
    fn visit(&mut self, schema: &Value, tokens: &mut Vec<String>) -> Result<(), String> {
        let place = pointer(tokens);
        self.places.insert(place.clone());
        if let Value::Object(keywords) = schema {
            if let Some(forbidden) = FORBIDDEN.iter().find(|name| keywords.contains_key(**name)) {
                return Err(format!("{place}: the keyword `{forbidden}`"));
            }
            if keywords
                .get("$schema")
                .is_some_and(|dialect| dialect != DIALECT)
            {
                return Err(format!("{place}: `$schema` names another dialect"));
            }
            if let Some(reference) = keywords.get("$ref").and_then(Value::as_str) {
                let target = target(reference)
                    .ok_or_else(|| format!("{place}: `{reference}` refers outside the schema"))?;
                self.references.push((place.clone(), target));
            }
            if let Some(pattern) = keywords.get("pattern").and_then(Value::as_str) {
                translate(pattern).map_err(|reason| format!("{place}: {reason}"))?;
            }
            if let Some(Value::Object(patterns)) = keywords.get("patternProperties") {
                for pattern in patterns.keys() {
                    translate(pattern).map_err(|reason| format!("{place}: {reason}"))?;
                }
            }
        }
        for (below, child, reach) in children(schema) {
            if reach == Reach::Here {
                let mut target = tokens.clone();
                target.extend(below.iter().cloned());
                self.here
                    .entry(place.clone())
                    .or_default()
                    .push(pointer(&target));
            }
            let depth = tokens.len();
            tokens.extend(below);
            self.visit(child, tokens)?;
            tokens.truncate(depth);
        }
        Ok(())
    }

    fn check_references(&mut self, document: &Value) -> Result<(), String> {
        for (place, target) in &self.references {
            if !self.places.contains(target) {
                let named = document.pointer(target).is_some();
                return Err(format!(
                    "{place}: `#{target}` names {}",
                    if named { "no schema" } else { "nothing" }
                ));
            }
            self.here
                .entry(place.clone())
                .or_default()
                .push(target.clone());
        }
        Ok(())
    }

    /// A chain of `$ref` back to a schema, without a keyword that reads into the value, would
    /// never end (`spec/data.md`, rule 22.4).
    fn check_circles(&self) -> Result<(), String> {
        let mut done = BTreeSet::new();
        for start in self.here.keys() {
            let mut path = Vec::new();
            self.search(start, &mut path, &mut done)?;
        }
        Ok(())
    }

    fn search<'a>(
        &'a self,
        place: &'a String,
        path: &mut Vec<&'a String>,
        done: &mut BTreeSet<&'a String>,
    ) -> Result<(), String> {
        if path.contains(&place) {
            return Err(format!("{place}: a chain of `$ref` leads back to it"));
        }
        if done.contains(place) {
            return Ok(());
        }
        path.push(place);
        for next in self.here.get(place).into_iter().flatten() {
            self.search(next, path, done)?;
        }
        path.pop();
        done.insert(place);
        Ok(())
    }
}

/// The JSON Pointer a `$ref` of the profile names, decoded.
pub(crate) fn target(reference: &str) -> Option<String> {
    let fragment = reference.strip_prefix('#')?;
    let decoded = percent_decode(fragment)?;
    (decoded.is_empty() || decoded.starts_with('/')).then_some(decoded)
}

fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let high = char::from(rest.next()?).to_digit(16)?;
            let low = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// The fragment of a URI for a JSON Pointer, with every byte outside the unreserved characters
/// and `/` percent-encoded.
fn fragment(pointer: &str) -> String {
    let mut encoded = String::new();
    for byte in pointer.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

pub(crate) fn pointer(tokens: &[String]) -> String {
    tokens
        .iter()
        .map(|token| format!("/{}", escape(token)))
        .collect()
}

/// A token of a JSON Pointer for a key (RFC 6901).
pub(crate) fn escape(token: &str) -> String {
    token.replace('~', "~0").replace('/', "~1")
}

pub(crate) fn tokens(pointer: &str) -> Vec<String> {
    pointer
        .split('/')
        .skip(1)
        .map(|token| token.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// The schema for evaluation: patterns translated, `date` and `date-time` asserted by hone's
/// checks, every other format left out, and every `$ref` to the place of its target in it.
fn rewrite(
    schema: &Value,
    place: &str,
    compiled_place: &str,
    places: &mut BTreeMap<String, String>,
) -> Result<Value, String> {
    places.insert(place.to_owned(), compiled_place.to_owned());
    let Value::Object(keywords) = schema else {
        return Ok(schema.clone());
    };
    let mut result = Map::new();
    for (keyword, value) in keywords {
        let here = format!("{place}{}", pointer(std::slice::from_ref(keyword)));
        let rewritten = match (keyword.as_str(), value) {
            ("pattern", Value::String(pattern)) => Value::String(translate(pattern)?),
            ("format", Value::String(format)) => match format.as_str() {
                "date" => Value::String(DATE.to_owned()),
                "date-time" => Value::String(TIME.to_owned()),
                _ => continue,
            },
            (keyword, Value::Object(entries)) if map(keyword).is_some() => {
                let mut rewritten = Map::new();
                for (key, entry) in entries {
                    let compiled_key = if keyword == "patternProperties" {
                        translate(key)?
                    } else {
                        key.clone()
                    };
                    let compiled_here = format!(
                        "{compiled_place}{}",
                        pointer(&[keyword.to_owned(), compiled_key.clone()])
                    );
                    let entry_place = format!("{here}{}", pointer(std::slice::from_ref(key)));
                    rewritten.insert(
                        compiled_key,
                        rewrite(entry, &entry_place, &compiled_here, places)?,
                    );
                }
                Value::Object(rewritten)
            }
            (keyword, Value::Array(entries)) if list(keyword).is_some() => {
                let mut rewritten = Vec::new();
                for (index, entry) in entries.iter().enumerate() {
                    let suffix = format!("/{index}");
                    let compiled_here =
                        format!("{compiled_place}{}{suffix}", pointer(&[keyword.to_owned()]));
                    rewritten.push(rewrite(
                        entry,
                        &format!("{here}{suffix}"),
                        &compiled_here,
                        places,
                    )?);
                }
                Value::Array(rewritten)
            }
            (keyword, entry) if single(keyword).is_some() => {
                let compiled_here = format!("{compiled_place}{}", pointer(&[keyword.to_owned()]));
                rewrite(entry, &here, &compiled_here, places)?
            }
            _ => value.clone(),
        };
        result.insert(keyword.clone(), rewritten);
    }
    Ok(Value::Object(result))
}

/// Points every `$ref` of a compiled schema at the compiled place of its target.
fn redirect(compiled: &mut Value, places: &BTreeMap<String, String>) {
    match compiled {
        Value::Object(keywords) => {
            if let Some(Value::String(reference)) = keywords.get_mut("$ref")
                && let Some(place) = target(reference).and_then(|target| places.get(&target))
            {
                *reference = format!("#{}", fragment(place));
            }
            for value in keywords.values_mut() {
                redirect(value, places);
            }
        }
        Value::Array(entries) => entries.iter_mut().for_each(|entry| redirect(entry, places)),
        _ => {}
    }
}

/// A date of `spec/data.md`, rule 18: `YYYY-MM-DD` with a valid calendar day.
fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes[range.clone()]
            .iter()
            .all(u8::is_ascii_digit)
            .then(|| {
                text[range]
                    .parse::<u32>()
                    .expect("ASCII digits are a number")
            })
    };
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let (Some(year), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// A time of `spec/data.md`, rule 19: `YYYY-MM-DDTHH:MM:SS.sssZ` in UTC.
fn is_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let number = |range: std::ops::Range<usize>, most: u32| {
        bytes[range.clone()].iter().all(u8::is_ascii_digit)
            && text[range].parse::<u32>().is_ok_and(|value| value <= most)
    };
    text.is_ascii()
        && bytes.len() == 24
        && is_date(&text[..10])
        && bytes[10] == b'T'
        && number(11..13, 23)
        && bytes[13] == b':'
        && number(14..16, 59)
        && bytes[16] == b':'
        && number(17..19, 59)
        && bytes[19] == b'.'
        && number(20..23, 999)
        && bytes[23] == b'Z'
}
