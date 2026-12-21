//! Errors raised while building, editing or reading a sidecar.
//!
//! No variant holds or prints a value taken from the input. JSON errors keep only the category
//! and position that `serde_json` reports, never its message (which can quote the input), and
//! rejected numbers are not repeated. Track ids are the only input values that appear, so
//! review tools can point at the track.

use std::fmt;

use super::TrackId;

/// Kind of JSON failure, mirroring `serde_json::error::Category`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonCategory {
    /// Reading or writing the bytes failed.
    Io,
    /// The input is not valid JSON.
    Syntax,
    /// Valid JSON with the wrong shape or an invalid value.
    Data,
    /// The input ended early.
    Eof,
}

impl fmt::Display for JsonCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Io => "input/output",
            Self::Syntax => "syntax",
            Self::Data => "data",
            Self::Eof => "unexpected end",
        })
    }
}

/// A size limit that guards against huge or hostile sidecar files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Bytes in the JSON text.
    FileBytes,
    /// Tracks in one sidecar, including tracks added in revisions.
    Tracks,
    /// Keyframes in one track.
    KeyframesPerTrack,
    /// Revisions in one sidecar.
    Revisions,
    /// Edits in one revision.
    EditsPerRevision,
    /// Model entries in the header.
    Models,
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FileBytes => "file size",
            Self::Tracks => "track count",
            Self::KeyframesPerTrack => "keyframes per track",
            Self::Revisions => "revision count",
            Self::EditsPerRevision => "edits per revision",
            Self::Models => "model count",
        })
    }
}

/// Why a sidecar, or one of its parts, was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SidecarError {
    /// The schema version is not one this build understands.
    #[error("unsupported sidecar schema version")]
    UnsupportedSchemaVersion,
    /// A SHA-256 value is not 64 lowercase hex characters.
    #[error("invalid SHA-256 value")]
    InvalidSha256,
    /// A model or profile id does not match the id pattern.
    #[error("invalid identifier")]
    InvalidIdentifier,
    /// A version does not match the version pattern.
    #[error("invalid version")]
    InvalidVersion,
    /// Rotation must be 0, 90, 180 or 270 degrees.
    #[error("invalid rotation, expected 0, 90, 180 or 270")]
    InvalidRotation,
    /// A confidence is not a finite number in `0.0..=1.0`.
    #[error("confidence must be a number from 0 to 1")]
    InvalidConfidence,
    /// A box has a non-finite coordinate or a non-positive size.
    #[error("invalid box: {0}")]
    InvalidBox(&'static str),
    /// A setting is outside its allowed range.
    #[error("invalid settings: {0}")]
    InvalidSettings(&'static str),
    /// A track has no keyframes.
    #[error("track {0} has no keyframes")]
    EmptyKeyframes(TrackId),
    /// Keyframe frame numbers are not strictly increasing.
    #[error("track {0} keyframes are not in strictly increasing frame order")]
    KeyframesNotIncreasing(TrackId),
    /// A keyframe lies after the end of the video or its box misses the frame.
    #[error("track {0} has a keyframe outside the video")]
    KeyframeOutsideVideo(TrackId),
    /// The stored confidence range does not match the keyframes.
    #[error("track {0} min/max confidence does not match its keyframes")]
    ConfidenceRangeMismatch(TrackId),
    /// Only `text_pii` tracks may carry an entity type.
    #[error("track {0} has an entity type but is not a text_pii track")]
    EntityTypeNotAllowed(TrackId),
    /// Manual tracks are drawn by the user, so their decision source must be `user`.
    #[error("track {0}: manual tracks must have decision source user")]
    ManualNotUser(TrackId),
    /// Automatic decisions can never keep a track visible.
    #[error("track {0}: an automatic decision cannot keep a track visible")]
    AutoKeepNotAllowed(TrackId),
    /// Creator marks only apply to face tracks.
    #[error("track {0}: creator mark is only allowed on a face track")]
    CreatorMarkNotFace(TrackId),
    /// A creator mark always means keep.
    #[error("track {0}: creator mark must have decision keep")]
    CreatorMarkNotKeep(TrackId),
    /// Guest marks only apply to face tracks.
    #[error("track {0}: guest mark is only allowed on a face track")]
    GuestMarkNotFace(TrackId),
    /// A guest mark always means keep.
    #[error("track {0}: guest mark must have decision keep")]
    GuestMarkNotKeep(TrackId),
    /// Guest marks come only from review edits, never from the analysis pass.
    #[error("track {0}: guest marks may only be set by a review edit")]
    GuestMarkNotFromUser(TrackId),
    /// Two tracks share an id.
    #[error("duplicate track id {0}")]
    DuplicateTrackId(TrackId),
    /// An edit names a track that does not exist.
    #[error("unknown track id {0}")]
    UnknownTrack(TrackId),
    /// A track added in a revision must be a manual track.
    #[error("track {0}: tracks added in a revision must be manual")]
    AddedTrackNotManual(TrackId),
    /// A revision has no edits.
    #[error("revision has no edits")]
    EmptyRevision,
    /// Revision numbers must run 1, 2, 3 ... without gaps.
    #[error("revision numbers are not consecutive from 1")]
    RevisionOutOfOrder,
    /// A revision is older than the revision before it.
    #[error("revision time is earlier than the previous revision")]
    RevisionTimeWentBackwards,
    /// A size limit was exceeded.
    #[error("sidecar exceeds the {0} limit")]
    TooLarge(Limit),
    /// The JSON could not be read or written. Only the position and category are kept.
    #[error("sidecar JSON {category} error at line {line}, column {column}")]
    Json {
        /// What kind of failure.
        category: JsonCategory,
        /// 1-based line, or 0 if unknown.
        line: usize,
        /// 1-based column, or 0 if unknown.
        column: usize,
    },
}

impl From<serde_json::Error> for SidecarError {
    /// Keeps the category and position only. The message is dropped because it can quote input.
    fn from(error: serde_json::Error) -> Self {
        use serde_json::error::Category;
        let category = match error.classify() {
            Category::Io => JsonCategory::Io,
            Category::Syntax => JsonCategory::Syntax,
            Category::Data => JsonCategory::Data,
            Category::Eof => JsonCategory::Eof,
        };
        Self::Json {
            category,
            line: error.line(),
            column: error.column(),
        }
    }
}
