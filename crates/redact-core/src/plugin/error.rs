//! Error type shared by all plug-in traits.

use std::io;

use crate::sidecar::SidecarError;

/// Why a plug-in call failed.
///
/// No variant can carry a runtime string or an arbitrary source error: messages are static
/// strings, I/O failures keep only their [`io::ErrorKind`], and sidecar errors are already
/// sanitised. This closes the path by which recognised text could reach logs through an error.
/// Implementations that need detail for debugging should map it to a static code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PluginError {
    /// The caller passed a value the plug-in cannot accept.
    #[error("invalid input: {0}")]
    InvalidInput(&'static str),
    /// The plug-in does not support this request.
    #[error("not supported: {0}")]
    Unsupported(&'static str),
    /// A helper process or stream broke the expected protocol.
    #[error("protocol error: {0}")]
    Protocol(&'static str),
    /// A backend step (inference runtime, ffmpeg ...) failed. The text names the step.
    #[error("{0} failed")]
    Backend(&'static str),
    /// Reading or writing failed. Only the kind is kept.
    #[error("input/output error: {0}")]
    Io(io::ErrorKind),
    /// A sidecar value was invalid.
    #[error("sidecar error: {0}")]
    Sidecar(#[from] SidecarError),
}

impl From<io::Error> for PluginError {
    /// Keeps the kind only; the message and any inner error are dropped.
    fn from(error: io::Error) -> Self {
        Self::Io(error.kind())
    }
}
