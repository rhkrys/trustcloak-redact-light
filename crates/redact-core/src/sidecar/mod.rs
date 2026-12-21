//! Sidecar schema v1 (`video.trustcloak.json`).
//!
//! The sidecar sits between the analyse and render passes. It holds a header, the tracks found
//! by analysis, and an append-only list of review revisions. It never holds recognised text,
//! face embeddings, crops or any other face data. The creator and guests are face tracks the
//! user marked, not stored faces; everyone else is blurred.
//!
//! Reading is two steps: `serde` parses the JSON shape (the `*Repr` wire types, which are also
//! the source of the JSON Schema), then Rust checks the rules the schema cannot express. Box
//! positions and timings can still hint at what was hidden, so a sidecar is a private file.

mod error;
mod geometry;
mod header;
mod ids;
mod limits;
mod revision;
mod track;

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

pub use error::{JsonCategory, Limit, SidecarError};
pub use geometry::BoundingBox;
pub use header::{
    FrameRate, Header, ModelRef, Rotation, SCHEMA_VERSION, SchemaVersion, Settings, SourceInfo,
    TextMode,
};
pub use ids::{
    Confidence, ID_PATTERN, MAX_ID_LEN, MAX_VERSION_LEN, ModelId, ProfileId, SHA256_PATTERN,
    Sha256, TrackId, VERSION_PATTERN, Version,
};
pub use limits::{
    MAX_EDITS_PER_REVISION, MAX_HOLD_FRAMES, MAX_KEYFRAMES_PER_TRACK, MAX_MODELS,
    MAX_PADDING_PERCENT, MAX_REVISIONS, MAX_SIDECAR_BYTES, MAX_TRACKS,
};
pub use revision::{Edit, Revision};
pub use track::{Decision, DecisionSource, EntityType, Keyframe, Track, TrackClass};

use revision::{RevisionRepr, Workspace, check_fits};
use track::TrackRepr;

/// TrustCloak Redact Light sidecar, schema v1.
///
/// Rules the schema cannot express are checked in Rust after parsing: see the `Track`,
/// `Revision` and `Settings` descriptions, and the limits in the documentation.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Sidecar")]
struct SidecarRepr {
    header: Header,
    tracks: Vec<TrackRepr>,
    #[serde(default)]
    revisions: Vec<RevisionRepr>,
}

/// TrustCloak Redact Light sidecar, schema v1.
///
/// Built with [`Sidecar::new`], edited only by appending revisions with
/// [`Sidecar::with_revision`], which returns a new value. Tracks are shared through `Arc`, so
/// an edit copies only the track it changes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sidecar {
    header: Arc<Header>,
    tracks: Vec<Arc<Track>>,
    revisions: Vec<Arc<Revision>>,
    /// Tracks after every revision is applied. Derived, never serialized.
    #[serde(skip)]
    effective: Vec<Arc<Track>>,
}

fn check_header(header: &Header) -> Result<(), SidecarError> {
    if header.models.len() > MAX_MODELS {
        return Err(SidecarError::TooLarge(Limit::Models));
    }
    header.settings.validate()
}

fn check_tracks(header: &Header, tracks: &[Arc<Track>]) -> Result<(), SidecarError> {
    if tracks.len() > MAX_TRACKS {
        return Err(SidecarError::TooLarge(Limit::Tracks));
    }
    if let Some(guest) = tracks
        .iter()
        .find(|track| track.decision_source() == DecisionSource::GuestMark)
    {
        return Err(SidecarError::GuestMarkNotFromUser(guest.id()));
    }
    let mut ids: Vec<TrackId> = tracks.iter().map(|track| track.id()).collect();
    ids.sort_unstable();
    if let Some(pair) = ids.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(SidecarError::DuplicateTrackId(pair[0]));
    }
    tracks
        .iter()
        .try_for_each(|track| check_fits(&header.source, track))
}

fn check_revision_order(previous: Option<&Revision>, next: &Revision) -> Result<(), SidecarError> {
    let expected = previous.map_or(Some(1), |p| p.number().checked_add(1));
    if expected != Some(next.number()) {
        return Err(SidecarError::RevisionOutOfOrder);
    }
    if previous.is_some_and(|p| next.created_at_unix_ms() < p.created_at_unix_ms()) {
        return Err(SidecarError::RevisionTimeWentBackwards);
    }
    Ok(())
}

impl Sidecar {
    /// Builds a sidecar from the analysis pass, with no revisions.
    pub fn new(header: Header, tracks: Vec<Track>) -> Result<Self, SidecarError> {
        Self::build(
            header,
            tracks.into_iter().map(Arc::new).collect(),
            Vec::new(),
        )
    }

