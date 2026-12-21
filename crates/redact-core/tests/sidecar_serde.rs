//! Serde behaviour of the sidecar: round trips, defaults and rejected input.

mod common;

use common::{FIXTURE, fixture_value, keyframe, sample_sidecar};
use redact_core::sidecar::{
    Decision, DecisionSource, EntityType, Sidecar, Track, TrackClass, TrackId,
};
use serde_json::{Value, json};

fn parse(value: &Value) -> Result<Sidecar, redact_core::sidecar::SidecarError> {
    Sidecar::from_json(&value.to_string())
}

#[test]
fn sample_sidecar_round_trips_through_json() {
    let original = sample_sidecar();

    let json = original.to_json_pretty().expect("serializes");
    let restored = Sidecar::from_json(&json).expect("deserializes");

    assert_eq!(restored, original);
}

#[test]
fn fixture_round_trips_through_json() {
    let parsed = Sidecar::from_json(FIXTURE).expect("fixture parses");

    let restored =
        Sidecar::from_json(&parsed.to_json_pretty().expect("serializes")).expect("re-parses");

    assert_eq!(restored, parsed);
    assert_eq!(parsed.header().schema_version(), 1);
    assert_eq!(parsed.tracks().len(), 4);
    assert_eq!(parsed.revisions().len(), 1);
}

#[test]
fn decision_defaults_to_blur() {
    assert_eq!(Decision::default(), Decision::Blur);
    assert_eq!(DecisionSource::default(), DecisionSource::Auto);

    let track = Track::detected(
        TrackId::new(9),
        TrackClass::Face,
        None,
        vec![keyframe(0, 0.5)],
    )
    .expect("valid track");
    assert_eq!(track.decision(), Decision::Blur);
    assert_eq!(track.decision_source(), DecisionSource::Auto);
}

#[test]
fn missing_decision_in_json_means_blur() {
    let sidecar = Sidecar::from_json(FIXTURE).expect("fixture parses");

    let track = &sidecar.tracks()[1];

    assert_eq!(track.id(), TrackId::new(2));
    assert_eq!(track.decision(), Decision::Blur);
    assert_eq!(track.decision_source(), DecisionSource::Auto);
}

#[test]
fn rejects_unknown_field_at_top_level() {
    let mut value = fixture_value();
    value["notes"] = json!("anything");

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_unknown_field_in_header_source_and_settings() {
    for pointer in [
        "/header",
        "/header/source",
        "/header/settings",
        "/header/models/0",
    ] {
        let mut value = fixture_value();
        value
            .pointer_mut(pointer)
            .and_then(Value::as_object_mut)
            .expect("object exists")
            .insert("extra".into(), json!(1));

        assert!(parse(&value).is_err(), "extra field accepted at {pointer}");
    }
}

#[test]
fn rejects_recognised_text_smuggled_into_a_track() {
    let mut value = fixture_value();
    value["tracks"][2]["text"] = json!("alice@example.com");

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_face_embedding_smuggled_into_a_track() {
    let mut value = fixture_value();
    value["tracks"][0]["embedding"] = json!([0.1, 0.2, 0.3]);

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_extra_values_in_a_keyframe() {
    let mut value = fixture_value();
    value["tracks"][0]["keyframes"][0] = json!([0, 1.0, 1.0, 1.0, 1.0, 0.9, 42]);

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_unknown_field_in_a_revision_edit() {
    let mut value = fixture_value();
    value["revisions"][0]["edits"][0]["text"] = json!("secret");

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_unsupported_schema_version() {
    let mut value = fixture_value();
    value["header"]["schema_version"] = json!(2);

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_invalid_identifiers_and_hashes() {
    let cases = [
        ("/header/source/sha256", json!("not-a-hash")),
        ("/header/app_version", json!("alice@example.com")),
        ("/header/models/0/id", json!("Has Spaces")),
        ("/header/settings/profile", json!("")),
        ("/header/source/rotation", json!(45)),
    ];
    for (pointer, bad) in cases {
        let mut value = fixture_value();
        *value.pointer_mut(pointer).expect("field exists") = bad;

        assert!(parse(&value).is_err(), "bad value accepted at {pointer}");
    }
}

#[test]
fn rejects_automatic_keep() {
    let mut value = fixture_value();
    value["tracks"][1]["decision"] = json!("keep");

    assert!(
        parse(&value).is_err(),
        "auto source must never keep a track"
    );
}

#[test]
fn rejects_creator_mark_on_a_non_face_track() {
    let mut value = fixture_value();
    value["tracks"][3]["decision"] = json!("keep");
    value["tracks"][3]["decision_source"] = json!("creator_mark");

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_entity_type_on_a_non_text_pii_track() {
    let mut value = fixture_value();
    value["tracks"][0]["entity_type"] = json!("EMAIL");

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_bad_keyframes() {
    let cases = [
        json!([[0, 1.0, 1.0, 1.0, 1.0, 1.5]]),
        json!([[0, 1.0, 1.0, 0.0, 1.0, 0.5]]),
        json!([[5, 1.0, 1.0, 1.0, 1.0, 0.5], [5, 1.0, 1.0, 1.0, 1.0, 0.5]]),
        json!([]),
    ];
    for keyframes in cases {
        let mut value = fixture_value();
        value["tracks"][1]["keyframes"] = keyframes.clone();

        assert!(
            parse(&value).is_err(),
            "bad keyframes accepted: {keyframes}"
        );
    }
}

#[test]
fn rejects_confidence_range_that_does_not_match_keyframes() {
    let mut value = fixture_value();
    value["tracks"][0]["max_confidence"] = json!(0.99);

    assert!(parse(&value).is_err());
}

#[test]
fn rejects_duplicate_track_ids() {
    let mut value = fixture_value();
    value["tracks"][1]["id"] = json!(1);

    assert!(parse(&value).is_err());
}

#[test]
fn entity_types_use_upper_snake_case() {
    let names: Vec<Value> = [
        EntityType::Email,
        EntityType::Phone,
        EntityType::Card,
        EntityType::Iban,
        EntityType::Ip,
        EntityType::UrlToken,
        EntityType::ApiKey,
        EntityType::Address,
        EntityType::PersonName,
    ]
    .iter()
    .map(|entity| serde_json::to_value(entity).expect("serializes"))
    .collect();

    assert_eq!(
        names,
        vec![
            json!("EMAIL"),
            json!("PHONE"),
            json!("CARD"),
            json!("IBAN"),
            json!("IP"),
            json!("URL_TOKEN"),
            json!("API_KEY"),
            json!("ADDRESS"),
            json!("PERSON_NAME"),
        ]
    );
}
