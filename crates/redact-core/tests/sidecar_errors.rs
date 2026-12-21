//! Sidecar errors never echo input, are comparable, and name the right problem.

mod common;

use common::{conf, fixture_value, keyframe, sample_sidecar};
use redact_core::sidecar::{
    Decision, DecisionSource, JsonCategory, Keyframe, Sidecar, SidecarError, Track, TrackClass,
    TrackId,
};
use serde_json::{Value, json};

const SENTINEL: &str = "SENTINEL_q7Zx_alice@example.com";
const SENTINEL_NUMBER: u64 = 987_654_321;

fn parse(value: &Value) -> Result<Sidecar, SidecarError> {
    Sidecar::from_json(&value.to_string())
}

/// Sets (or adds) the field at `pointer`.
fn set_field(value: &mut Value, pointer: &str, new: Value) {
    let (parent, key) = pointer.rsplit_once('/').expect("pointer has a parent");
    value
        .pointer_mut(parent)
        .and_then(Value::as_object_mut)
        .expect("parent object exists")
        .insert(key.to_owned(), new);
}

fn assert_hidden(error: &SidecarError, secret: &str, place: &str) {
    let shown = error.to_string();
    let debug = format!("{error:?}");
    assert!(
        !shown.contains(secret),
        "Display leaks input at {place}: {shown}"
    );
    assert!(
        !debug.contains(secret),
        "Debug leaks input at {place}: {debug}"
    );
}

/// Every field whose JSON value is (or could be sent as) a string.
const STRING_POSITIONS: &[&str] = &[
    "/header/schema_version",
    "/header/app_version",
    "/header/source/sha256",
    "/header/source/duration_ms",
    "/header/source/fps/num",
    "/header/source/width",
    "/header/source/rotation",
    "/header/settings/profile",
    "/header/settings/faces",
    "/header/settings/text",
    "/header/settings/face_min_confidence",
    "/header/settings/hold_frames",
    "/header/models/0/id",
    "/header/models/0/version",
    "/header/models/0/sha256",
    "/tracks/0/id",
    "/tracks/0/class",
    "/tracks/0/decision",
    "/tracks/0/decision_source",
    "/tracks/0/min_confidence",
    "/tracks/0/keyframes/0/0",
    "/tracks/0/keyframes/0/1",
    "/tracks/0/keyframes/0/5",
    "/tracks/2/entity_type",
    "/revisions/0/number",
    "/revisions/0/created_at_unix_ms",
    "/revisions/0/edits/0/op",
    "/revisions/0/edits/0/track",
    "/revisions/0/edits/1/decision",
];

#[test]
fn string_values_never_appear_in_errors() {
    for pointer in STRING_POSITIONS {
        let mut value = fixture_value();
        *value.pointer_mut(pointer).expect("field exists") = json!(SENTINEL);

        let error = parse(&value).expect_err("sentinel must be rejected");

        assert_hidden(&error, SENTINEL, pointer);
        assert!(
            matches!(error, SidecarError::Json { .. }),
            "{pointer}: {error:?}"
        );
    }
}

#[test]
fn unknown_keys_never_appear_in_errors() {
    for pointer in [
        "",
        "/header",
        "/header/source",
        "/header/settings",
        "/tracks/0",
        "/revisions/0",
        "/revisions/0/edits/0",
    ] {
        let mut value = fixture_value();
        let target = if pointer.is_empty() {
            &mut value
        } else {
            value.pointer_mut(pointer).expect("object exists")
        };
        target
            .as_object_mut()
            .expect("object")
            .insert(SENTINEL.into(), json!(1));

        let error = parse(&value).expect_err("unknown key must be rejected");

        assert_hidden(&error, SENTINEL, pointer);
    }
}

#[test]
fn rejected_numbers_never_appear_in_errors() {
    let secret = SENTINEL_NUMBER.to_string();
    for pointer in [
        "/header/schema_version",
        "/header/source/rotation",
        "/revisions/0/number",
        "/header/settings/hold_frames",
    ] {
        let mut value = fixture_value();
        *value.pointer_mut(pointer).expect("field exists") = json!(SENTINEL_NUMBER);

        let error = parse(&value).expect_err("number must be rejected");

        assert_hidden(&error, &secret, pointer);
    }
}

