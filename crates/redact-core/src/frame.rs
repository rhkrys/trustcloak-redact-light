//! Frames and detections passed between plug-ins.

use std::num::NonZeroU32;

use crate::plugin::PluginError;
use crate::sidecar::{Confidence, EntityType, TrackClass};

/// Bytes per pixel in packed RGB24.
const RGB24_BYTES_PER_PIXEL: usize = 3;

/// One decoded video frame in packed RGB24, rows top to bottom, no padding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    index: u64,
    width: NonZeroU32,
    height: NonZeroU32,
    data: Vec<u8>,
}

impl Frame {
    /// Wraps an RGB24 buffer. Fails if `data` is not exactly `width * height * 3` bytes.
    pub fn rgb24(
        index: u64,
        width: NonZeroU32,
        height: NonZeroU32,
        data: Vec<u8>,
    ) -> Result<Self, PluginError> {
        let expected = usize::try_from(width.get())
            .ok()
            .zip(usize::try_from(height.get()).ok())
            .and_then(|(w, h)| w.checked_mul(h))
            .and_then(|pixels| pixels.checked_mul(RGB24_BYTES_PER_PIXEL));
        if expected != Some(data.len()) {
            return Err(PluginError::InvalidInput(
                "frame buffer size does not match dimensions",
            ));
        }
        Ok(Self {
            index,
            width,
            height,
            data,
        })
    }

    /// Frame number (0-based, in decode order).
    pub const fn index(&self) -> u64 {
        self.index
    }

    /// Width in pixels.
    pub const fn width(&self) -> NonZeroU32 {
        self.width
    }

    /// Height in pixels.
    pub const fn height(&self) -> NonZeroU32 {
        self.height
    }

    /// Pixel bytes.
    pub fn data(&self) -> &[u8] {
        &self.data
    }
}

/// An axis-aligned box in frame pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl BoundingBox {
    /// Checks that all values are finite and the size is positive.
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Result<Self, PluginError> {
        let finite = [x, y, w, h].iter().all(|value| value.is_finite());
        if !finite || w <= 0.0 || h <= 0.0 {
            return Err(PluginError::InvalidInput(
                "box must be finite with positive size",
            ));
        }
        Ok(Self { x, y, w, h })
    }

    /// Box as `(x, y, w, h)`.
    pub const fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w, self.h)
    }
}

/// One thing a [`Detector`](crate::plugin::Detector) found in one frame.
///
/// There is deliberately no field for recognised text or face features.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detection {
    class: TrackClass,
    entity_type: Option<EntityType>,
    bbox: BoundingBox,
    confidence: Confidence,
}

impl Detection {
    /// Builds a detection. Only `text_pii` detections may carry an entity type.
    pub fn new(
        class: TrackClass,
        entity_type: Option<EntityType>,
        bbox: BoundingBox,
        confidence: Confidence,
    ) -> Result<Self, PluginError> {
        if entity_type.is_some() && class != TrackClass::TextPii {
            return Err(PluginError::InvalidInput(
                "entity type requires class text_pii",
            ));
        }
        Ok(Self {
            class,
            entity_type,
            bbox,
            confidence,
        })
    }

    /// Detected class.
    pub const fn class(&self) -> TrackClass {
        self.class
    }

    /// Kind of personal detail, for `text_pii`.
    pub const fn entity_type(&self) -> Option<EntityType> {
        self.entity_type
    }

    /// Where it is.
    pub const fn bbox(&self) -> BoundingBox {
        self.bbox
    }

    /// Detector score.
    pub const fn confidence(&self) -> Confidence {
        self.confidence
    }
}
