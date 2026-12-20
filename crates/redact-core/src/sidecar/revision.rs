//! Append-only review edits.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Decision, DecisionSource, Keyframe, SidecarError, Track, TrackClass, TrackId};

/// One change made in review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// The user sets a track to blur or keep (decision source becomes `user`).
    SetDecision {
        /// Track to change.
        track: TrackId,
        /// New decision.
        decision: Decision,
    },
    /// The creator marks a face track as their own face (keep, source `creator_mark`).
    MarkCreator {
        /// Face track to keep.
        track: TrackId,
    },
    /// The user adds a hand-drawn track. It must be a manual track with a new id.
    AddTrack {
        /// The new track.
        track: Track,
    },
    /// The user moves or resizes a track's boxes.
    ReplaceKeyframes {
        /// Track to change.
        track: TrackId,
        /// Its new keyframes.
        keyframes: Vec<Keyframe>,
    },
}

/// A numbered group of edits. Revisions are only ever appended, never changed or removed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Revision {
    #[schemars(range(min = 1))]
    number: u32,
    created_at_unix_ms: u64,
    edits: Vec<Edit>,
}

impl Revision {
    pub(super) fn new(number: u32, created_at_unix_ms: u64, edits: Vec<Edit>) -> Self {
        Self {
            number,
            created_at_unix_ms,
            edits,
        }
    }

    /// Revision number, starting at 1.
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// When the revision was saved, in milliseconds since the Unix epoch.
    pub const fn created_at_unix_ms(&self) -> u64 {
        self.created_at_unix_ms
    }

    /// The edits, in the order they apply.
    pub fn edits(&self) -> &[Edit] {
        &self.edits
    }
}

fn replace(
    tracks: &[Track],
    id: TrackId,
    change: impl Fn(&Track) -> Result<Track, SidecarError>,
) -> Result<Vec<Track>, SidecarError> {
    if !tracks.iter().any(|track| track.id() == id) {
        return Err(SidecarError::UnknownTrack(id));
    }
    tracks
        .iter()
        .map(|track| {
            if track.id() == id {
                change(track)
            } else {
                Ok(track.clone())
            }
        })
        .collect()
}

/// Applies one edit and returns the new track list. `tracks` is not changed.
pub(super) fn apply_edit(tracks: &[Track], edit: &Edit) -> Result<Vec<Track>, SidecarError> {
    match edit {
        Edit::SetDecision { track, decision } => replace(tracks, *track, |t| {
            t.with_decision(*decision, DecisionSource::User)
        }),
        Edit::MarkCreator { track } => replace(tracks, *track, |t| {
            if t.class() != TrackClass::Face {
                return Err(SidecarError::CreatorMarkNotFace(t.id()));
            }
            t.with_decision(Decision::Keep, DecisionSource::CreatorMark)
        }),
        Edit::AddTrack { track } => {
            if track.class() != TrackClass::Manual {
                return Err(SidecarError::AddedTrackNotManual(track.id()));
            }
            if tracks.iter().any(|t| t.id() == track.id()) {
                return Err(SidecarError::DuplicateTrackId(track.id()));
            }
            Ok(tracks.iter().cloned().chain([track.clone()]).collect())
        }
        Edit::ReplaceKeyframes { track, keyframes } => {
            replace(tracks, *track, |t| t.with_keyframes(keyframes.clone()))
        }
    }
}

/// Applies every edit of a revision in order.
pub(super) fn apply_revision(
    tracks: &[Track],
    revision: &Revision,
) -> Result<Vec<Track>, SidecarError> {
    if revision.edits.is_empty() {
        return Err(SidecarError::EmptyRevision {
            number: revision.number,
        });
    }
    revision
        .edits
        .iter()
        .try_fold(tracks.to_vec(), |current, edit| apply_edit(&current, edit))
}
