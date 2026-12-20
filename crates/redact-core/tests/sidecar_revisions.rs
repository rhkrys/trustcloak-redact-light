//! Append-only revisions and the effective track list.

mod common;

use common::{FIXTURE, fixture_value, keyframe, sample_sidecar};
use redact_core::sidecar::{
    Decision, DecisionSource, Edit, Keyframe, Sidecar, SidecarError, Track, TrackId,
};
use serde_json::json;

const T0: u64 = 1_766_275_200_000;

#[test]
fn appending_a_revision_returns_a_new_sidecar_and_leaves_the_original_alone() {
    let original = sample_sidecar();

    let edited = original
        .with_revision(
            T0,
            vec![Edit::SetDecision {
                track: TrackId::new(3),
                decision: Decision::Keep,
            }],
        )
        .expect("valid edit");

    assert!(original.revisions().is_empty());
    assert_eq!(edited.revisions().len(), 1);
    assert_eq!(edited.revisions()[0].number(), 1);
    assert_eq!(edited.revisions()[0].created_at_unix_ms(), T0);
    assert_eq!(
        edited.tracks(),
        original.tracks(),
        "analysis tracks never change"
    );
}

#[test]
fn revision_numbers_increase_by_one_and_earlier_revisions_are_kept() {
    let first = sample_sidecar()
        .with_revision(
            T0,
            vec![Edit::MarkCreator {
                track: TrackId::new(1),
            }],
        )
        .expect("valid edit");

    let second = first
        .with_revision(
            T0 + 1,
            vec![Edit::SetDecision {
                track: TrackId::new(1),
                decision: Decision::Blur,
            }],
        )
        .expect("valid edit");

    let numbers: Vec<u32> = second.revisions().iter().map(|rev| rev.number()).collect();
    assert_eq!(numbers, vec![1, 2]);
    assert_eq!(second.revisions()[0], first.revisions()[0]);
    assert!(second.extends(&first));
    assert!(!first.extends(&second));
}

#[test]
fn extends_is_false_when_history_was_rewritten() {
    let base = sample_sidecar();
    let keep = base
        .with_revision(
            T0,
            vec![Edit::SetDecision {
                track: TrackId::new(3),
                decision: Decision::Keep,
            }],
        )
        .expect("valid edit");
    let other = base
        .with_revision(
            T0,
            vec![Edit::MarkCreator {
                track: TrackId::new(1),
            }],
        )
        .expect("valid edit");

    assert!(keep.extends(&base));
    assert!(!other.extends(&keep));
}

#[test]
fn effective_tracks_apply_revisions_in_order() {
    let sidecar = Sidecar::from_json(FIXTURE).expect("fixture parses");

    let tracks = sidecar.effective_tracks();

    let by_id = |id: u32| {
        tracks
            .iter()
            .find(|track| track.id() == TrackId::new(id))
            .expect("track exists")
    };
    assert_eq!(by_id(1).decision(), Decision::Keep);
    assert_eq!(by_id(1).decision_source(), DecisionSource::CreatorMark);
    assert_eq!(by_id(2).decision(), Decision::Blur);
    assert_eq!(by_id(4).decision(), Decision::Keep);
    assert_eq!(by_id(4).decision_source(), DecisionSource::User);
    assert_eq!(by_id(5).decision(), Decision::Blur);
    assert_eq!(tracks.len(), 5);
}

#[test]
fn replace_keyframes_updates_confidence_range() {
    let edited = sample_sidecar()
        .with_revision(
            T0,
            vec![Edit::ReplaceKeyframes {
                track: TrackId::new(1),
                keyframes: vec![keyframe(0, 0.4), keyframe(1, 0.7)],
            }],
        )
        .expect("valid edit");

    let track = &edited.effective_tracks()[0];

    assert_eq!(track.keyframes().len(), 2);
    assert_eq!(track.min_confidence().get(), 0.4);
    assert_eq!(track.max_confidence().get(), 0.7);
}

#[test]
fn empty_revision_is_rejected() {
    let result = sample_sidecar().with_revision(T0, Vec::new());

    assert!(matches!(result, Err(SidecarError::EmptyRevision { .. })));
}

#[test]
fn edit_on_unknown_track_is_rejected() {
    let result = sample_sidecar().with_revision(
        T0,
        vec![Edit::SetDecision {
            track: TrackId::new(99),
            decision: Decision::Keep,
        }],
    );

    assert!(matches!(result, Err(SidecarError::UnknownTrack(_))));
}

#[test]
fn mark_creator_only_works_on_face_tracks() {
    let result = sample_sidecar().with_revision(
        T0,
        vec![Edit::MarkCreator {
            track: TrackId::new(2),
        }],
    );

    assert!(matches!(result, Err(SidecarError::CreatorMarkNotFace(_))));
}

#[test]
fn added_track_must_be_manual_and_new() {
    let detected = Track::detected(
        TrackId::new(10),
        redact_core::sidecar::TrackClass::Face,
        None,
        vec![keyframe(0, 0.9)],
    )
    .expect("valid track");
    let not_manual = sample_sidecar().with_revision(T0, vec![Edit::AddTrack { track: detected }]);
    assert!(matches!(
        not_manual,
        Err(SidecarError::AddedTrackNotManual(_))
    ));

    let box_frame = Keyframe::manual(0, 1.0, 1.0, 5.0, 5.0).expect("valid manual keyframe");
    let duplicate = Track::manual(TrackId::new(1), vec![box_frame]).expect("valid manual track");
    let reused_id = sample_sidecar().with_revision(T0, vec![Edit::AddTrack { track: duplicate }]);
    assert!(matches!(reused_id, Err(SidecarError::DuplicateTrackId(_))));
}

#[test]
fn deserializing_rejects_out_of_order_or_missing_revision_numbers() {
    for number in [0, 2] {
        let mut value = fixture_value();
        value["revisions"][0]["number"] = json!(number);

        let result = Sidecar::from_json(&value.to_string());

        assert!(result.is_err(), "revision number {number} accepted");
    }
}

#[test]
fn deserializing_rejects_revisions_that_do_not_apply() {
    let mut value = fixture_value();
    value["revisions"][0]["edits"][0]["track"] = json!(42);

    assert!(Sidecar::from_json(&value.to_string()).is_err());
}

#[test]
fn missing_revisions_field_means_no_revisions() {
    let mut value = fixture_value();
    value.as_object_mut().expect("object").remove("revisions");

    let sidecar = Sidecar::from_json(&value.to_string()).expect("parses");

    assert!(sidecar.revisions().is_empty());
}
