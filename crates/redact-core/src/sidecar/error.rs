//! Errors raised while building, editing or reading a sidecar.
//!
//! Messages never echo the rejected input, so a bad value (which might be text read off the
//! screen) cannot leak into logs through an error.

use super::TrackId;

/// Why a sidecar, or one of its parts, was rejected.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SidecarError {
    /// The schema version is not one this build understands.
    #[error("unsupported sidecar schema version {0}")]
    UnsupportedSchemaVersion(u32),
    /// A SHA-256 value is not 64 lowercase hex characters.
    #[error("invalid SHA-256 value")]
    InvalidSha256,
    /// A model or profile id does not match `^[a-z0-9][a-z0-9._-]{0,63}$`.
    #[error("invalid identifier")]
    InvalidIdentifier,
    /// A version does not match the allowed version pattern.
    #[error("invalid version")]
    InvalidVersion,
    /// Rotation must be 0, 90, 180 or 270 degrees.
    #[error("invalid rotation {0}, expected 0, 90, 180 or 270")]
    InvalidRotation(u16),
    /// A confidence is not a finite number in `0.0..=1.0`.
    #[error("confidence must be a number from 0 to 1")]
    InvalidConfidence,
    /// A keyframe box has a non-finite coordinate or a non-positive size.
    #[error("invalid keyframe: {0}")]
    InvalidKeyframe(&'static str),
    /// A track has no keyframes.
    #[error("track {0} has no keyframes")]
    EmptyKeyframes(TrackId),
    /// Keyframe frame numbers are not strictly increasing.
    #[error("track {0} keyframes are not in strictly increasing frame order")]
    KeyframesNotIncreasing(TrackId),
    /// The stored confidence range does not match the keyframes.
    #[error("track {0} min/max confidence does not match its keyframes")]
    ConfidenceRangeMismatch(TrackId),
    /// Only `text_pii` tracks may carry an entity type.
    #[error("track {0} has an entity type but is not a text_pii track")]
    EntityTypeNotAllowed(TrackId),
    /// Automatic decisions can never keep a track visible.
    #[error("track {0}: an automatic decision cannot keep a track visible")]
    AutoKeepNotAllowed(TrackId),
    /// Creator marks only apply to face tracks, and always mean keep.
    #[error("track {0}: creator mark is only allowed as keep on a face track")]
    CreatorMarkNotFace(TrackId),
    /// Manual tracks are drawn by the user, so their decision source must be `user`.
    #[error("track {0}: manual tracks must have decision source user")]
    ManualNotUser(TrackId),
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
    #[error("revision {number} has no edits")]
    EmptyRevision {
        /// Number the empty revision had or would have had.
        number: u32,
    },
    /// Revision numbers must run 1, 2, 3 ... without gaps.
    #[error("revision number {found} found where {expected} was expected")]
    RevisionOutOfOrder {
        /// The number the next revision must have.
        expected: u32,
        /// The number that was found.
        found: u32,
    },
    /// The JSON could not be read or written.
    #[error("sidecar JSON error: {0}")]
    Json(#[from] serde_json::Error),
}