#[test]
fn syntax_errors_report_only_position_and_category() {
    let error = Sidecar::from_json(&format!("{{\"header\": {SENTINEL}}}")).expect_err("bad JSON");

    assert_hidden(&error, SENTINEL, "syntax");
    assert!(matches!(error, SidecarError::Json { .. }), "{error:?}");
    assert!(matches!(
        error,
        SidecarError::Json {
            category: JsonCategory::Syntax,
            line: 1,
            ..
        }
    ));
}

#[test]
fn errors_are_clone_and_comparable() {
    let error = parse(&json!({})).expect_err("empty object is not a sidecar");

    assert_eq!(error.clone(), error);
    assert_ne!(error, SidecarError::InvalidSha256);
}

#[test]
fn cross_field_problems_in_files_get_precise_errors() {
    let cases: Vec<(&str, Value, SidecarError)> = vec![
        (
            "/tracks/1/id",
            json!(1),
            SidecarError::DuplicateTrackId(TrackId::new(1)),
        ),
        (
            "/tracks/1/decision",
            json!("keep"),
            SidecarError::AutoKeepNotAllowed(TrackId::new(2)),
        ),
        (
            "/tracks/2/class",
            json!("face"),
            SidecarError::EntityTypeNotAllowed(TrackId::new(3)),
        ),
        (
            "/tracks/0/max_confidence",
            json!(0.99),
            SidecarError::ConfidenceRangeMismatch(TrackId::new(1)),
        ),
        (
            "/revisions/0/number",
            json!(2),
            SidecarError::RevisionOutOfOrder,
        ),
        (
            "/revisions/0/edits/0/track",
            json!(42),
            SidecarError::UnknownTrack(TrackId::new(42)),
        ),
    ];
    for (pointer, bad, expected) in cases {
        let mut value = fixture_value();
        set_field(&mut value, pointer, bad);

        assert_eq!(parse(&value).expect_err("must fail"), expected, "{pointer}");
    }
}

#[test]
fn creator_mark_without_decision_reports_not_keep() {
    let mut value = fixture_value();
    value["tracks"][1]["decision_source"] = json!("creator_mark");

    let error = parse(&value).expect_err("creator mark needs keep");

    assert_eq!(error, SidecarError::CreatorMarkNotKeep(TrackId::new(2)));
}

#[test]
fn keep_without_decision_source_reports_auto_keep() {
    let mut value = fixture_value();
    value["tracks"][1]["decision"] = json!("keep");

    assert_eq!(
        parse(&value).expect_err("auto keep"),
        SidecarError::AutoKeepNotAllowed(TrackId::new(2))
    );
}

#[test]
fn decision_rules_are_checked_in_a_fixed_order() {
    let face = &sample_sidecar().tracks()[0].clone();
    let plate = &sample_sidecar().tracks()[2].clone();
    let manual = Track::manual(
        TrackId::new(7),
        vec![Keyframe::manual(0, 1.0, 1.0, 5.0, 5.0).expect("valid box")],
    )
    .expect("valid manual track");

    assert_eq!(
        face.with_decision(Decision::Blur, DecisionSource::CreatorMark),
        Err(SidecarError::CreatorMarkNotKeep(TrackId::new(1)))
    );
    assert_eq!(
        plate.with_decision(Decision::Keep, DecisionSource::CreatorMark),
        Err(SidecarError::CreatorMarkNotFace(TrackId::new(3)))
    );
    assert_eq!(
        face.with_decision(Decision::Keep, DecisionSource::Auto),
        Err(SidecarError::AutoKeepNotAllowed(TrackId::new(1)))
    );
    assert_eq!(
        manual.with_decision(Decision::Keep, DecisionSource::Auto),
        Err(SidecarError::ManualNotUser(TrackId::new(7)))
    );
}

#[test]
fn track_constructor_errors_are_precise() {
    assert_eq!(
        Track::detected(TrackId::new(4), TrackClass::Face, None, Vec::new()),
        Err(SidecarError::EmptyKeyframes(TrackId::new(4)))
    );
    assert_eq!(
        Track::detected(
            TrackId::new(5),
            TrackClass::Face,
            None,
            vec![keyframe(3, 0.5), keyframe(1, 0.5)]
        ),
        Err(SidecarError::KeyframesNotIncreasing(TrackId::new(5)))
    );
    assert_eq!(
        Keyframe::new(0, 0.0, 0.0, -1.0, 1.0, conf(0.5)),
        Err(SidecarError::InvalidBox("size must be positive"))
    );
}
