//! Closed, independently versioned schema of the EVD-0016 MIDI observation
//! artifact. It shares no field with the frozen audio CSV and carries no clock
//! qualification: every unestablished property is a required literal field.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub(crate) const SCHEMA_VERSION: u32 = 1;
pub(crate) const MAX_CALLBACK_WINDOW: u64 = 262_144;
pub(crate) const MAX_PAYLOAD_PREFIX: usize = 64;
pub(crate) const MAX_QUERY_CAPACITY: u64 = 65_536;
pub(crate) const MAX_TEXT_BYTES: usize = 256;
pub(crate) const MAX_SUBSCRIBERS: usize = 64;
/// The upstream versions whose source the reviewed method audited.
pub(crate) const REVIEWED_MIDIR: &str = "0.11.0";
pub(crate) const REVIEWED_ALSA: &str = "0.11.0";
pub(crate) const REVIEWED_RUSTIX: &str = "1.1.4";

#[derive(Debug, Error, PartialEq, Eq)]
pub(crate) enum ModelError {
    #[error("schema version {0} is not {SCHEMA_VERSION}")]
    SchemaVersion(u32),
    #[error("connection generation must be nonzero")]
    ZeroGeneration,
    #[error("ALSA identifier {0} is outside 0..=255")]
    AlsaIdentifier(i32),
    #[error("expected {expected} lowercase hex digits, got {0:?}", expected = .1)]
    Hex(String, usize),
    #[error("payload prefix {0:?} is not at most {MAX_PAYLOAD_PREFIX} lowercase hex bytes")]
    PayloadPrefix(String),
    #[error("text is empty, longer than {MAX_TEXT_BYTES} bytes, or not printable ASCII")]
    Text,
    #[error("subscriber snapshot exceeds {MAX_SUBSCRIBERS} entries")]
    Subscribers,
}

macro_rules! count_newtype {
    ($(#[$meta:meta])* $name:ident $(, $extra:ident)*) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize $(, $extra)*)]
        #[serde(transparent)]
        #[must_use]
        pub(crate) struct $name(u64);

        impl $name {
            pub(crate) const fn new(value: u64) -> Self {
                Self(value)
            }

            #[allow(dead_code, reason = "not every unit is read back outside the controls")]
            pub(crate) const fn get(self) -> u64 {
                self.0
            }
        }
    };
}

count_newtype!(
    /// Callback-side invocation order, assigned at our callback's entry.
    CallbackSequence
);
count_newtype!(
    /// Cold-side queue-status query order.
    QuerySequence
);
count_newtype!(
    /// midir's callback timestamp: ALSA queue real time truncated to microseconds.
    NativeMicros
);
count_newtype!(
    /// Queue real time returned by an independent status query.
    QueueNanos
);
count_newtype!(
    /// A reading of the attributed observer clock.
    ObserverNanos
);
count_newtype!(
    /// The original callback payload length before our prefix bound.
    PayloadLength
);
count_newtype!(
    /// Queue musical tick returned by a status query.
    QueueTick
);
count_newtype!(
    /// A nonnegative tally of observations; zero is the empty tally.
    Tally,
    Default
);
count_newtype!(
    /// A configured duration in microseconds.
    Micros
);

/// A per-run connection generation; zero is reserved as invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
#[must_use]
pub(crate) struct ConnectionGeneration(u64);

impl ConnectionGeneration {
    pub(crate) const FIRST: Self = Self(1);
}

impl TryFrom<u64> for ConnectionGeneration {
    type Error = ModelError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        if value == 0 {
            return Err(ModelError::ZeroGeneration);
        }
        Ok(Self(value))
    }
}

impl From<ConnectionGeneration> for u64 {
    fn from(value: ConnectionGeneration) -> Self {
        value.0
    }
}

macro_rules! alsa_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        /// Zero is a valid value, never an unavailable sentinel.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        #[must_use]
        pub(crate) struct $name(u8);

        impl $name {
            pub(crate) const fn get(self) -> u8 {
                self.0
            }
        }

        impl TryFrom<i32> for $name {
            type Error = ModelError;

            fn try_from(value: i32) -> Result<Self, Self::Error> {
                u8::try_from(value).map(Self).map_err(|_| ModelError::AlsaIdentifier(value))
            }
        }

        impl From<u8> for $name {
            fn from(value: u8) -> Self {
                Self(value)
            }
        }
    };
}

