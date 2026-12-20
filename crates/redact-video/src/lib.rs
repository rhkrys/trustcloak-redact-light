//! Video input and output: ffmpeg discovery, ffprobe, raw frame pipes, encoders, metadata
//! stripping and source hashing. ffmpeg is always called as a separate program, never linked.
//!
//! Placeholder crate created by task T01. It holds no logic yet.

/// Cargo package name of this crate.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_name_matches_package() {
        assert_eq!(CRATE_NAME, "redact-video");
    }
}
