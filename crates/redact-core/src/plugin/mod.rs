//! Plug-in traits: the stable extension points of the core.
//!
//! Rust has no runtime plug-ins, so these traits are the boundary at crate level. The
//! open-source crates implement them for files, MP4 output, the built-in profiles and the v1
//! detectors. Other projects can depend on this crate and add their own implementations; this
//! crate never depends on them. See `docs/adr/0004-extension-boundary.md`.
//!
//! Rules for every implementation:
//! - never write recognised text or face data to disk, logs or errors;
//! - when unsure, report more (detectors) or fail (sinks), never less;
//! - reuse the caller's buffers: frames and result lists are passed in, not returned, so the
//!   per-frame loop does not allocate.
//!
//! All traits are object-safe and `Send + Sync`.

mod error;
mod events;
mod text;

use crate::frame::{Detection, Frame};
use crate::sidecar::{EntityType, ModelRef, ProfileId, Settings, SourceInfo, TrackClass};

pub use error::PluginError;
pub use events::{PipelineEvent, Stage};
pub use text::EntityMatch;

/// Produces decoded frames, for example from a video file through ffmpeg.
pub trait FrameSource: Send + Sync {
    /// Facts about the source, known before the first frame.
    fn source_info(&self) -> &SourceInfo;

    /// Fills `frame` with the next frame (using [`Frame::reset`] and [`Frame::data_mut`]) and
    /// returns `true`, or returns `false` at the end of the stream.
    fn next_frame(&mut self, frame: &mut Frame) -> Result<bool, PluginError>;
}

/// Receives rendered frames, for example an MP4 writer.
///
/// Fail-safe contract: nothing may appear at the final output location until [`finish`]
/// returns `Ok`. Dropping a sink without a successful `finish` must discard partial output.
///
/// [`finish`]: OutputSink::finish
pub trait OutputSink: Send + Sync {
    /// Writes one rendered frame. Frames arrive in order.
    fn write_frame(&mut self, frame: &Frame) -> Result<(), PluginError>;

    /// Flushes, verifies and commits the output. Later writes must fail.
    fn finish(&mut self) -> Result<(), PluginError>;
}

/// A named set of default settings, such as `default` or `safety`.
pub trait Profile: Send + Sync {
    /// Profile id, written to the sidecar settings.
    fn id(&self) -> ProfileId;

    /// Settings this profile starts from. Users may override them.
    fn default_settings(&self) -> Settings;
}

/// Observes pipeline progress, for example a local log.
///
/// Events carry counts and stages only, never content.
pub trait EventHook: Send + Sync {
    /// Called for every event. The caller decides whether an error stops the run.
    fn on_event(&self, event: &PipelineEvent) -> Result<(), PluginError>;
}

/// Finds objects to redact in a frame.
pub trait Detector: Send + Sync {
    /// Model the detector runs, recorded in the sidecar header. `None` for rule-based detectors.
    fn model(&self) -> Option<&ModelRef>;

    /// Classes this detector can report.
    fn classes(&self) -> &[TrackClass];

    /// Appends the detections in `frame` to `out` (the caller clears it between frames).
    /// When unsure, report the detection: the tracker and review can drop it later, but a
    /// missed bystander cannot be fixed.
    fn detect(&mut self, frame: &Frame, out: &mut Vec<Detection>) -> Result<(), PluginError>;
}

/// Finds personal details in one line of recognised text.
///
/// The text exists only in memory for the length of the call. Results are byte ranges and
/// entity types, never the text. The optional v2 address and name helper implements this over
/// a local JSON stdin/stdout protocol; see `docs/adr/0005-text-classifier-protocol.md`.
pub trait TextClassifier: Send + Sync {
    /// Entity types this classifier can report.
    fn entity_types(&self) -> &[EntityType];

    /// Appends the matches in `text` to `out`. Implementations must not store, log or return
    /// the text.
    fn classify(&mut self, text: &str, out: &mut Vec<EntityMatch>) -> Result<(), PluginError>;
}
