//! Core of TrustCloak Redact Light: the sidecar model (schema v1), shared frame and detection
//! types, and the plug-in traits (`FrameSource`, `OutputSink`, `Profile`, `EventHook`,
//! `Detector`, `TextClassifier`).
//!
//! Privacy rules enforced by these types:
//! - The sidecar has no field that can hold recognised text or face data. Every string in it is
//!   a short, pattern-checked identifier (hash, version, model or profile id) or a closed enum.
//! - A track is blurred unless the creator or the user says otherwise. Automatic decisions can
//!   never keep a track visible.
//!
//! See `docs/adr/` for the decisions behind this crate.

pub mod frame;
pub mod plugin;
pub mod sidecar;

/// Cargo package name of this crate.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, "redact-core");
    }
}
