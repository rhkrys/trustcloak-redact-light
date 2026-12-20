//! Sidecar header: versions, facts about the source video, settings and models used.

use std::borrow::Cow;
use std::num::NonZeroU32;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use super::{Confidence, ModelId, ProfileId, Sha256, SidecarError, Version};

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
            Err(SidecarError::UnsupportedSchemaVersion(value))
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
            other => Err(SidecarError::InvalidRotation(other)),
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
    /// Padding added around each box, in percent of its size.
    pub box_padding_percent: u8,
    /// Frames a box is held after its track is lost.
    pub hold_frames: u32,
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
