//! Tracks: one object followed through the video, with its boxes and blur decision.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::limits::MAX_KEYFRAMES_PER_TRACK;
use super::{BoundingBox, Confidence, Limit, SidecarError, TrackId};

/// What kind of thing a track follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrackClass {
    /// A face found by the face detector.
    Face,
    /// A licence plate.
    Plate,
    /// On-screen text that matched a personal-detail pattern. See `entity_type`.
    TextPii,
    /// On-screen text redacted because "blur all text" was on.
    TextAny,
    /// A head region from the person detector, used when the face is too small or turned away.
    PersonHead,
    /// A box drawn by the user.
    Manual,
}

/// Kind of personal detail a `text_pii` track hides. The text itself is never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[non_exhaustive]
pub enum EntityType {
    /// E-mail address.
    Email,
    /// Phone number.
    Phone,
    /// Payment card number (Luhn checked).
    Card,
    /// IBAN.
    Iban,
    /// IPv4 or IPv6 address.
    Ip,
    /// URL that carries a token or secret.
    UrlToken,
    /// API key or other secret.
    ApiKey,
    /// Street address (reported by the optional v2 classifier).
    Address,
    /// Person's name (reported by the optional v2 classifier).
    PersonName,
}

/// Whether a track is blurred in the output. Blur is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// Hide the track (fail-safe default).
    #[default]
    Blur,
    /// Leave the track visible.
    Keep,
}

/// Who made a track's decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DecisionSource {
    /// The analysis pass. Automatic decisions are always `blur`.
    #[default]
    Auto,
    /// The user marked this face track as the creator. Several tracks may carry it (the
    /// tracker can split one person into several tracks).
    CreatorMark,
    /// The user marked this face track as a guest who agreed to appear. Several tracks may
    /// carry it. Like `creator_mark`, it may be set at analysis time from user input (for
    /// example CLI flags) or by a review edit, never by automatic detection.
    GuestMark,
    /// The user changed the decision in review.
    User,
}

type KeyframeTuple = (u64, f32, f32, f32, f32, Confidence);

/// One box at one frame. Serialized as `[frame, x, y, w, h, conf]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(into = "KeyframeTuple")]
pub struct Keyframe {
    frame: u64,
    bbox: BoundingBox,
    conf: Confidence,
}

impl Keyframe {
    /// Checks and builds a keyframe. Box rules are those of [`BoundingBox::new`].
    pub fn new(
        frame: u64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        conf: Confidence,
    ) -> Result<Self, SidecarError> {
        Ok(Self {
            frame,
            bbox: BoundingBox::new(x, y, w, h)?,
            conf,
        })
    }

    /// A box drawn by the user, with full confidence.
    pub fn manual(frame: u64, x: f32, y: f32, w: f32, h: f32) -> Result<Self, SidecarError> {
        Self::new(frame, x, y, w, h, Confidence::CERTAIN)
    }

    /// Frame number (0-based, in decode order).
    pub const fn frame(&self) -> u64 {
        self.frame
    }

    /// The box.
    pub const fn bbox(&self) -> BoundingBox {
        self.bbox
    }

    /// Box as `(x, y, w, h)`.
    pub const fn rect(&self) -> (f32, f32, f32, f32) {
        self.bbox.rect()
    }

    /// Detector confidence for this box.
    pub const fn confidence(&self) -> Confidence {
        self.conf
    }
}

impl From<Keyframe> for KeyframeTuple {
    fn from(k: Keyframe) -> Self {
        let (x, y, w, h) = k.bbox.rect();
        (k.frame, x, y, w, h, k.conf)
    }
}

/// One box at one frame: `[frame, x, y, w, h, conf]`.
///
/// Coordinates are pixels in the coded (unrotated) frame. `x` and `y` may be negative or
/// reach past the frame edge after padding, but the box must touch the frame; `w` and `h` are
/// always positive.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "Keyframe")]
pub(super) struct KeyframeRepr(u64, f32, f32, f32, f32, Confidence);