alsa_id!(
    /// A runtime ALSA sequencer client number; an attribute, never identity.
    AlsaClientId
);
alsa_id!(
    /// A runtime ALSA sequencer port number; an attribute, never identity.
    AlsaPortId
);
alsa_id!(
    /// A runtime ALSA sequencer queue number; an attribute, never identity.
    AlsaQueueId
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AlsaAddress {
    pub(crate) client: AlsaClientId,
    pub(crate) port: AlsaPortId,
}

fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    fn nibble(digit: u8) -> Option<u8> {
        match digit {
            b'0'..=b'9' => Some(digit - b'0'),
            b'a'..=b'f' => Some(digit - b'a' + 10),
            _ => None,
        }
    }
    if !text.len().is_multiple_of(2) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| match pair {
            [high, low] => Some((nibble(*high)? << 4) | nibble(*low)?),
            _ => None,
        })
        .collect()
}

macro_rules! fixed_hex {
    ($(#[$meta:meta])* $name:ident, $bytes:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        #[must_use]
        pub(crate) struct $name([u8; $bytes]);

        impl $name {
            pub(crate) const fn from_bytes(bytes: [u8; $bytes]) -> Self {
                Self(bytes)
            }
        }

        impl TryFrom<String> for $name {
            type Error = ModelError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                decode_hex(&value)
                    .and_then(|bytes| <[u8; $bytes]>::try_from(bytes).ok())
                    .map(Self)
                    .ok_or(ModelError::Hex(value, $bytes * 2))
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                encode_hex(&value.0)
            }
        }
    };
}

fixed_hex!(
    /// A fresh 128-bit run identity, independent of reused native numbers.
    RunId,
    16
);
fixed_hex!(
    /// A SHA-256 digest.
    Sha256Digest,
    32
);

impl RunId {
    pub(crate) fn label(self, role: &str) -> String {
        format!("evd16{role}-{}", encode_hex(&self.0))
    }
}

/// A bounded copy of a callback payload's first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[must_use]
pub(crate) struct PayloadPrefix {
    bytes: [u8; MAX_PAYLOAD_PREFIX],
    len: u8,
}

impl PayloadPrefix {
    pub(crate) const EMPTY: Self = Self {
        bytes: [0; MAX_PAYLOAD_PREFIX],
        len: 0,
    };

    /// Copies at most `limit` bytes without allocating. `limit` is clamped to
    /// the schema bound by construction of the recorder configuration.
    pub(crate) fn copy_bounded(payload: &[u8], limit: usize) -> Self {
        let mut prefix = Self::EMPTY;
        let count = payload.len().min(limit).min(MAX_PAYLOAD_PREFIX);
        if let (Some(target), Some(source)) = (prefix.bytes.get_mut(..count), payload.get(..count))
        {
            target.copy_from_slice(source);
            prefix.len = u8::try_from(count).unwrap_or(0);
        }
        prefix
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..usize::from(self.len)).unwrap_or(&[])
    }
}

impl TryFrom<String> for PayloadPrefix {
    type Error = ModelError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let bytes = decode_hex(&value).ok_or_else(|| ModelError::PayloadPrefix(value.clone()))?;
        if bytes.len() > MAX_PAYLOAD_PREFIX {
            return Err(ModelError::PayloadPrefix(value));
        }
        Ok(Self::copy_bounded(&bytes, MAX_PAYLOAD_PREFIX))
    }
}

impl From<PayloadPrefix> for String {
    fn from(value: PayloadPrefix) -> Self {
        encode_hex(value.as_bytes())
    }
}

/// Bounded printable ASCII, so canonical JSON needs no escaping ambiguity.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
#[must_use]
pub(crate) struct Text(String);

impl Text {
    pub(crate) fn new(value: impl Into<String>) -> Result<Self, ModelError> {
        Self::try_from(value.into())
    }

    /// Replaces non-printable characters so foreign diagnostics remain retainable.
    pub(crate) fn sanitized(value: &str) -> Self {
        let mut clean: String = value
            .chars()
            .map(|c| {
                if c.is_ascii_graphic() || c == ' ' {
                    c
                } else {
                    '?'
                }
            })
            .take(MAX_TEXT_BYTES)
            .collect();
        if clean.is_empty() {
            clean.push('?');
        }
        Self(clean)
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Text {
    type Error = ModelError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let valid = !value.is_empty()
            && value.len() <= MAX_TEXT_BYTES
            && value
                .bytes()
                .all(|byte| byte.is_ascii_graphic() || byte == b' ');
        if valid {
            Ok(Self(value))
        } else {
            Err(ModelError::Text)
        }
    }
}

impl From<Text> for String {
    fn from(value: Text) -> Self {
        value.0
    }
}

/// Why a required value is unavailable. Unavailable is never encoded as zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum UnavailableReason {
    NotExposedBySafeApi,
    ReadFailed,
    SyntheticControl,
    UnsupportedPlatform,
    Unattributed,
    NotApplicable,
}

