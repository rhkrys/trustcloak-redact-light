//! Small validated value types used by the sidecar.
//!
//! The string types here are the only strings the sidecar can hold. Each is short and
//! pattern-checked, so none of them can carry a sentence of recognised text.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use super::SidecarError;

/// Longest model or profile id.
pub const MAX_ID_LEN: usize = 64;
/// Longest version string.
pub const MAX_VERSION_LEN: usize = 32;
/// Number of hex characters in a SHA-256 digest.
const SHA256_HEX_LEN: usize = 64;
/// Most numeric parts in a version (`1.2.3.4`).
const MAX_VERSION_PARTS: usize = 4;

/// Pattern every SHA-256 value matches.
pub const SHA256_PATTERN: &str = "^[0-9a-f]{64}$";
/// Pattern every model and profile id matches.
pub const ID_PATTERN: &str = "^[a-z0-9][a-z0-9._-]{0,63}$";
/// Pattern every version matches.
pub const VERSION_PATTERN: &str = r"^[0-9]+(\.[0-9]+){0,3}(-(alpha|beta|rc)(\.[0-9]+)?)?$";

fn is_sha256(value: &str) -> bool {
    value.len() == SHA256_HEX_LEN
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_id(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    let allowed_first = first.is_ascii_lowercase() || first.is_ascii_digit();
    value.len() <= MAX_ID_LEN
        && allowed_first
        && bytes.all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'_' | b'-')
        })
}

fn is_digits(part: &str) -> bool {
    !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_version(value: &str) -> bool {
    if value.len() > MAX_VERSION_LEN {
        return false;
    }
    let (numbers, suffix) = match value.split_once('-') {
        Some((numbers, suffix)) => (numbers, Some(suffix)),
        None => (value, None),
    };
    let parts: Vec<&str> = numbers.split('.').collect();
    if parts.len() > MAX_VERSION_PARTS || !parts.iter().all(|part| is_digits(part)) {
        return false;
    }
    match suffix {
        None => true,
        Some(suffix) => {
            let (label, number) = match suffix.split_once('.') {
                Some((label, number)) => (label, Some(number)),
                None => (suffix, None),
            };
            matches!(label, "alpha" | "beta" | "rc") && number.is_none_or(is_digits)
        }
    }
}

macro_rules! checked_string {
    (
        $(#[$meta:meta])*
        $name:ident, $check:path, $error:expr, $pattern:expr, $max:expr
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl $name {
            /// Checks `value` and wraps it. The error never contains the value.
            pub fn parse(value: &str) -> Result<Self, SidecarError> {
                if $check(value) {
                    Ok(Self(value.to_owned()))
                } else {
                    Err($error)
                }
            }

            /// The checked value.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl TryFrom<String> for $name {
            type Error = SidecarError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::parse(&value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "string",
                    "pattern": $pattern,
                    "minLength": 1,
                    "maxLength": $max,
                })
            }
        }
    };
}

checked_string!(
    /// A lowercase hex SHA-256 digest, for example of the source video or a model file.
    Sha256,
    is_sha256,
    SidecarError::InvalidSha256,
    SHA256_PATTERN,
    SHA256_HEX_LEN
);

checked_string!(
    /// A model id such as `blazeface-full-range`, matching `^[a-z0-9][a-z0-9._-]{0,63}$`.
    ModelId,
    is_id,
    SidecarError::InvalidIdentifier,
    ID_PATTERN,
    MAX_ID_LEN
);

checked_string!(
    /// A profile id such as `default` or `safety`, matching `^[a-z0-9][a-z0-9._-]{0,63}$`.
    ProfileId,
    is_id,
    SidecarError::InvalidIdentifier,
    ID_PATTERN,
    MAX_ID_LEN
);

checked_string!(
    /// A numeric version such as `0.1.0`, `4.0` or `1.2.0-rc.1`.
    Version,
    is_version,
    SidecarError::InvalidVersion,
    VERSION_PATTERN,
    MAX_VERSION_LEN
);

/// Identifier of a track, unique within one sidecar.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct TrackId(u32);

impl TrackId {
    /// Wraps a raw id.
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    /// The raw id.
    pub const fn get(self) -> u32 {
        self.0
    }
}

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A detector or classifier confidence: a finite number from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Confidence(f32);

impl Confidence {
    /// Full confidence, used for boxes the user draws by hand.
    pub const CERTAIN: Self = Self(1.0);

    /// Checks that `value` is finite and within `0.0..=1.0`.
    pub fn new(value: f32) -> Result<Self, SidecarError> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(SidecarError::InvalidConfidence)
        }
    }

    /// The raw value.
    pub const fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for Confidence {
    type Error = SidecarError;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Confidence> for f32 {
    fn from(value: Confidence) -> Self {
        value.0
    }
}

impl JsonSchema for Confidence {
    fn schema_name() -> Cow<'static, str> {
        "Confidence".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "number", "minimum": 0.0, "maximum": 1.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_accepts_only_64_lowercase_hex() {
        assert!(Sha256::parse(&"a".repeat(64)).is_ok());
        assert!(Sha256::parse(&"A".repeat(64)).is_err());
        assert!(Sha256::parse(&"a".repeat(63)).is_err());
        assert!(Sha256::parse(&"g".repeat(64)).is_err());
    }

    #[test]
    fn ids_follow_the_slug_pattern() {
        assert!(ModelId::parse("pp-ocrv4-det").is_ok());
        assert!(ModelId::parse("yolox_s.v1").is_ok());
        assert!(ModelId::parse("").is_err());
        assert!(ModelId::parse("-leading-dash").is_err());
        assert!(ModelId::parse("alice@example.com").is_err());
        assert!(ProfileId::parse(&"a".repeat(MAX_ID_LEN + 1)).is_err());
    }

    #[test]
    fn versions_are_numeric_with_optional_prerelease() {
        for good in ["1", "0.1.0", "4.0", "1.2.3.4", "1.0.0-rc.1", "2.0-beta"] {
            assert!(Version::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "v1",
            "1..2",
            "1.2.3.4.5",
            "1.0-dev",
            "1.0-rc.x",
            "1.0-rc.",
        ] {
            assert!(Version::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn confidence_rejects_out_of_range_and_nan() {
        assert!(Confidence::new(0.0).is_ok());
        assert!(Confidence::new(1.0).is_ok());
        assert!(Confidence::new(-0.1).is_err());
        assert!(Confidence::new(1.1).is_err());
        assert!(Confidence::new(f32::NAN).is_err());
    }
}
