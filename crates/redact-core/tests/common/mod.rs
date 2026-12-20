//! Shared helpers for the redact-core integration tests.

#![allow(dead_code)]

use std::num::NonZeroU32;

use redact_core::sidecar::{
    Confidence, EntityType, FrameRate, Header, Keyframe, ModelId, ModelRef, ProfileId, Rotation,
    Settings, Sha256, Sidecar, SourceInfo, TextMode, Track, TrackClass, TrackId, Version,
};

pub const FIXTURE: &str = include_str!("../fixtures/sample.trustcloak.json");

pub const SCHEMA_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../schemas/sidecar.v1.schema.json"
);

pub fn nz(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).expect("test value is non-zero")
}

pub fn sha(fill: char) -> Sha256 {
    Sha256::parse(&fill.to_string().repeat(64)).expect("valid test hash")
}

pub fn conf(value: f32) -> Confidence {
    Confidence::new(value).expect("valid test confidence")
}

pub fn keyframe(frame: u64, confidence: f32) -> Keyframe {
    Keyframe::new(frame, 10.0, 20.0, 30.0, 40.0, conf(confidence)).expect("valid test keyframe")
}

pub fn header() -> Header {
    let source = SourceInfo {
        sha256: sha('a'),
        duration_ms: 10_000,
        fps: FrameRate {
            num: nz(30),
            den: nz(1),
        },
        width: nz(1920),
        height: nz(1080),
        rotation: Rotation::new(90).expect("valid rotation"),
    };
    let settings = Settings {
        profile: ProfileId::parse("default").expect("valid profile id"),
        faces: true,
        text: TextMode::Patterns,
        plates: true,
        face_min_confidence: conf(0.35),
        face_sample_every: nz(3),
        text_sample_every: nz(10),
        box_padding_percent: 20,
        hold_frames: 8,
    };
    let models = vec![ModelRef {
        id: ModelId::parse("blazeface-full-range").expect("valid model id"),
        version: Version::parse("1.0.0").expect("valid version"),
        sha256: sha('b'),
    }];
    Header::new(
        Version::parse("0.1.0").expect("valid version"),
        source,
        settings,
        models,
    )
}

/// A sidecar with one face track, one e-mail text track and one plate track.
pub fn sample_sidecar() -> Sidecar {
    let face = Track::detected(
        TrackId::new(1),
        TrackClass::Face,
        None,
        vec![keyframe(0, 0.9), keyframe(3, 0.8)],
    )
    .expect("valid face track");
    let email = Track::detected(
        TrackId::new(2),
        TrackClass::TextPii,
        Some(EntityType::Email),
        vec![keyframe(10, 0.97)],
    )
    .expect("valid text track");
    let plate = Track::detected(
        TrackId::new(3),
        TrackClass::Plate,
        None,
        vec![keyframe(30, 0.6)],
    )
    .expect("valid plate track");
    Sidecar::new(header(), vec![face, email, plate]).expect("valid sidecar")
}

pub fn fixture_value() -> serde_json::Value {
    serde_json::from_str(FIXTURE).expect("fixture is JSON")
}

/// A sidecar with `tracks` face tracks of `keyframes` keyframes each, inside a 1920x1080,
/// one-hour video.
pub fn big_sidecar(tracks: u32, keyframes: u64) -> Sidecar {
    let mut long_header = header();
    long_header.source.duration_ms = 3_600_000;
    let all: Vec<Track> = (0..tracks)
        .map(|id| {
            let frames = (0..keyframes).map(|frame| keyframe(frame, 0.5)).collect();
            Track::detected(TrackId::new(id), TrackClass::Face, None, frames).expect("valid track")
        })
        .collect();
    Sidecar::new(long_header, all).expect("valid sidecar")
}