    fn build(
        header: Header,
        tracks: Vec<Arc<Track>>,
        revisions: Vec<Revision>,
    ) -> Result<Self, SidecarError> {
        check_header(&header)?;
        check_tracks(&header, &tracks)?;
        if revisions.len() > MAX_REVISIONS {
            return Err(SidecarError::TooLarge(Limit::Revisions));
        }
        let mut workspace = Workspace::new(&header.source, tracks.clone());
        let mut previous = None;
        for revision in &revisions {
            check_revision_order(previous, revision)?;
            workspace.apply_revision(revision)?;
            previous = Some(revision);
        }
        let effective = workspace.into_tracks();
        Ok(Self {
            header: Arc::new(header),
            tracks,
            revisions: revisions.into_iter().map(Arc::new).collect(),
            effective,
        })
    }

    /// Returns a new sidecar with one more revision holding `edits`.
    ///
    /// The revision gets the next number and must not be older than the last one. `self` is
    /// not changed; tracks and earlier revisions are shared, not copied, so history only grows
    /// and an edit costs about as much as the tracks it touches.
    pub fn with_revision(
        &self,
        created_at_unix_ms: u64,
        edits: Vec<Edit>,
    ) -> Result<Self, SidecarError> {
        if self.revisions.len() >= MAX_REVISIONS {
            return Err(SidecarError::TooLarge(Limit::Revisions));
        }
        let number = u32::try_from(self.revisions.len() + 1)
            .map_err(|_| SidecarError::TooLarge(Limit::Revisions))?;
        let revision = Revision::new(number, created_at_unix_ms, edits);
        check_revision_order(self.revisions.last().map(Arc::as_ref), &revision)?;
        let mut workspace = Workspace::new(&self.header.source, self.effective.clone());
        workspace.apply_revision(&revision)?;
        let effective = workspace.into_tracks();
        let revisions = self
            .revisions
            .iter()
            .cloned()
            .chain([Arc::new(revision)])
            .collect();
        Ok(Self {
            header: Arc::clone(&self.header),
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
    pub fn tracks(&self) -> &[Arc<Track>] {
        &self.tracks
    }

    /// Review revisions, oldest first.
    pub fn revisions(&self) -> &[Arc<Revision>] {
        &self.revisions
    }

    /// Tracks after every revision is applied: what the render pass uses.
    pub fn effective_tracks(&self) -> &[Arc<Track>] {
        &self.effective
    }

    /// Reads and checks a sidecar from JSON of at most [`MAX_SIDECAR_BYTES`].
    ///
    /// Errors never contain input text: see [`SidecarError`].
    pub fn from_json(json: &str) -> Result<Self, SidecarError> {
        if json.len() > MAX_SIDECAR_BYTES {
            return Err(SidecarError::TooLarge(Limit::FileBytes));
        }
        let repr: SidecarRepr = serde_json::from_str(json)?;
        Self::try_from(repr)
    }

    /// Writes the sidecar as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, SidecarError> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}

impl TryFrom<SidecarRepr> for Sidecar {
    type Error = SidecarError;

    fn try_from(repr: SidecarRepr) -> Result<Self, Self::Error> {
        if repr.tracks.len() > MAX_TRACKS {
            return Err(SidecarError::TooLarge(Limit::Tracks));
        }
        if repr.revisions.len() > MAX_REVISIONS {
            return Err(SidecarError::TooLarge(Limit::Revisions));
        }
        let tracks = repr
            .tracks
            .into_iter()
            .map(|track| track.into_track().map(Arc::new))
            .collect::<Result<Vec<_>, _>>()?;
        let revisions = repr
            .revisions
            .into_iter()
            .map(RevisionRepr::into_revision)
            .collect::<Result<Vec<_>, _>>()?;
        Self::build(repr.header, tracks, revisions)
    }
}

impl<'de> Deserialize<'de> for Sidecar {
    /// Same checks as [`Sidecar::from_json`], except the byte limit, which only applies there.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let repr = SidecarRepr::deserialize(deserializer)?;
        Self::try_from(repr).map_err(serde::de::Error::custom)
    }
}

/// JSON Schema (draft 2020-12) of the sidecar, generated from the wire types.
///
/// The schema checks shape, closed sets and identifier patterns. It cannot express the
/// cross-field rules (for example "automatic decisions never keep"), so validating against it
/// is not enough on its own: load files with [`Sidecar::from_json`].
pub fn json_schema() -> serde_json::Value {
    serde_json::Value::from(schemars::schema_for!(SidecarRepr))
}

/// The schema as committed in `schemas/sidecar.v1.schema.json`: pretty JSON plus a newline.
pub fn schema_json_pretty() -> String {
    let mut text = serde_json::to_string_pretty(&json_schema())
        .unwrap_or_else(|_| unreachable!("a JSON value always serializes"));
    text.push('\n');
    text
}
