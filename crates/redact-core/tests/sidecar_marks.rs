//! Creator and guest marks: user-marked face tracks that stay visible.

mod common;

use common::{big_sidecar, fixture_value, sample_sidecar};
use redact_core::sidecar::{Decision, DecisionSource, Edit, Sidecar, SidecarError, TrackId};
use serde_json::json;

const T0: u64 = 1_766_275_200_000;

fn source_of(sidecar: &Sidecar, id: u32) -> (Decision, DecisionSource) {
    let track = sidecar
        .effective_tracks()
        .iter()
        .find(|track| track.id() == TrackId::new(id))
        .expect("track exists");
    (track.decision(), track.decision_source())
}

#[test]
fn several_creator_and_guest_tracks_are_allowed() {
    let marks = vec![
        Edit::MarkCreator {
            track: TrackId::new(0),
        },
        Edit::MarkCreator {
            track: TrackId::new(1),
        },
        Edit::MarkGuest {
            track: TrackId::new(2),
        },
        Edit::MarkGuest {
            track: TrackId::new(3),
        },
    ];

    let marked = big_sidecar(6, 1)
        .with_revision(T0, marks)
        .expect("valid marks");

    let keep = Decision::Keep;
    assert_eq!(source_of(&marked, 0), (keep, DecisionSource::CreatorMark));
    assert_eq!(source_of(&marked, 1), (keep, DecisionSource::CreatorMark));
    assert_eq!(source_of(&marked, 2), (keep, DecisionSource::GuestMark));
    assert_eq!(source_of(&marked, 3), (keep, DecisionSource::GuestMark));
    assert_eq!(
        source_of(&marked, 4),
        (Decision::Blur, DecisionSource::Auto)
    );
}

#[test]
fn guest_mark_on_a_non_face_track_is_rejected() {
    let result = sample_sidecar().with_revision(
        T0,
        vec![Edit::MarkGuest {
            track: TrackId::new(3),
        }],
    );

    assert_eq!(result, Err(SidecarError::GuestMarkNotFace(TrackId::new(3))));
}

#[test]
fn guest_mark_must_mean_keep() {
    let face = sample_sidecar().tracks()[0].clone();

    assert_eq!(
        face.with_decision(Decision::Blur, DecisionSource::GuestMark),
        Err(SidecarError::GuestMarkNotKeep(TrackId::new(1)))
    );
}

#[test]
fn guest_mark_from_the_user_at_analysis_time_is_allowed_on_load() {
    let mut value = fixture_value();
    value["tracks"][0]["decision"] = json!("keep");
    value["tracks"][0]["decision_source"] = json!("guest_mark");

    let sidecar = Sidecar::from_json(&value.to_string()).expect("guest mark like creator mark");

    assert_eq!(
        sidecar.tracks()[0].decision_source(),
        DecisionSource::GuestMark
    );
}

#[test]
fn creator_and_guest_marks_are_allowed_in_analysis_tracks() {
    let face = sample_sidecar().tracks()[0].clone();
    let creator = face
        .with_decision(Decision::Keep, DecisionSource::CreatorMark)
        .expect("valid");
    let guest = big_sidecar(2, 1).tracks()[1]
        .with_decision(Decision::Keep, DecisionSource::GuestMark)
        .expect("valid");

    assert!(Sidecar::new(common::header(), vec![creator, guest]).is_ok());
}

#[test]
fn automatic_keep_is_still_rejected_in_analysis_tracks() {
    let mut value = fixture_value();
    value["tracks"][0]["decision"] = json!("keep");
    value["tracks"][0]["decision_source"] = json!("auto");

    assert_eq!(
        Sidecar::from_json(&value.to_string()),
        Err(SidecarError::AutoKeepNotAllowed(TrackId::new(1)))
    );
}

#[test]
fn blurring_a_marked_track_clears_the_mark_for_both_roles() {
    let marked = sample_sidecar()
        .with_revision(
            T0,
            vec![Edit::MarkCreator {
                track: TrackId::new(1),
            }],
        )
        .expect("valid")
        .with_revision(
            T0,
            vec![Edit::SetDecision {
                track: TrackId::new(1),
                decision: Decision::Blur,
            }],
        )
        .expect("valid");
    let guest = big_sidecar(2, 1)
        .with_revision(
            T0,
            vec![Edit::MarkGuest {
                track: TrackId::new(1),
            }],
        )
        .expect("valid")
        .with_revision(
            T0,
            vec![Edit::SetDecision {
                track: TrackId::new(1),
                decision: Decision::Blur,
            }],
        )
        .expect("valid");

    assert_eq!(
        source_of(&marked, 1),
        (Decision::Blur, DecisionSource::User)
    );
    assert_eq!(source_of(&guest, 1), (Decision::Blur, DecisionSource::User));
}

#[test]
fn guest_marks_round_trip_through_json() {
    let mut value = fixture_value();
    value["revisions"][0]["edits"][0] = json!({ "op": "mark_guest", "track": 2 });

    let parsed = Sidecar::from_json(&value.to_string()).expect("parses");
    let restored =
        Sidecar::from_json(&parsed.to_json_pretty().expect("serializes")).expect("re-parses");

    assert_eq!(restored, parsed);
    assert_eq!(
        source_of(&parsed, 2),
        (Decision::Keep, DecisionSource::GuestMark)
    );
}

#[test]
fn schema_lists_guest_mark_and_mark_guest() {
    let schema = redact_core::sidecar::json_schema().to_string();

    assert!(schema.contains("\"guest_mark\""));
    assert!(schema.contains("\"mark_guest\""));
}