impl KeyframeRepr {
    pub(super) fn into_keyframe(self) -> Result<Keyframe, SidecarError> {
        let Self(frame, x, y, w, h, conf) = self;
        Keyframe::new(frame, x, y, w, h, conf)
    }
}

/// One object followed through the video.
///
/// Invariants, checked in Rust after parsing (the JSON Schema cannot express them):
/// - 1 to 500,000 keyframes, in strictly increasing frame order;
/// - `min_confidence`/`max_confidence` match the keyframes;
/// - only `text_pii` tracks have an `entity_type`;
/// - manual tracks have decision source `user`; `auto` never keeps; `creator_mark` and
///   `guest_mark` mean keep on a face track and come from the user, never from detection.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Track")]
pub(super) struct TrackRepr {
    id: TrackId,
    class: TrackClass,
    #[serde(default)]
    entity_type: Option<EntityType>,
    keyframes: Vec<KeyframeRepr>,
    #[serde(default)]
    decision: Decision,
    #[serde(default)]
    decision_source: DecisionSource,
    min_confidence: Confidence,
    max_confidence: Confidence,
}

impl TrackRepr {
    pub(super) fn into_track(self) -> Result<Track, SidecarError> {
        if self.keyframes.len() > MAX_KEYFRAMES_PER_TRACK {
            return Err(SidecarError::TooLarge(Limit::KeyframesPerTrack));
        }
        let keyframes = self
            .keyframes
            .into_iter()
            .map(KeyframeRepr::into_keyframe)
            .collect::<Result<Vec<_>, _>>()?;
        let parts = TrackParts {
            id: self.id,
            class: self.class,
            entity_type: self.entity_type,
            keyframes,
            decision: self.decision,
            decision_source: self.decision_source,
        };
        Track::build(parts, Some((self.min_confidence, self.max_confidence)))
    }
}

/// One object followed through the video. See the field rules on [`Track::detected`].
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Track {
    id: TrackId,
    class: TrackClass,
    #[serde(skip_serializing_if = "Option::is_none")]
    entity_type: Option<EntityType>,
    keyframes: Vec<Keyframe>,
    decision: Decision,
    decision_source: DecisionSource,
    min_confidence: Confidence,
    max_confidence: Confidence,
}

struct TrackParts {
    id: TrackId,
    class: TrackClass,
    entity_type: Option<EntityType>,
    keyframes: Vec<Keyframe>,
    decision: Decision,
    decision_source: DecisionSource,
}

fn confidence_range(keyframes: &[Keyframe]) -> Option<(Confidence, Confidence)> {
    let first = keyframes.first()?.conf;
    Some(keyframes.iter().fold((first, first), |(low, high), k| {
        let low = if k.conf < low { k.conf } else { low };
        let high = if k.conf > high { k.conf } else { high };
        (low, high)
    }))
}

/// Decision rules, checked in this order so the error names the first broken rule.
fn check_decision(
    id: TrackId,
    class: TrackClass,
    decision: Decision,
    source: DecisionSource,
) -> Result<(), SidecarError> {
    if class == TrackClass::Manual && source != DecisionSource::User {
        return Err(SidecarError::ManualNotUser(id));
    }
    match source {
        DecisionSource::Auto if decision == Decision::Keep => {
            Err(SidecarError::AutoKeepNotAllowed(id))
        }
        DecisionSource::CreatorMark if class != TrackClass::Face => {
            Err(SidecarError::CreatorMarkNotFace(id))
        }
        DecisionSource::CreatorMark if decision != Decision::Keep => {
            Err(SidecarError::CreatorMarkNotKeep(id))
        }
        DecisionSource::GuestMark if class != TrackClass::Face => {
            Err(SidecarError::GuestMarkNotFace(id))
        }
        DecisionSource::GuestMark if decision != Decision::Keep => {
            Err(SidecarError::GuestMarkNotKeep(id))
        }
        _ => Ok(()),
    }
}

