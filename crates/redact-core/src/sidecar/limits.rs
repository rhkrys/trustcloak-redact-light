//! Size limits for sidecars. They bound memory and time when a file is loaded or edited.
//!
//! The values allow a feature-length video with dense tracking and long review sessions.

/// Largest sidecar JSON text accepted, in bytes (64 MiB).
pub const MAX_SIDECAR_BYTES: usize = 64 * 1024 * 1024;
/// Most tracks in one sidecar, including tracks added in revisions.
pub const MAX_TRACKS: usize = 100_000;
/// Most keyframes in one track (about 4.6 hours at 30 fps, one keyframe per frame).
pub const MAX_KEYFRAMES_PER_TRACK: usize = 500_000;
/// Most revisions in one sidecar.
pub const MAX_REVISIONS: usize = 10_000;
/// Most edits in one revision.
pub const MAX_EDITS_PER_REVISION: usize = 10_000;
/// Most model entries in the header.
pub const MAX_MODELS: usize = 32;
/// Largest `hold_frames` setting (10 seconds at 30 fps).
pub const MAX_HOLD_FRAMES: u32 = 300;
/// Largest `box_padding_percent` setting.
pub const MAX_PADDING_PERCENT: u8 = 100;
