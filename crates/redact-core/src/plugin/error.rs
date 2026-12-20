//! Error type shared by all plug-in traits.

use crate::sidecar::SidecarError;

/// Why a plug-in call failed.
///
/// Messages are `&'static str` on purpose: an implementation cannot put runtime strings, such
/// as recognised text, into them.
#[derive(Debug, thiserror::Error)]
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
    /// Reading or writing failed.
    #[error("input/output error")]
    Io(#[from] std::io::Error),
    /// A backend (inference runtime, ffmpeg ...) failed.
    #[error("{what} failed")]
    Backend {
        /// Which backend step failed.
        what: &'static str,
        /// The underlying error.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A sidecar value was invalid.
    #[error("sidecar error")]
    Sidecar(#[from] SidecarError),
}