impl Track {
    fn build(
        parts: TrackParts,
        stored_range: Option<(Confidence, Confidence)>,
    ) -> Result<Self, SidecarError> {
        let id = parts.id;
        if parts.keyframes.len() > MAX_KEYFRAMES_PER_TRACK {
            return Err(SidecarError::TooLarge(Limit::KeyframesPerTrack));
        }
        let (low, high) =
            confidence_range(&parts.keyframes).ok_or(SidecarError::EmptyKeyframes(id))?;
        if !parts
            .keyframes
            .windows(2)
            .all(|pair| pair[0].frame < pair[1].frame)
        {
            return Err(SidecarError::KeyframesNotIncreasing(id));
        }
        if stored_range.is_some_and(|stored| stored != (low, high)) {
            return Err(SidecarError::ConfidenceRangeMismatch(id));
        }
        if parts.entity_type.is_some() && parts.class != TrackClass::TextPii {
            return Err(SidecarError::EntityTypeNotAllowed(id));
        }
        check_decision(id, parts.class, parts.decision, parts.decision_source)?;
        Ok(Self {
            id,
            class: parts.class,
            entity_type: parts.entity_type,
            keyframes: parts.keyframes,
            decision: parts.decision,
            decision_source: parts.decision_source,
            min_confidence: low,
            max_confidence: high,
        })
    }

    fn parts_with(&self, keyframes: Vec<Keyframe>) -> TrackParts {
        TrackParts {
            id: self.id,
            class: self.class,
            entity_type: self.entity_type,
            keyframes,
            decision: self.decision,
            decision_source: self.decision_source,
        }
    }

    /// A track from the analysis pass: decision `blur`, source `auto`.
    ///
    /// Rules: 1 to 500,000 keyframes in strictly increasing frame order; only `text_pii`
    /// tracks have an `entity_type`.
    pub fn detected(
        id: TrackId,
        class: TrackClass,
        entity_type: Option<EntityType>,
        keyframes: Vec<Keyframe>,
    ) -> Result<Self, SidecarError> {
        let parts = TrackParts {
            id,
            class,
            entity_type,
            keyframes,
            decision: Decision::Blur,
            decision_source: DecisionSource::Auto,
        };
        Self::build(parts, None)
    }

    /// A box the user drew by hand: class `manual`, decision `blur`, source `user`.
    pub fn manual(id: TrackId, keyframes: Vec<Keyframe>) -> Result<Self, SidecarError> {
        let parts = TrackParts {
            id,
            class: TrackClass::Manual,
            entity_type: None,
            keyframes,
            decision: Decision::Blur,
            decision_source: DecisionSource::User,
        };
        Self::build(parts, None)
    }

    /// A copy of this track with a new decision.
    ///
    /// Rules, in this order: manual tracks need source `user`; `auto` never keeps;
    /// `creator_mark` and `guest_mark` only on face tracks, and only as `keep`.
    pub fn with_decision(
        &self,
        decision: Decision,
        source: DecisionSource,
    ) -> Result<Self, SidecarError> {
        check_decision(self.id, self.class, decision, source)?;
        Ok(Self {
            decision,
            decision_source: source,
            ..self.clone()
        })
    }

    /// A copy of this track with new keyframes. The confidence range is recomputed.
    pub fn with_keyframes(&self, keyframes: Vec<Keyframe>) -> Result<Self, SidecarError> {
        Self::build(self.parts_with(keyframes), None)
    }

    /// Track id.
    pub const fn id(&self) -> TrackId {
        self.id
    }

    /// Track class.
    pub const fn class(&self) -> TrackClass {
        self.class
    }

    /// Kind of personal detail, for `text_pii` tracks.
    pub const fn entity_type(&self) -> Option<EntityType> {
        self.entity_type
    }

    /// Keyframes in frame order.
    pub fn keyframes(&self) -> &[Keyframe] {
        &self.keyframes
    }

    /// Blur or keep.
    pub const fn decision(&self) -> Decision {
        self.decision
    }

    /// Who made the decision.
    pub const fn decision_source(&self) -> DecisionSource {
        self.decision_source
    }

    /// Lowest keyframe confidence.
    pub const fn min_confidence(&self) -> Confidence {
        self.min_confidence
    }

    /// Highest keyframe confidence.
    pub const fn max_confidence(&self) -> Confidence {
        self.max_confidence
    }
}
