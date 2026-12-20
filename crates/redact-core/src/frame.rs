//! Frames and detections passed between plug-ins.

use std::num::NonZeroU32;

use crate::plugin::PluginError;
use crate::sidecar::{Confidence, EntityType, TrackClass};

pub use crate::sidecar::BoundingBox;

/// Bytes per pixel in packed RGB24.
const RGB24_BYTES_PER_PIXEL: usize = 3;

fn rgb24_len(width: NonZeroU32, height: NonZeroU32) -> Result<usize, PluginError> {
    usize::try_from(width.get())
        .ok()
        .zip(usize::try_from(height.get()).ok())
        .and_then(|(w, h)| w.checked_mul(h))
        .and_then(|pixels| pixels.checked_mul(RGB24_BYTES_PER_PIXEL))
        .ok_or(PluginError::InvalidInput("frame dimensions too large"))
}

/// One decoded video frame in packed RGB24, rows top to bottom, no padding.
///
/// A frame is a reusable buffer: a [`FrameSource`](crate::plugin::FrameSource) fills the same
/// `Frame` again and again with [`Frame::reset`] and [`Frame::data_mut`], so decoding does not
/// allocate per frame. The buffer length always equals `width * height * 3`.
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
        if rgb24_len(width, height)? != data.len() {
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

    /// A black frame with index 0, ready to be filled by a source.
    pub fn blank_rgb24(width: NonZeroU32, height: NonZeroU32) -> Result<Self, PluginError> {
        let len = rgb24_len(width, height)?;
        Self::rgb24(0, width, height, vec![0; len])
    }

    /// Prepares the buffer for the next frame, reusing its allocation where it fits.
    ///
    /// Pixel contents are unspecified afterwards; the caller overwrites them.
    pub fn reset(
        &mut self,
        index: u64,
        width: NonZeroU32,
        height: NonZeroU32,
    ) -> Result<(), PluginError> {
        let len = rgb24_len(width, height)?;
        self.data.resize(len, 0);
        self.index = index;
        self.width = width;
        self.height = height;
        Ok(())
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

    /// Pixel bytes, for a source to fill. The length cannot change.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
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
