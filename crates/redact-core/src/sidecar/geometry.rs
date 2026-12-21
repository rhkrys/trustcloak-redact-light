//! Boxes in frame pixels. The one place box rules live, shared by keyframes and detections.

use super::SidecarError;

/// An axis-aligned box in frame pixels: `x`, `y` of the top-left corner, then width and height.
///
/// Coordinates are finite; width and height are positive. `x` and `y` may be negative after
/// padding near an edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl BoundingBox {
    /// Checks that all values are finite and the size is positive.
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Result<Self, SidecarError> {
        if !(x.is_finite() && y.is_finite()) {
            return Err(SidecarError::InvalidBox("position must be finite"));
        }
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return Err(SidecarError::InvalidBox("size must be positive"));
        }
        Ok(Self { x, y, w, h })
    }

    /// Box as `(x, y, w, h)`.
    pub const fn rect(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.w, self.h)
    }

    /// True if the box covers at least part of a `width` x `height` frame.
    pub fn overlaps_frame(&self, width: u32, height: u32) -> bool {
        // Frame sizes are far below 2^24, so the conversion to f32 is exact.
        let (width, height) = (width as f32, height as f32);
        self.x < width && self.y < height && self.x + self.w > 0.0 && self.y + self.h > 0.0
    }
}
