//! Boxes, settings ranges and keyframes checked against the source video.

mod common;

use common::{conf, fixture_value, header, keyframe, sample_sidecar};
use redact_core::frame::BoundingBox;
use redact_core::sidecar::{
    Edit, Keyframe, MAX_HOLD_FRAMES, MAX_PADDING_PERCENT, Sidecar, SidecarError, Track, TrackClass,
    TrackId,
};
use serde_json::json;

#[test]
fn bounding_box_and_keyframe_share_box_rules() {
    let bad = [
        (0.0, 0.0, 0.0, 1.0),
        (0.0, 0.0, 1.0, -2.0),
        (f32::NAN, 0.0, 1.0, 1.0),
        (0.0, f32::INFINITY, 1.0, 1.0),
    ];
    for (x, y, w, h) in bad {
        let from_box = BoundingBox::new(x, y, w, h).expect_err("bad box");
        let from_keyframe = Keyframe::new(0, x, y, w, h, conf(0.5)).expect_err("bad keyframe");

        assert_eq!(from_box, from_keyframe, "box {x} {y} {w} {h}");
    }
}

#[test]
fn keyframe_holds_a_bounding_box() {
    let k = keyframe(4, 0.5);

    assert_eq!(
        k.bbox(),
        BoundingBox::new(10.0, 20.0, 30.0, 40.0).expect("valid")
    );
}

#[test]
fn settings_ranges_are_bounded() {
    let mut padding = header();
    padding.settings.box_padding_percent = MAX_PADDING_PERCENT + 1;
    let mut hold = header();
    hold.settings.hold_frames = MAX_HOLD_FRAMES + 1;

    assert!(matches!(
        Sidecar::new(padding, Vec::new()),
        Err(SidecarError::InvalidSettings(_))
    ));
    assert!(matches!(
        Sidecar::new(hold, Vec::new()),
        Err(SidecarError::InvalidSettings(_))
    ));
}

#[test]
fn keyframes_past_the_end_of_the_video_are_rejected() {
    // header(): 10 s at 30 fps, so about 300 frames.
    let late = Track::detected(
        TrackId::new(1),
        TrackClass::Face,
        None,
        vec![keyframe(400, 0.5)],
    )
    .expect("valid track on its own");

    assert_eq!(
        Sidecar::new(header(), vec![late]),
        Err(SidecarError::KeyframeOutsideVideo(TrackId::new(1)))
    );
}

#[test]
fn boxes_that_miss_the_frame_are_rejected() {
    let outside = Keyframe::new(0, 5_000.0, 10.0, 20.0, 20.0, conf(0.5)).expect("valid box");
    let track = Track::detected(TrackId::new(1), TrackClass::Face, None, vec![outside])
        .expect("valid track on its own");

    assert_eq!(
        Sidecar::new(header(), vec![track]),
        Err(SidecarError::KeyframeOutsideVideo(TrackId::new(1)))
    );
}

#[test]
fn padded_boxes_that_overlap_the_edge_are_allowed() {
    let edge = Keyframe::new(0, -10.0, -10.0, 40.0, 40.0, conf(0.5)).expect("valid box");
    let track =
        Track::detected(TrackId::new(1), TrackClass::Face, None, vec![edge]).expect("valid track");

    assert!(Sidecar::new(header(), vec![track]).is_ok());
}

#[test]
fn edits_are_checked_against_the_video_too() {
    let far = Keyframe::manual(0, 9_000.0, 9_000.0, 5.0, 5.0).expect("valid box");

    let result = sample_sidecar().with_revision(
        1,
        vec![Edit::ReplaceKeyframes {
            track: TrackId::new(1),
            keyframes: vec![far],
        }],
    );

    assert_eq!(
        result,
        Err(SidecarError::KeyframeOutsideVideo(TrackId::new(1)))
    );
}

#[test]
fn loading_checks_keyframes_against_the_video() {
    let mut value = fixture_value();
    value["tracks"][1]["keyframes"] = json!([[100000, 900.5, 300.0, 40.0, 48.0, 0.42]]);

    assert_eq!(
        Sidecar::from_json(&value.to_string()),
        Err(SidecarError::KeyframeOutsideVideo(TrackId::new(2)))
    );
}