/// A required field whose value is either observed or explicitly unavailable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum Availability<T> {
    Observed {
        value: T,
    },
    Unavailable {
        reason: UnavailableReason,
        detail: Text,
    },
}

impl<T> Availability<T> {
    pub(crate) fn unavailable(reason: UnavailableReason, detail: &str) -> Self {
        Self::Unavailable {
            reason,
            detail: Text::sanitized(detail),
        }
    }

    pub(crate) fn observed(&self) -> Option<&T> {
        match self {
            Self::Observed { value } => Some(value),
            Self::Unavailable { .. } => None,
        }
    }
}

macro_rules! literal {
    ($(#[$meta:meta])* $name:ident = $value:literal) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
        pub(crate) enum $name {
            #[default]
            #[serde(rename = $value)]
            Value,
        }
    };
}

literal!(SchemaNameLiteral = "pertylizer.evd-0016.midi-observation");
literal!(CallbackTimestampMeaning = "alsa-queue-real-time-truncated-to-microseconds");
literal!(CallbackPayloadMeaning = "library-decoded-callback-bytes-not-wire-trace");
literal!(SysexTimestampMeaning = "final-aggregated-chunk");
literal!(Unobserved = "unobserved");
literal!(IgnoredByLibrary = "ignored-by-library-unobserved");
literal!(Unestablished = "unestablished");
literal!(Absent = "absent");
literal!(Unproven = "unproven");
literal!(PerEventSender = "unobserved-callback-omits-sender");
literal!(SubscriberSnapshotCompleteness = "alsa-iterator-stops-at-first-error");
literal!(BindingDiscovery = "unique-run-label-and-timestamp-flags");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub(crate) struct SchemaVersion;

impl TryFrom<u32> for SchemaVersion {
    type Error = ModelError;

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        if value == SCHEMA_VERSION {
            Ok(Self)
        } else {
            Err(ModelError::SchemaVersion(value))
        }
    }
}

