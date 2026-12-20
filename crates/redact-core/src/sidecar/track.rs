//! Tracks: one object followed through the video, with its boxes and blur decision.

use serde::{Deserialize, Serialize};

use schemars::JsonSchema;

use super::{Confidence, SidecarError, TrackId};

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
    /// The creator marked this face track as their own.
    CreatorMark,
    /// The user changed the decision in review.
    User,
}

type KeyframeTuple = (u64, f32, f32, f32, f32, Confidence);

/// One box at one frame: `[frame, x, y, w, h, conf]` in JSON.
///
/// Coordinates are pixels in the coded (unrotated) frame. `x` and `y` may be negative or
/// reach past the frame edge after padding; `w` and `h` are always positive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "KeyframeTuple", into = "KeyframeTuple")]
pub struct Keyframe {
    frame: u64,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    conf: Confidence,
}

impl Keyframe {
    /// Checks and builds a keyframe.
    pub fn new(
        frame: u64,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        conf: Confidence,
    ) -> Result<Self, SidecarError> {
        if !(x.is_finite() && y.is_finite()) {
            return Err(SidecarError::InvalidKeyframe("position must be finite"));
        }
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return Err(SidecarError::InvalidKeyframe("size must be positive"));
        }
        Ok(Self {
            frame,
            x,
            y,
            w,
            h,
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

    /// Box as `(x, y, w, h)`.
    pub const fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w, self.h)
    }

    /// Detector confidence for this box.
    pub const fn confidence(&self) -> Confidence {
        self.conf
    }
}

impl TryFrom<KeyframeTuple> for Keyframe {
    type Error = SidecarError;

    fn try_from((frame, x, y, w, h, conf): KeyframeTuple) -> Result<Self, Self::Error> {
        Self::new(frame, x, y, w, h, conf)
    }
}

impl From<Keyframe> for KeyframeTuple {
    fn from(k: Keyframe) -> Self {
        (k.frame, k.x, k.y, k.w, k.h, k.conf)
    }
}

/// Wire form of a track, checked by `TryFrom` before it becomes a [`Track`].
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct TrackRepr {
    id: TrackId,
    class: TrackClass,
    #[serde(default)]
    entity_type: Option<EntityType>,
    keyframes: Vec<Keyframe>,
    #[serde(default)]
    decision: Decision,
    #[serde(default)]
    decision_source: DecisionSource,
    min_confidence: Confidence,
    max_confidence: Confidence,
}

/// One object followed through the video.
///
/// Invariants, checked on every construction and on deserialization:
/// - at least one keyframe, in strictly increasing frame order;
/// - `min_confidence`/`max_confidence` match the keyframes;
/// - only `text_pii` tracks have an `entity_type`;
/// - `keep` is never an automatic decision; `creator_mark` means keep on a face track;
/// - manual tracks always have decision source `user`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "TrackRepr")]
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

fn confidence_range(keyframes: &[Keyframe]) -> Option<(Confidence, Confidence)> {
    let first = keyframes.first()?.conf;
    Some(keyframes.iter().fold((first, first), |(low, high), k| {
        let low = if k.conf < low { k.conf } else { low };
        let high = if k.conf > high { k.conf } else { high };
        (low, high)
    }))
}

fn check_decision(
    id: TrackId,
    class: TrackClass,
    decision: Decision,
    source: DecisionSource,
) -> Result<(), SidecarError> {
    match (source, decision) {
        (DecisionSource::Auto, Decision::Keep) => Err(SidecarError::AutoKeepNotAllowed(id)),
        (DecisionSource::CreatorMark, Decision::Blur) => Err(SidecarError::CreatorMarkNotFace(id)),
        (DecisionSource::CreatorMark, _) if class != TrackClass::Face => {
            Err(SidecarError::CreatorMarkNotFace(id))
        }
        _ if class == TrackClass::Manual && source != DecisionSource::User => {
            Err(SidecarError::ManualNotUser(id))
        }
        _ => Ok(()),
    }
}

impl Track {
    fn build(
        repr: TrackRepr,
        stored_range: Option<(Confidence, Confidence)>,
    ) -> Result<Self, SidecarError> {
        let id = repr.id;
        let (low, high) =
            confidence_range(&repr.keyframes).ok_or(SidecarError::EmptyKeyframes(id))?;
        let increasing = repr
            .keyframes
            .windows(2)
            .all(|pair| pair[0].frame < pair[1].frame);
        if !increasing {
            return Err(SidecarError::KeyframesNotIncreasing(id));
        }
        if stored_range.is_some_and(|stored| stored != (low, high)) {
            return Err(SidecarError::ConfidenceRangeMismatch(id));
        }
        if repr.entity_type.is_some() && repr.class != TrackClass::TextPii {
            return Err(SidecarError::EntityTypeNotAllowed(id));
        }
        check_decision(id, repr.class, repr.decision, repr.decision_source)?;
        Ok(Self {
            id,
            class: repr.class,
            entity_type: repr.entity_type,
            keyframes: repr.keyframes,
            decision: repr.decision,
            decision_source: repr.decision_source,
            min_confidence: low,
            max_confidence: high,
        })
    }

    fn to_repr(&self) -> TrackRepr {
        TrackRepr {
            id: self.id,
            class: self.class,
            entity_type: self.entity_type,
            keyframes: self.keyframes.clone(),
            decision: self.decision,
            decision_source: self.decision_source,
            min_confidence: self.min_confidence,
            max_confidence: self.max_confidence,
        }
    }

    /// A track from the analysis pass. Its decision is `blur`, source `auto`.
    pub fn detected(
        id: TrackId,
        class: TrackClass,
        entity_type: Option<EntityType>,
        keyframes: Vec<Keyframe>,
    ) -> Result<Self, SidecarError> {
        let repr = TrackRepr {
            id,
            class,
            entity_type,
            keyframes,
            decision: Decision::Blur,
            decision_source: DecisionSource::Auto,
            min_confidence: Confidence::CERTAIN,
            max_confidence: Confidence::CERTAIN,
        };
        Self::build(repr, None)
    }

    /// A box the user drew by hand. Its decision is `blur`, source `user`.
    pub fn manual(id: TrackId, keyframes: Vec<Keyframe>) -> Result<Self, SidecarError> {
        let repr = TrackRepr {
            id,
            class: TrackClass::Manual,
            entity_type: None,
            keyframes,
            decision: Decision::Blur,
            decision_source: DecisionSource::User,
            min_confidence: Confidence::CERTAIN,
            max_confidence: Confidence::CERTAIN,
        };
        Self::build(repr, None)
    }

    /// A copy of this track with a new decision.
    pub fn with_decision(
        &self,
        decision: Decision,
        source: DecisionSource,
    ) -> Result<Self, SidecarError> {
        let repr = TrackRepr {
            decision,
            decision_source: source,
            ..self.to_repr()
        };
        Self::build(repr, None)
    }

    /// A copy of this track with new keyframes. The confidence range is recomputed.
    pub fn with_keyframes(&self, keyframes: Vec<Keyframe>) -> Result<Self, SidecarError> {
        let repr = TrackRepr {
            keyframes,
            ..self.to_repr()
        };
        Self::build(repr, None)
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

impl TryFrom<TrackRepr> for Track {
    type Error = SidecarError;

    fn try_from(repr: TrackRepr) -> Result<Self, Self::Error> {
        let stored = (repr.min_confidence, repr.max_confidence);
        Self::build(repr, Some(stored))
    }
}
