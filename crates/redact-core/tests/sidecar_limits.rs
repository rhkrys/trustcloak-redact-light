//! Load limits, revision numbering and timestamps, and a rough complexity guard.

mod common;

use std::time::{Duration, Instant};

use common::{big_sidecar, fixture_value, keyframe, sample_sidecar};
use redact_core::sidecar::{
    Decision, Edit, Limit, MAX_EDITS_PER_REVISION, MAX_KEYFRAMES_PER_TRACK, MAX_REVISIONS,
    MAX_SIDECAR_BYTES, MAX_TRACKS, Sidecar, SidecarError, Track, TrackClass, TrackId,
};
use serde_json::{Value, json};

const T0: u64 = 1_766_275_200_000;

fn set_blur(track: u32) -> Edit {
    Edit::SetDecision {
        track: TrackId::new(track),
        decision: Decision::Blur,
    }
}

fn revision_json(number: usize) -> Value {
    json!({
        "number": number,
        "created_at_unix_ms": T0,
        "edits": [{ "op": "set_decision", "track": 4, "decision": "blur" }],
    })
}

#[test]
fn oversized_input_is_rejected_before_parsing() {
    let huge = " ".repeat(MAX_SIDECAR_BYTES + 1);

    assert_eq!(
        Sidecar::from_json(&huge),
        Err(SidecarError::TooLarge(Limit::FileBytes))
    );
}

#[test]
fn too_many_tracks_are_rejected() {
    let count = u32::try_from(MAX_TRACKS + 1).expect("fits");
    let tracks: Vec<Track> = (0..count)
        .map(|id| {
            Track::detected(
                TrackId::new(id),
                TrackClass::Face,
                None,
                vec![keyframe(0, 0.5)],
            )
            .expect("valid track")
        })
        .collect();

    assert_eq!(
        Sidecar::new(common::header(), tracks),
        Err(SidecarError::TooLarge(Limit::Tracks))
    );
}

#[test]
fn too_many_keyframes_in_one_track_are_rejected() {
    let count = u64::try_from(MAX_KEYFRAMES_PER_TRACK + 1).expect("fits");
    let frames = (0..count).map(|frame| keyframe(frame, 0.5)).collect();

    assert_eq!(
        Track::detected(TrackId::new(1), TrackClass::Face, None, frames),
        Err(SidecarError::TooLarge(Limit::KeyframesPerTrack))
    );
}

#[test]
fn too_many_edits_in_one_revision_are_rejected() {
    let edits = vec![set_blur(1); MAX_EDITS_PER_REVISION + 1];

    assert_eq!(
        sample_sidecar().with_revision(T0, edits),
        Err(SidecarError::TooLarge(Limit::EditsPerRevision))
    );
}

#[test]
fn revision_count_is_limited_when_loading_and_when_appending() {
    let mut full = fixture_value();
    full["revisions"] = Value::Array((1..=MAX_REVISIONS).map(revision_json).collect());
    let mut over = full.clone();
    over["revisions"]
        .as_array_mut()
        .expect("array")
        .push(revision_json(MAX_REVISIONS + 1));

    let loaded = Sidecar::from_json(&full.to_string()).expect("limit itself is allowed");

    assert_eq!(loaded.revisions().len(), MAX_REVISIONS);
    assert_eq!(
        loaded.with_revision(T0, vec![set_blur(4)]),
        Err(SidecarError::TooLarge(Limit::Revisions))
    );
    assert_eq!(
        Sidecar::from_json(&over.to_string()),
        Err(SidecarError::TooLarge(Limit::Revisions))
    );
}

#[test]
fn revision_time_may_not_go_backwards() {
    let first = sample_sidecar()
        .with_revision(T0, vec![set_blur(1)])
        .expect("valid");

    let same_time = first.with_revision(T0, vec![set_blur(1)]);
    let earlier = first.with_revision(T0 - 1, vec![set_blur(1)]);

    assert!(same_time.is_ok());
    assert_eq!(earlier, Err(SidecarError::RevisionTimeWentBackwards));
}

#[test]
fn loading_rejects_revision_time_going_backwards() {
    let mut value = fixture_value();
    let mut second = revision_json(2);
    second["created_at_unix_ms"] = json!(T0 - 1);
    value["revisions"]
        .as_array_mut()
        .expect("array")
        .push(second);

    assert_eq!(
        Sidecar::from_json(&value.to_string()),
        Err(SidecarError::RevisionTimeWentBackwards)
    );
}

/// 1,000 tracks of 100 keyframes, 1,000 single-edit revisions, then a save and a reload.
/// Copying every track for every edit (the old approach) takes far longer than this budget.
#[test]
fn many_edits_on_a_large_sidecar_stay_fast() {
    const TRACKS: u32 = 1_000;
    const BUDGET: Duration = Duration::from_secs(5);
    let started = Instant::now();

    let edited = (0..TRACKS).try_fold(big_sidecar(TRACKS, 100), |sidecar, id| {
        sidecar.with_revision(T0, vec![set_blur(id)])
    });
    let edited = edited.expect("valid edits");
    let reloaded =
        Sidecar::from_json(&edited.to_json_pretty().expect("serializes")).expect("reloads");

    assert_eq!(reloaded.revisions().len(), 1_000);
    assert_eq!(reloaded, edited);
    assert!(
        started.elapsed() < BUDGET,
        "took {:?}, budget {BUDGET:?}",
        started.elapsed()
    );
}

#[test]
fn unchanged_tracks_are_shared_not_copied() {
    let base = big_sidecar(10, 10);

    let edited = base
        .with_revision(T0, vec![set_blur(3)])
        .expect("valid edit");

    let shared = edited
        .effective_tracks()
        .iter()
        .zip(base.effective_tracks())
        .filter(|(after, before)| std::sync::Arc::ptr_eq(after, before))
        .count();
    assert_eq!(
        shared, 9,
        "only the edited track should be a new allocation"
    );
    assert!(std::sync::Arc::ptr_eq(
        &edited.tracks()[0],
        &edited.effective_tracks()[0]
    ));
}
