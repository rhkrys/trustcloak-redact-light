//! Core of TrustCloak Redact Light: the sidecar model, the two-pass pipeline, the fail-safe
//! rules and the plug-in traits (`FrameSource`, `OutputSink`, `Profile`, `EventHook`, `Detector`,
//! `TextClassifier`).
//!
//! Placeholder crate created by task T01. It holds no logic yet.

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
