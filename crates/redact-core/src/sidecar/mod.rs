//! Sidecar schema v1 (`video.trustcloak.json`).
//!
//! The sidecar sits between the analyse and render passes. It holds a header, the tracks found
//! by analysis, and an append-only list of review revisions. It never holds recognised text,
//! face embeddings, crops or any other face data. The creator is a face track the user marked,
//! not a stored face.

mod error;
mod header;
mod ids;
mod revision;
mod track;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use error::SidecarError;
pub use header::{
    FrameRate, Header, ModelRef, Rotation, SCHEMA_VERSION, SchemaVersion, Settings, SourceInfo,
    TextMode,
};
pub use ids::{
    Confidence, MAX_ID_LEN, MAX_VERSION_LEN, ModelId, ProfileId, Sha256, TrackId, Version,
};
pub use revision::{Edit, Revision};
pub use track::{Decision, DecisionSource, EntityType, Keyframe, Track, TrackClass};

/// Wire form of a sidecar, checked by `TryFrom` before it becomes a [`Sidecar`].
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SidecarRepr {
    header: Header,
    tracks: Vec<Track>,
    #[serde(default)]
    revisions: Vec<Revision>,
}

/// TrustCloak Redact Light sidecar, schema v1.
///
/// Built with [`Sidecar::new`], edited only by appending revisions with
/// [`Sidecar::with_revision`], which returns a new value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "SidecarRepr")]
pub struct Sidecar {
    header: Header,
    tracks: Vec<Track>,
    revisions: Vec<Revision>,
    /// Tracks after every revision is applied. Derived, never serialized.
    #[serde(skip)]
    effective: Vec<Track>,
}

fn check_unique_ids(tracks: &[Track]) -> Result<(), SidecarError> {
    let mut ids: Vec<TrackId> = tracks.iter().map(Track::id).collect();
    ids.sort_unstable();
    match ids.windows(2).find(|pair| pair[0] == pair[1]) {
        Some(pair) => Err(SidecarError::DuplicateTrackId(pair[0])),
        None => Ok(()),
    }
}

fn replay(tracks: &[Track], revisions: &[Revision]) -> Result<Vec<Track>, SidecarError> {
    revisions
        .iter()
        .zip(1u32..)
        .try_fold(tracks.to_vec(), |current, (revision, expected)| {
            if revision.number() != expected {
                return Err(SidecarError::RevisionOutOfOrder {
                    expected,
                    found: revision.number(),
                });
            }
            revision::apply_revision(&current, revision)
        })
}

impl Sidecar {
    /// Builds a sidecar from the analysis pass, with no revisions.
    pub fn new(header: Header, tracks: Vec<Track>) -> Result<Self, SidecarError> {
        Self::build(header, tracks, Vec::new())
    }

    fn build(
        header: Header,
        tracks: Vec<Track>,
        revisions: Vec<Revision>,
    ) -> Result<Self, SidecarError> {
        check_unique_ids(&tracks)?;
        let effective = replay(&tracks, &revisions)?;
        Ok(Self {
            header,
            tracks,
            revisions,
            effective,
        })
    }

    /// Returns a new sidecar with one more revision holding `edits`.
    ///
    /// The revision gets the next number. `self` is not changed, and earlier revisions are
    /// copied unchanged, so history can only grow.
    pub fn with_revision(
        &self,
        created_at_unix_ms: u64,
        edits: Vec<Edit>,
    ) -> Result<Self, SidecarError> {
        let number = self
            .revisions
            .last()
            .map_or(1, |last| last.number().saturating_add(1));
        let revision = Revision::new(number, created_at_unix_ms, edits);
        let effective = revision::apply_revision(&self.effective, &revision)?;
        let revisions = self.revisions.iter().cloned().chain([revision]).collect();
        Ok(Self {
            header: self.header.clone(),
            tracks: self.tracks.clone(),
            revisions,
            effective,
        })
    }

    /// True if `self` is `earlier` with zero or more revisions appended.
    ///
    /// Use this before overwriting a sidecar file to make sure history was not rewritten.
    pub fn extends(&self, earlier: &Sidecar) -> bool {
        self.header == earlier.header
            && self.tracks == earlier.tracks
            && self.revisions.starts_with(&earlier.revisions)
    }

    /// The header.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Tracks as written by the analysis pass, before any revision.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// Review revisions, oldest first.
    pub fn revisions(&self) -> &[Revision] {
        &self.revisions
    }

    /// Tracks after every revision is applied: what the render pass uses.
    pub fn effective_tracks(&self) -> &[Track] {
        &self.effective
    }

    /// Reads and checks a sidecar from JSON.
    pub fn from_json(json: &str) -> Result<Self, SidecarError> {
        Ok(serde_json::from_str(json)?)
    }

    /// Writes the sidecar as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, SidecarError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

impl TryFrom<SidecarRepr> for Sidecar {
    type Error = SidecarError;

    fn try_from(repr: SidecarRepr) -> Result<Self, Self::Error> {
        Self::build(repr.header, repr.tracks, repr.revisions)
    }
}

/// JSON Schema (draft 2020-12) of the sidecar, generated from these types.
pub fn json_schema() -> serde_json::Value {
    serde_json::Value::from(schemars::schema_for!(Sidecar))
}

/// The schema as committed in `schemas/sidecar.v1.schema.json`: pretty JSON plus a newline.
pub fn schema_json_pretty() -> String {
    let mut text = serde_json::to_string_pretty(&json_schema())
        .unwrap_or_else(|_| unreachable!("a JSON value always serializes"));
    text.push('\n');
    text
}
