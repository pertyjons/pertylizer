//! Native file publication identity, independent of authored and runtime identity.
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An opaque 256-bit publication witness. Equality conveys no temporal ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct PublicationId([u8; 32]);

#[derive(Debug, thiserror::Error)]
pub enum PublicationError {
    #[error("publication identity must contain exactly 64 lowercase hexadecimal digits")]
    InvalidToken,
    #[error("cannot obtain publication entropy: {0}")]
    Entropy(#[from] getrandom::Error),
}

impl PublicationId {
    /// Mint once per actual publication attempt, before changing its destination.
    pub fn generate() -> Result<Self, PublicationError> {
        Self::generate_with(getrandom::fill)
    }

    fn generate_with(
        entropy: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<Self, PublicationError> {
        let mut bytes = [0; 32];
        entropy(&mut bytes)?;
        Ok(Self(bytes))
    }
}

/// Every 256-bit representation is valid; this does not attest its entropy source.
impl From<[u8; 32]> for PublicationId {
    fn from(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
}

impl TryFrom<&str> for PublicationId {
    type Error = PublicationError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        if value.len() != 64 {
            return Err(PublicationError::InvalidToken);
        }
        let mut bytes = [0; 32];
        for (byte, pair) in bytes.iter_mut().zip(value.as_bytes().as_chunks::<2>().0) {
            let digit = |value| match value {
                b'0'..=b'9' => Ok(value - b'0'),
                b'a'..=b'f' => Ok(value - b'a' + 10),
                _ => Err(PublicationError::InvalidToken),
            };
            *byte = digit(pair[0])? * 16 + digit(pair[1])?;
        }
        Ok(Self(bytes))
    }
}

impl std::fmt::Display for PublicationId {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for byte in self.0 {
            write!(output, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl Serialize for PublicationId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for PublicationId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::try_from(value.as_str()).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_byte_values_round_trip_in_the_closed_hex_representation() {
        for byte in u8::MIN..=u8::MAX {
            let id = PublicationId::from([byte; 32]);
            let text = serde_json::to_string(&id).unwrap();
            assert_eq!(text.len(), 66);
            assert_eq!(serde_json::from_str::<PublicationId>(&text).unwrap(), id);
        }
    }

    #[test]
    fn malformed_tokens_and_non_strings_are_rejected() {
        for value in [
            "".into(),
            "0".repeat(63),
            "0".repeat(65),
            "A".repeat(64),
            "g".repeat(64),
            "é".repeat(32),
            " ".repeat(64),
        ] {
            assert!(PublicationId::try_from(value.as_str()).is_err());
        }
        for text in ["null", "0", "[]", "{}", "true"] {
            assert!(serde_json::from_str::<PublicationId>(text).is_err());
        }
    }

    #[test]
    fn partial_entropy_failure_never_produces_an_identity() {
        let result = PublicationId::generate_with(|bytes| {
            bytes.fill(7);
            Err(getrandom::Error::UNSUPPORTED)
        });
        assert!(matches!(result, Err(PublicationError::Entropy(_))));
    }
}
