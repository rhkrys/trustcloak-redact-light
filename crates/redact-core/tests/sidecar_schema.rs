//! The committed JSON Schema: freshness, fixture validation and the "no free text" guarantee.

mod common;

use common::{SCHEMA_PATH, fixture_value};
use redact_core::sidecar::{ID_PATTERN, SHA256_PATTERN, VERSION_PATTERN};
use serde_json::{Value, json};

fn committed_schema() -> Value {
    let text = std::fs::read_to_string(SCHEMA_PATH).expect("schema file is committed");
    serde_json::from_str(&text).expect("schema file is JSON")
}

#[test]
fn committed_schema_matches_generated_schema() {
    let committed = std::fs::read_to_string(SCHEMA_PATH).expect("schema file is committed");

    let generated = redact_core::sidecar::schema_json_pretty();

    assert_eq!(
        committed, generated,
        "schemas/sidecar.v1.schema.json is stale; run \
         `cargo run -p redact-core --example write-schema`"
    );
}

#[test]
fn fixture_validates_against_committed_schema() {
    let validator = jsonschema::validator_for(&committed_schema()).expect("schema compiles");

    let errors: Vec<String> = validator
        .iter_errors(&fixture_value())
        .map(|error| error.to_string())
        .collect();

    assert!(errors.is_empty(), "fixture violates schema: {errors:?}");
}

#[test]
fn schema_rejects_unknown_fields() {
    let validator = jsonschema::validator_for(&committed_schema()).expect("schema compiles");
    let mut value = fixture_value();
    value["tracks"][2]["text"] = json!("alice@example.com");

    assert!(!validator.is_valid(&value));
}

/// Property names that would suggest a place for recognised text or face data.
const FORBIDDEN_PROPERTY_NAMES: &[&str] = &[
    "text_content",
    "content",
    "value",
    "string",
    "label",
    "ocr",
    "recognised_text",
    "recognized_text",
    "transcript",
    "embedding",
    "embeddings",
    "descriptor",
    "features",
    "name",
    "note",
    "notes",
    "comment",
    "description",
    "thumbnail",
    "crop",
    "image",
];

/// The only string patterns the sidecar may use, with their exact maximum lengths.
fn allowed_patterns() -> [(&'static str, u64); 3] {
    [
        (SHA256_PATTERN, 64),
        (ID_PATTERN, 64),
        (VERSION_PATTERN, 32),
    ]
}

/// Keywords that would add subschemas this walker does not check.
const UNCHECKED_KEYWORDS: &[&str] = &[
    "not",
    "if",
    "then",
    "else",
    "patternProperties",
    "dependentSchemas",
    "propertyNames",
    "unevaluatedProperties",
    "unevaluatedItems",
    "contains",
];

/// Keywords that make a schema node say what it accepts.
const SHAPE_KEYWORDS: &[&str] = &["type", "$ref", "enum", "const", "oneOf", "anyOf"];

type Map = serde_json::Map<String, Value>;

fn has_type(map: &Map, wanted: &str) -> bool {
    match map.get("type") {
        Some(Value::String(kind)) => kind == wanted,
        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind == wanted),
        _ => false,
    }
}

fn check_string(map: &Map, path: &str, problems: &mut Vec<String>) {
    if map.contains_key("enum") || map.contains_key("const") {
        return;
    }
    let pattern = map.get("pattern").and_then(Value::as_str);
    let max_length = map.get("maxLength").and_then(Value::as_u64);
    let allowed = allowed_patterns()
        .iter()
        .any(|(allowed, max)| pattern == Some(allowed) && max_length == Some(*max));
    if !allowed {
        problems.push(format!(
            "{path}: string is not a closed set or an allowed identifier"
        ));
    }
}

fn check_array(map: &Map, path: &str, problems: &mut Vec<String>) {
    let tuple_len = map
        .get("prefixItems")
        .and_then(Value::as_array)
        .map(Vec::len);
    match tuple_len {
        Some(len) => {
            let len = u64::try_from(len).expect("fits");
            let fixed = map.get("minItems").and_then(Value::as_u64) == Some(len)
                && map.get("maxItems").and_then(Value::as_u64) == Some(len);
            if !fixed {
                problems.push(format!("{path}: tuple length is not fixed"));
            }
        }
        None => {
            let items_are_refs = map
                .get("items")
                .and_then(Value::as_object)
                .is_some_and(|items| items.contains_key("$ref"));
            if !items_are_refs {
                problems.push(format!("{path}: list items must be named object types"));
            }
        }
    }
}

fn check_node(node: &Value, path: &str, problems: &mut Vec<String>) {
    let Value::Object(map) = node else {
        problems.push(format!("{path}: boolean or non-object schema"));
        return;
    };
    if !SHAPE_KEYWORDS.iter().any(|key| map.contains_key(*key)) {
        problems.push(format!("{path}: schema accepts any value"));
    }
    for keyword in UNCHECKED_KEYWORDS {
        if map.contains_key(*keyword) {
            problems.push(format!("{path}: unchecked keyword `{keyword}`"));
        }
    }
    if has_type(map, "string") {
        check_string(map, path, problems);
    }
    if has_type(map, "array") {
        check_array(map, path, problems);
    }
    if has_type(map, "object") && map.get("additionalProperties") != Some(&Value::Bool(false)) {
        problems.push(format!("{path}: object accepts extra properties"));
    }
    if let Some(Value::Object(properties)) = map.get("properties") {
        for (name, child) in properties {
            if FORBIDDEN_PROPERTY_NAMES.contains(&name.as_str()) {
                problems.push(format!("{path}: forbidden property name `{name}`"));
            }
            check_node(child, &format!("{path}/properties/{name}"), problems);
        }
    }
    for single in ["items"] {
        if let Some(child) = map.get(single) {
            check_node(child, &format!("{path}/{single}"), problems);
        }
    }
    for list in ["prefixItems", "oneOf", "anyOf", "allOf"] {
        if let Some(Value::Array(children)) = map.get(list) {
            for (index, child) in children.iter().enumerate() {
                check_node(child, &format!("{path}/{list}/{index}"), problems);
            }
        }
    }
}

fn walk_schema(schema: &Value) -> Vec<String> {
    let mut problems = Vec::new();
    check_node(schema, "#", &mut problems);
    if let Some(Value::Object(defs)) = schema.get("$defs") {
        for (name, def) in defs {
            check_node(def, &format!("#/$defs/{name}"), &mut problems);
        }
    }
    problems
}

#[test]
fn schema_has_no_field_able_to_hold_recognised_text_or_embeddings() {
    let problems = walk_schema(&redact_core::sidecar::json_schema());

    assert!(problems.is_empty(), "schema problems: {problems:#?}");
}

#[test]
fn walker_catches_free_text_any_values_and_open_objects() {
    let bad = json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "free": { "type": "string" },
            "lookalike": { "type": "string", "pattern": "^.*$", "maxLength": 64 },
            "anything": {},
            "yes": true,
            "vector": { "type": "array", "items": { "type": "number" } },
            "open": { "type": "object" }
        }
    });

    let problems = walk_schema(&bad);

    assert_eq!(problems.len(), 6, "{problems:#?}");
}

#[test]
fn keyframe_is_a_fixed_six_value_tuple() {
    let schema = redact_core::sidecar::json_schema();

    let keyframe = &schema["$defs"]["Keyframe"];

    assert_eq!(keyframe["prefixItems"].as_array().map(Vec::len), Some(6));
    assert_eq!(keyframe["maxItems"], json!(6));
}
