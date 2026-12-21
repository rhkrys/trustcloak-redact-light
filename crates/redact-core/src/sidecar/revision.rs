//! Append-only review edits and how they apply.

use std::collections::HashMap;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::limits::{MAX_EDITS_PER_REVISION, MAX_TRACKS};
use super::track::{KeyframeRepr, TrackRepr};
use super::{
    Decision, DecisionSource, Keyframe, Limit, SidecarError, SourceInfo, Track, TrackClass, TrackId,
};

/// One change made in review.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Edit {
    /// The user sets a track to blur or keep (decision source becomes `user`).
    SetDecision {
        /// Track to change.
        track: TrackId,
        /// New decision.
        decision: Decision,
    },
    /// The user marks a face track as the creator (keep, source `creator_mark`).
    MarkCreator {
        /// Face track to keep.
        track: TrackId,
    },
    /// The user marks a face track as a guest (keep, source `guest_mark`).
    MarkGuest {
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

/// One change made in review.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(rename = "Edit")]
pub(super) enum EditRepr {
    /// The user sets a track to blur or keep (decision source becomes `user`).
    SetDecision { track: TrackId, decision: Decision },
    /// The user marks a face track as the creator (keep, source `creator_mark`).
    MarkCreator { track: TrackId },
    /// The user marks a face track as a guest (keep, source `guest_mark`).
    MarkGuest { track: TrackId },
    /// The user adds a hand-drawn track. It must be a manual track with a new id.
    AddTrack { track: TrackRepr },
    /// The user moves or resizes a track's boxes.
    ReplaceKeyframes {
        track: TrackId,
        keyframes: Vec<KeyframeRepr>,
    },
}

impl EditRepr {
    fn into_edit(self) -> Result<Edit, SidecarError> {
        Ok(match self {
            Self::SetDecision { track, decision } => Edit::SetDecision { track, decision },
            Self::MarkCreator { track } => Edit::MarkCreator { track },
            Self::MarkGuest { track } => Edit::MarkGuest { track },
            Self::AddTrack { track } => Edit::AddTrack {
                track: track.into_track()?,
            },
            Self::ReplaceKeyframes { track, keyframes } => Edit::ReplaceKeyframes {
                track,
                keyframes: keyframes
                    .into_iter()
                    .map(KeyframeRepr::into_keyframe)
                    .collect::<Result<_, _>>()?,
            },
        })
    }
}

/// A numbered group of edits. Revisions are only ever appended, never changed or removed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Revision {
    number: u32,
    created_at_unix_ms: u64,
    edits: Vec<Edit>,
}

/// A numbered group of edits. Numbers run 1, 2, 3 ...; times never go backwards.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Revision")]
pub(super) struct RevisionRepr {
    #[schemars(range(min = 1))]
    number: u32,
    created_at_unix_ms: u64,
    edits: Vec<EditRepr>,
}

impl RevisionRepr {
    pub(super) fn into_revision(self) -> Result<Revision, SidecarError> {
        if self.edits.len() > MAX_EDITS_PER_REVISION {
            return Err(SidecarError::TooLarge(Limit::EditsPerRevision));
        }
        let edits = self
            .edits
            .into_iter()
            .map(EditRepr::into_edit)
            .collect::<Result<_, _>>()?;
        Ok(Revision::new(self.number, self.created_at_unix_ms, edits))
    }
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

/// The current track list while revisions are applied. Edits change it in place; unchanged
/// tracks stay shared with the analysis list through `Arc`.
pub(super) struct Workspace<'a> {
    source: &'a SourceInfo,
    tracks: Vec<Arc<Track>>,
    index: HashMap<TrackId, usize>,
}

pub(super) fn check_fits(source: &SourceInfo, track: &Track) -> Result<(), SidecarError> {
    if track.keyframes().iter().all(|k| source.contains(k)) {
        Ok(())
    } else {
        Err(SidecarError::KeyframeOutsideVideo(track.id()))
    }
}

impl<'a> Workspace<'a> {
    /// Takes the current tracks. Ids must already be unique.
    pub(super) fn new(source: &'a SourceInfo, tracks: Vec<Arc<Track>>) -> Self {
        let index = tracks
            .iter()
            .enumerate()
            .map(|(position, track)| (track.id(), position))
            .collect();
        Self {
            source,
            tracks,
            index,
        }
    }

    pub(super) fn into_tracks(self) -> Vec<Arc<Track>> {
        self.tracks
    }

    fn replace(
        &mut self,
        id: TrackId,
        change: impl FnOnce(&Track) -> Result<Track, SidecarError>,
    ) -> Result<(), SidecarError> {
        let position = *self.index.get(&id).ok_or(SidecarError::UnknownTrack(id))?;
        let changed = change(&self.tracks[position])?;
        self.tracks[position] = Arc::new(changed);
        Ok(())
    }

    fn apply_edit(&mut self, edit: &Edit) -> Result<(), SidecarError> {
        match edit {
            Edit::SetDecision { track, decision } => {
                self.replace(*track, |t| t.with_decision(*decision, DecisionSource::User))
            }
            Edit::MarkCreator { track } => self.replace(*track, |t| {
                t.with_decision(Decision::Keep, DecisionSource::CreatorMark)
            }),
            Edit::MarkGuest { track } => self.replace(*track, |t| {
                t.with_decision(Decision::Keep, DecisionSource::GuestMark)
            }),
            Edit::AddTrack { track } => self.add(track),
            Edit::ReplaceKeyframes { track, keyframes } => {
                let source = self.source;
                self.replace(*track, |t| {
                    let changed = t.with_keyframes(keyframes.clone())?;
                    check_fits(source, &changed)?;
                    Ok(changed)
                })
            }
        }
    }

    fn add(&mut self, track: &Track) -> Result<(), SidecarError> {
        if track.class() != TrackClass::Manual {
            return Err(SidecarError::AddedTrackNotManual(track.id()));
        }
        if self.index.contains_key(&track.id()) {
            return Err(SidecarError::DuplicateTrackId(track.id()));
        }
        if self.tracks.len() >= MAX_TRACKS {
            return Err(SidecarError::TooLarge(Limit::Tracks));
        }
        check_fits(self.source, track)?;
        self.index.insert(track.id(), self.tracks.len());
        self.tracks.push(Arc::new(track.clone()));
        Ok(())
    }

    /// Applies every edit of a revision in order.
    pub(super) fn apply_revision(&mut self, revision: &Revision) -> Result<(), SidecarError> {
        if revision.edits.is_empty() {
            return Err(SidecarError::EmptyRevision);
        }
        if revision.edits.len() > MAX_EDITS_PER_REVISION {
            return Err(SidecarError::TooLarge(Limit::EditsPerRevision));
        }
        revision
            .edits
            .iter()
            .try_for_each(|edit| self.apply_edit(edit))
    }
}