impl From<SchemaVersion> for u32 {
    fn from(_: SchemaVersion) -> Self {
        SCHEMA_VERSION
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Profile {
    /// Fake source/clock providers exercising the real recorder and writer.
    SyntheticControl,
    /// The real midir/ALSA path driven by a probe-owned virtual fixture.
    VirtualDiagnostic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ObserverClockKind {
    LinuxClockMonotonic,
    Synthetic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SourceSelection {
    ProbeOwnedVirtualFixture,
    SyntheticFake,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SourceState {
    CleanCommitted,
    Dirty,
    ExecutableSourceMismatch,
    Unattributed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BuildProfile {
    Debug,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PanicStrategy {
    Unwind,
    Abort,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum StopReason {
    TargetReached,
    DeadlineElapsed,
}

/// Why a receiving-port binding or its recheck did not hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BindingFailure {
    /// The binding attempt itself panicked before reaching a result; it is
    /// recorded only with the cold-side-panic acquisition stage.
    Interrupted,
    EnumerationFailed,
    NoReceiver,
    Ambiguous,
    TimestampingDisabled,
    NotRealTime,
    IdentifierRange,
    Changed,
}

/// The cold-side stage at which an opened run stopped acquiring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum FailureStage {
    Binding,
    StimulusStart,
    QueueQuery,
    BeforeCloseQuery,
    ColdSidePanic,
}

/// Whether the opened run finished its finite acquisition loop. A failed
/// run still retains its callback prefix, counters and termination facts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum AcquisitionOutcome {
    Completed { stop_reason: StopReason },
    Failed { stage: FailureStage, detail: Text },
}

/// The receiving-port identity check made after the window closed and
/// before the connection is closed. A lost or changed port is never
/// reported as unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum RecheckOutcome {
    UnchangedBeforeClose,
    Failed {
        failure: BindingFailure,
        detail: Text,
    },
    NotPerformed {
        detail: Text,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum QueryPhase {
    Running,
    BeforeClose,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Limits {
    pub(crate) callback_window: Tally,
    pub(crate) storage_capacity: Tally,
    pub(crate) payload_prefix_bytes: Tally,
    pub(crate) query_capacity: Tally,
    pub(crate) query_interval_us: Micros,
    pub(crate) deadline_us: Micros,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ObserverDomain {
    pub(crate) clock: ObserverClockKind,
    pub(crate) boot_id: Availability<Text>,
    pub(crate) time_namespace: Availability<Text>,
    pub(crate) timens_monotonic_offset: Availability<Text>,
    pub(crate) resolution_ns: Availability<Tally>,
    /// Derived only when every attribution input is observed.
    pub(crate) domain: Availability<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SubscriberSnapshot {
    pub(crate) senders: Vec<AlsaAddress>,
    pub(crate) completeness: SubscriberSnapshotCompleteness,
}

impl SubscriberSnapshot {
    pub(crate) fn new(mut senders: Vec<AlsaAddress>) -> Result<Self, ModelError> {
        if senders.len() > MAX_SUBSCRIBERS {
            return Err(ModelError::Subscribers);
        }
        senders.sort_unstable();
        senders.dedup();
        Ok(Self {
            senders,
            completeness: SubscriberSnapshotCompleteness::Value,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceSection {
    pub(crate) selection: SourceSelection,
    pub(crate) per_event_sender: PerEventSender,
    pub(crate) subscribers_at_bind: Availability<SubscriberSnapshot>,
}

/// The selected connection's clock binding, or why none was established.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum BindingOutcome {
    Bound {
        receiver: AlsaAddress,
        timestamp_queue: AlsaQueueId,
        timestamping: bool,
        timestamp_real: bool,
        discovery: BindingDiscovery,
    },
    Refused {
        failure: BindingFailure,
        detail: Text,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InputConfig {
    pub(crate) ignore_sysex: bool,
    pub(crate) ignore_time: bool,
    pub(crate) ignore_active_sense: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LibrarySection {
    pub(crate) midir: Text,
    pub(crate) alsa: Text,
    pub(crate) rustix: Text,
    pub(crate) callback_timestamp: CallbackTimestampMeaning,
    pub(crate) callback_payload: CallbackPayloadMeaning,
    pub(crate) sysex_timestamp: SysexTimestampMeaning,
    pub(crate) pre_callback_loss: Unobserved,
    pub(crate) decode_skips: Unobserved,
    pub(crate) queue_init_drain_result: IgnoredByLibrary,
    pub(crate) queue_start_result: IgnoredByLibrary,
    pub(crate) cleanup_results: IgnoredByLibrary,
}

impl LibrarySection {
    pub(crate) fn new(midir: Text, alsa: Text, rustix: Text) -> Self {
        Self {
            midir,
            alsa,
            rustix,
            callback_timestamp: CallbackTimestampMeaning::Value,
            callback_payload: CallbackPayloadMeaning::Value,
            sysex_timestamp: SysexTimestampMeaning::Value,
            pre_callback_loss: Unobserved::Value,
            decode_skips: Unobserved::Value,
            queue_init_drain_result: IgnoredByLibrary::Value,
            queue_start_result: IgnoredByLibrary::Value,
            cleanup_results: IgnoredByLibrary::Value,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct UnestablishedSection {
    pub(crate) queue_status_freshness: Unestablished,
    pub(crate) stamp_query_equivalence: Unestablished,
    pub(crate) query_non_perturbation: Unestablished,
    pub(crate) native_wire_time: Unobserved,
    pub(crate) physical_reference: Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EnvironmentSection {
    pub(crate) kernel_release: Availability<Text>,
    pub(crate) libasound_runtime_version: Availability<Text>,
    pub(crate) libasound_build_version: Availability<Text>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SourceSnapshot {
    pub(crate) head: Availability<Text>,
    pub(crate) status_entries: Availability<Tally>,
    pub(crate) status_sha256: Availability<Sha256Digest>,
    pub(crate) source_sha256: Availability<Sha256Digest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProvenanceSection {
    pub(crate) build_commit: Availability<Text>,
    pub(crate) build_tree_dirty: Availability<bool>,
    pub(crate) embedded_source_sha256: Sha256Digest,
    pub(crate) runtime_start: SourceSnapshot,
    pub(crate) runtime_end: SourceSnapshot,
    pub(crate) build_profile: BuildProfile,
    pub(crate) panic_strategy: PanicStrategy,
    pub(crate) toolchain: Availability<Text>,
    /// Recomputed by the analyzer from the fields above; never trusted alone.
    pub(crate) source_state: SourceState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FixturePlan {
    pub(crate) control_messages: Tally,
    pub(crate) sysex_messages: Tally,
    pub(crate) sysex_length: Tally,
    pub(crate) spacing_us: Micros,
    pub(crate) content_rule: FixtureContentRule,
    pub(crate) delivery: FixtureDelivery,
}

literal!(FixtureContentRule = "cc14-sequence-then-sysex-v1");
literal!(FixtureDelivery = "direct-to-receiver-port-only");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    pub(crate) schema: SchemaNameLiteral,
    pub(crate) schema_version: SchemaVersion,
    pub(crate) profile: Profile,
    pub(crate) run_id: RunId,
    pub(crate) connection_generation: ConnectionGeneration,
    pub(crate) limits: Limits,
    pub(crate) observer: ObserverDomain,
    pub(crate) source: SourceSection,
    pub(crate) binding: BindingOutcome,
    pub(crate) input_config: InputConfig,
    pub(crate) library: LibrarySection,
    pub(crate) unestablished: UnestablishedSection,
    pub(crate) environment: EnvironmentSection,
    pub(crate) provenance: ProvenanceSection,
    pub(crate) fixture: Availability<FixturePlan>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CallbackLine {
    pub(crate) sequence: CallbackSequence,
    pub(crate) connection_generation: ConnectionGeneration,
    pub(crate) native_us: NativeMicros,
    pub(crate) payload_length: PayloadLength,
    pub(crate) payload_prefix: PayloadPrefix,
    pub(crate) observer_entry_ns: ObserverNanos,
    pub(crate) observer_exit_ns: ObserverNanos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum QueryResult {
    Observed {
        queue: AlsaQueueId,
        real_time_ns: QueueNanos,
        tick: QueueTick,
        running: bool,
        events: Tally,
    },
    Failed {
        alsa_result_code: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QueryLine {
    pub(crate) sequence: QuerySequence,
    pub(crate) phase: QueryPhase,
    pub(crate) observer_before_ns: ObserverNanos,
    pub(crate) observer_after_ns: ObserverNanos,
    pub(crate) result: QueryResult,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CallbackCounters {
    pub(crate) invocations: Tally,
    pub(crate) retained: Tally,
    pub(crate) dropped_storage_full: Tally,
    pub(crate) outside_window: Tally,
    pub(crate) after_stop: Tally,
    pub(crate) record_faults: Tally,
    pub(crate) truncated_payloads: Tally,
    pub(crate) observer_backsteps: Tally,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case", deny_unknown_fields)]
pub(crate) enum CloseOutcome {
    Returned,
    Panicked { message: Text },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Termination {
    pub(crate) close: CloseOutcome,
    pub(crate) native_cleanup: IgnoredByLibrary,
    pub(crate) native_quiescence: Unproven,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct QuerySummary {
    pub(crate) attempted: Tally,
    pub(crate) observed: Tally,
    pub(crate) failed: Tally,
    pub(crate) skipped_capacity: Tally,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FixtureReport {
    pub(crate) sent: Tally,
    pub(crate) send_failures: Tally,
    pub(crate) first_failure_code: Availability<i32>,
}

/// End-of-run facts. The writer appends counts and the digest of every
/// preceding byte, so a truncated or partially written file cannot validate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FooterBody {
    pub(crate) acquisition: AcquisitionOutcome,
    pub(crate) callback_side: CallbackCounters,
    pub(crate) binding_recheck: RecheckOutcome,
    pub(crate) subscribers_before_close: Availability<SubscriberSnapshot>,
    pub(crate) queries: QuerySummary,
    pub(crate) termination: Termination,
    pub(crate) fixture_delivery: Availability<FixtureReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Footer {
    pub(crate) end: FooterBody,
    pub(crate) callback_records: Tally,
    pub(crate) query_records: Tally,
    pub(crate) lines_before_footer: Tally,
    pub(crate) sha256_before_footer: Sha256Digest,
}

/// One canonical JSON line of the artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub(crate) enum Line {
    Header(Box<Header>),
    Callback(CallbackLine),
    QueueQuery(QueryLine),
    Footer(Box<Footer>),
}
