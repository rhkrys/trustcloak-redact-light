//! Sidecar header: versions, facts about the source video, settings and models used.

use std::borrow::Cow;
use std::num::NonZeroU32;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use super::limits::{MAX_HOLD_FRAMES, MAX_PADDING_PERCENT};
use super::{Confidence, Keyframe, ModelId, ProfileId, Sha256, SidecarError, Version};

/// The sidecar schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// The schema version field. Only [`SCHEMA_VERSION`] is accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct SchemaVersion(u32);

impl SchemaVersion {
    /// The version this build writes.
    pub const CURRENT: Self = Self(SCHEMA_VERSION);

    /// The raw number.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl TryFrom<u32> for SchemaVersion {
    type Error = SidecarError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value == SCHEMA_VERSION {
            Ok(Self(value))
        } else {
            Err(SidecarError::UnsupportedSchemaVersion)
        }
    }
}

impl From<SchemaVersion> for u32 {
    fn from(value: SchemaVersion) -> Self {
        value.0
    }
}

impl JsonSchema for SchemaVersion {
    fn schema_name() -> Cow<'static, str> {
        "SchemaVersion".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "integer", "const": SCHEMA_VERSION })
    }
}

/// Display rotation of the source video in degrees clockwise: 0, 90, 180 or 270.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Rotation(u16);

impl Rotation {
    /// Checks that `degrees` is 0, 90, 180 or 270.
    pub fn new(degrees: u16) -> Result<Self, SidecarError> {
        match degrees {
            0 | 90 | 180 | 270 => Ok(Self(degrees)),
            _ => Err(SidecarError::InvalidRotation),
        }
    }

    /// Degrees clockwise.
    pub const fn degrees(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for Rotation {
    type Error = SidecarError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Rotation> for u16 {
    fn from(value: Rotation) -> Self {
        value.0
    }
}

impl JsonSchema for Rotation {
    fn schema_name() -> Cow<'static, str> {
        "Rotation".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "integer", "enum": [0, 90, 180, 270] })
    }
}

/// Average frame rate as a fraction, for example 30000/1001.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FrameRate {
    /// Numerator.
    pub num: NonZeroU32,
    /// Denominator.
    pub den: NonZeroU32,
}

/// Facts about the source video, read with ffprobe before analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SourceInfo {
    /// SHA-256 of the original file, so a sidecar is never applied to the wrong video.
    pub sha256: Sha256,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Average frame rate.
    pub fps: FrameRate,
    /// Coded width in pixels.
    pub width: NonZeroU32,
    /// Coded height in pixels.
    pub height: NonZeroU32,
    /// Display rotation.
    pub rotation: Rotation,
}

/// Extra frames allowed past the end computed from duration and frame rate, in percent.
/// Variable-frame-rate files can hold a few more frames than the average rate suggests.
const FRAME_SLACK_PERCENT: u128 = 5;
/// Extra frames always allowed past the computed end, for rounding.
const FRAME_SLACK_MIN: u128 = 2;
const MS_PER_SECOND: u128 = 1_000;

impl SourceInfo {
    /// Highest frame number a keyframe may use, or `None` when the duration is unknown (0).
    pub fn last_allowed_frame(&self) -> Option<u64> {
        if self.duration_ms == 0 {
            return None;
        }
        let expected = u128::from(self.duration_ms) * u128::from(self.fps.num.get())
            / (u128::from(self.fps.den.get()) * MS_PER_SECOND);
        let slack = (expected * FRAME_SLACK_PERCENT / 100).max(FRAME_SLACK_MIN);
        Some(u64::try_from(expected + slack).unwrap_or(u64::MAX))
    }

    /// True if the keyframe is within the video's length and its box touches the frame.
    pub fn contains(&self, keyframe: &Keyframe) -> bool {
        let in_time = self
            .last_allowed_frame()
            .is_none_or(|last| keyframe.frame() <= last);
        in_time
            && keyframe
                .bbox()
                .overlaps_frame(self.width.get(), self.height.get())
    }
}

/// What on-screen text is redacted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextMode {
    /// No text redaction.
    Off,
    /// Only text matching a personal-detail pattern (e-mail, phone, card ...).
    Patterns,
    /// Every detected line of text.
    AllText,
}

/// Analysis settings the sidecar was produced with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    /// Profile that supplied the defaults.
    pub profile: ProfileId,
    /// Detect faces.
    pub faces: bool,
    /// Text redaction mode.
    pub text: TextMode,
    /// Detect licence plates.
    pub plates: bool,
    /// Lowest face detector score that still counts as a face.
    pub face_min_confidence: Confidence,
    /// Run the face detector every N frames.
    pub face_sample_every: NonZeroU32,
    /// Run OCR and the plate detector every N frames.
    pub text_sample_every: NonZeroU32,
    /// Padding added around each box, in percent of its size (at most 100).
    #[schemars(range(max = 100))]
    pub box_padding_percent: u8,
    /// Frames a box is held after its track is lost (at most 300).
    #[schemars(range(max = 300))]
    pub hold_frames: u32,
}

impl Settings {
    /// Checks the ranges the types cannot express.
    pub fn validate(&self) -> Result<(), SidecarError> {
        if self.box_padding_percent > MAX_PADDING_PERCENT {
            return Err(SidecarError::InvalidSettings(
                "box_padding_percent too large",
            ));
        }
        if self.hold_frames > MAX_HOLD_FRAMES {
            return Err(SidecarError::InvalidSettings("hold_frames too large"));
        }
        Ok(())
    }
}

/// A model file used during analysis, pinned by hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModelRef {
    /// Registry id of the model.
    pub id: ModelId,
    /// Model version.
    pub version: Version,
    /// SHA-256 of the model file.
    pub sha256: Sha256,
}

/// Sidecar header.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Header {
    schema_version: SchemaVersion,
    /// Version of the app that wrote the analysis.
    pub app_version: Version,
    /// Facts about the source video.
    pub source: SourceInfo,
    /// Settings used for analysis.
    pub settings: Settings,
    /// Models used for analysis.
    pub models: Vec<ModelRef>,
}

impl Header {
    /// Builds a header for the current schema version.
    pub fn new(
        app_version: Version,
        source: SourceInfo,
        settings: Settings,
        models: Vec<ModelRef>,
    ) -> Self {
        Self {
            schema_version: SchemaVersion::CURRENT,
            app_version,
            source,
            settings,
            models,
        }
    }

    /// Schema version of this header.
    pub const fn schema_version(&self) -> u32 {
        self.schema_version.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_accepts_right_angles_only() {
        for good in [0, 90, 180, 270] {
            assert!(Rotation::new(good).is_ok());
        }
        assert!(Rotation::new(45).is_err());
        assert!(Rotation::new(360).is_err());
    }

    #[test]
    fn schema_version_accepts_only_current() {
        assert!(SchemaVersion::try_from(SCHEMA_VERSION).is_ok());
        assert!(SchemaVersion::try_from(0).is_err());
        assert!(SchemaVersion::try_from(2).is_err());
    }
}
