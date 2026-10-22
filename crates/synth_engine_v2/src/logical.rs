//! Full authoring node identity at the Sound boundary (PID-INV-005).
//!
//! These plain inputs are not minted by the renderer and are never execution
//! slots, seed hashes or runtime note identities. The caller must validate the
//! complete document census and bindings before admitting a canonical consumer.

use std::num::NonZeroU64;
use thiserror::Error;

/// The entire immutable project namespace, including zero-valued bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct ProjectNamespace([u8; 16]);

impl ProjectNamespace {
    /// Boundary bytes in the same order as the canonical hexadecimal encoding.
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(self) -> [u8; 16] {
        self.0
    }

    pub(crate) const fn words(self) -> [u64; 2] {
        let b = self.0;
        [
            u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]),
            u64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]),
        ]
    }
}

/// A node-only logical identity: declared kind is fixed by this type.
///
/// The ordinal is the full positive u64, not the IR's u32 `NodeId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct LogicalNodeIdentity {
    namespace: ProjectNamespace,
    ordinal: NonZeroU64,
}

impl LogicalNodeIdentity {
    pub const fn new(
        namespace: ProjectNamespace,
        ordinal: u64,
    ) -> Result<Self, LogicalIdentityError> {
        match NonZeroU64::new(ordinal) {
            Some(ordinal) => Ok(Self { namespace, ordinal }),
            None => Err(LogicalIdentityError::ZeroNodeOrdinal),
        }
    }

    pub const fn namespace(self) -> ProjectNamespace {
        self.namespace
    }

    pub const fn ordinal(self) -> u64 {
        self.ordinal.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LogicalIdentityError {
    #[error("a canonical logical node ordinal must be positive")]
    ZeroNodeOrdinal,
}
