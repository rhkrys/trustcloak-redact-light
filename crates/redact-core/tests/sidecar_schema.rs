//! The committed JSON Schema: freshness, fixture validation and the "no free text" guarantee.

mod common;

use common::{SCHEMA_PATH, fixture_value};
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

/// Longest string any identifier field may hold.
const MAX_IDENTIFIER_LENGTH: u64 = 64;

fn visit(node: &Value, path: &str, problems: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            check_schema_node(map, path, problems);
            for (key, child) in map {
                visit(child, &format!("{path}/{key}"), problems);
            }
        }
        Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                visit(child, &format!("{path}/{index}"), problems);
            }
        }
        _ => {}
    }
}

fn has_type(map: &serde_json::Map<String, Value>, wanted: &str) -> bool {
    match map.get("type") {
        Some(Value::String(kind)) => kind == wanted,
        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind == wanted),
        _ => false,
    }
}

fn check_schema_node(map: &serde_json::Map<String, Value>, path: &str, problems: &mut Vec<String>) {
    if has_type(map, "string") {
        let closed_set = map.contains_key("enum") || map.contains_key("const");
        let short_pattern = map.contains_key("pattern")
            && map
                .get("maxLength")
                .and_then(Value::as_u64)
                .is_some_and(|max| max <= MAX_IDENTIFIER_LENGTH);
        if !closed_set && !short_pattern {
            problems.push(format!("{path}: free-form string"));
        }
    }
    if has_type(map, "object") && map.get("additionalProperties") != Some(&Value::Bool(false)) {
        problems.push(format!("{path}: object accepts extra properties"));
    }
    if has_type(map, "array") && !map.contains_key("prefixItems") {
        let items_are_numbers = map
            .get("items")
            .and_then(Value::as_object)
            .is_some_and(|items| has_type(items, "number") || has_type(items, "integer"));
        if items_are_numbers {
            problems.push(format!(
                "{path}: unbounded number array (could hold an embedding)"
            ));
        }
    }
    if let Some(Value::Object(properties)) = map.get("properties") {
        for name in properties.keys() {
            if FORBIDDEN_PROPERTY_NAMES.contains(&name.as_str()) {
                problems.push(format!("{path}: forbidden property name `{name}`"));
            }
        }
    }
}

#[test]
fn schema_has_no_field_able_to_hold_recognised_text_or_embeddings() {
    let schema = redact_core::sidecar::json_schema();
    let mut problems = Vec::new();

    visit(&schema, "#", &mut problems);

    assert!(problems.is_empty(), "schema problems: {problems:#?}");
}

#[test]
fn keyframe_is_a_fixed_six_value_tuple() {
    let schema = redact_core::sidecar::json_schema();

    let keyframe = &schema["$defs"]["Keyframe"];

    assert_eq!(keyframe["prefixItems"].as_array().map(Vec::len), Some(6));
    assert_eq!(keyframe["maxItems"], json!(6));
}
