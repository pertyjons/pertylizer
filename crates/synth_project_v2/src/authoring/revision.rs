//! Application-owned snapshot revisions, separate from canonical authoring data.

use std::{collections::BTreeSet, fmt, str::FromStr};
use thiserror::Error;

/// One open lifetime in an Application registry. Parsing claims no authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct OpenInstanceId([u8; 16]);
impl OpenInstanceId {
    pub const fn as_bytes(self) -> [u8; 16] {
        self.0
    }
}
impl fmt::Display for OpenInstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}
impl FromStr for OpenInstanceId {
    type Err = RevisionEncodingError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        fn nibble(byte: u8) -> Result<u8, RevisionEncodingError> {
            match byte {
                b'0'..=b'9' => Ok(byte - b'0'),
                b'a'..=b'f' => Ok(byte - b'a' + 10),
                _ => Err(RevisionEncodingError::Instance),
            }
        }
        if value.len() != 32 {
            return Err(RevisionEncodingError::Instance);
        }
        let mut bytes = [0; 16];
        for (pair, destination) in value.as_bytes().as_chunks::<2>().0.iter().zip(&mut bytes) {
            *destination = nibble(pair[0])? * 16 + nibble(pair[1])?;
        }
        Ok(Self(bytes))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct RevisionOrdinal(u64);
impl RevisionOrdinal {
    pub const ZERO: Self = Self(0);
    pub const fn as_u64(self) -> u64 {
        self.0
    }
    fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}
impl FromStr for RevisionOrdinal {
    type Err = RevisionEncodingError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.is_empty()
            || value.len() > 20
            || !value.bytes().all(|b| b.is_ascii_digit())
            || (value.len() > 1 && value.starts_with('0'))
        {
            return Err(RevisionEncodingError::Ordinal);
        }
        value
            .parse::<u64>()
            .map(Self)
            .map_err(|_| RevisionEncodingError::Ordinal)
    }
}

/// A snapshot's instance-qualified name. It is not a mutation capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct ProjectRevision {
    instance: OpenInstanceId,
    ordinal: RevisionOrdinal,
}
impl ProjectRevision {
    pub const fn instance(self) -> OpenInstanceId {
        self.instance
    }
    pub const fn ordinal(self) -> RevisionOrdinal {
        self.ordinal
    }
    /// Rebuild an observed label from an ordinal captured in this same lifetime.
    /// This creates no snapshot or mutation authority.
    pub(super) const fn with_ordinal(self, ordinal: RevisionOrdinal) -> Self {
        Self {
            instance: self.instance,
            ordinal,
        }
    }
    pub const fn expected(self) -> ExpectedRevision {
        ExpectedRevision(self)
    }
}
impl fmt::Display for ProjectRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.instance, self.ordinal.0)
    }
}

/// Untrusted request precondition; only the mutable owner can compare/publish.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct ExpectedRevision(ProjectRevision);
impl ExpectedRevision {
    pub const fn instance(self) -> OpenInstanceId {
        self.0.instance
    }
    pub const fn ordinal(self) -> RevisionOrdinal {
        self.0.ordinal
    }
}
impl fmt::Display for ExpectedRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl FromStr for ExpectedRevision {
    type Err = RevisionEncodingError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (instance, ordinal) = value
            .split_once(':')
            .ok_or(RevisionEncodingError::Separator)?;
        Ok(Self(ProjectRevision {
            instance: instance.parse()?,
            ordinal: ordinal.parse()?,
        }))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RevisionEncodingError {
    #[error("an open instance token must contain exactly 32 lowercase hexadecimal digits")]
    Instance,
    #[error("a revision ordinal must be a canonical unsigned decimal u64")]
    Ordinal,
    #[error("an expected revision must have instance:ordinal form")]
    Separator,
}

/// Trusted registry capacity or observed retained-token count, including zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct OpenInstanceCount(usize);
impl OpenInstanceCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}

/// One Application lifetime's shared mint. Keep one registry for all its opens.
/// Successful tokens are never removed, even after every snapshot is dropped.
#[derive(Debug)]
#[must_use]
pub struct OpenInstanceRegistry {
    limit: OpenInstanceCount,
    issued: BTreeSet<OpenInstanceId>,
}
impl OpenInstanceRegistry {
    pub fn new(limit: OpenInstanceCount) -> Self {
        Self {
            limit,
            issued: BTreeSet::new(),
        }
    }
    pub fn registered_count(&self) -> OpenInstanceCount {
        OpenInstanceCount(self.issued.len())
    }
    fn mint(
        &mut self,
        mut fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<OpenInstanceId, InstanceMintError> {
        if self.issued.len() >= self.limit.0 {
            return Err(InstanceMintError::Capacity);
        }
        for _ in 0..8 {
            let mut bytes = [0; 16];
            fill(&mut bytes)?;
            let id = OpenInstanceId(bytes);
            if self.issued.insert(id) {
                return Ok(id);
            }
        }
        Err(InstanceMintError::CollisionLimit)
    }
}
#[derive(Debug, Error)]
pub enum InstanceMintError {
    #[error("open-instance entropy is unavailable: {0}")]
    Entropy(#[from] getrandom::Error),
    #[error("all eight open-instance candidates collided with retained tokens")]
    CollisionLimit,
    #[error("the trusted retained open-instance token capacity is exhausted")]
    Capacity,
}

use crate::{
    assets::{AssetError, CanonicalAssets},
    document::{DocumentError, ProjectCandidate, ProjectDocument},
    identity::NodeId,
    script_parameters::ScriptParameterStateError,
    scripts::ScriptParameterHistory,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug)]
struct SnapshotContent {
    document: ProjectDocument,
    assets: CanonicalAssets,
    encoded: Box<[u8]>,
}

/// Immutable Application capture; serialize its document, never its runtime wrapper.
///
/// ```compile_fail
/// use synth_project_v2::authoring::revision::ProjectSnapshot;
/// fn save(snapshot: &ProjectSnapshot) {
///     let _: Vec<u8> = serde_json::to_vec(snapshot).unwrap();
/// }
/// ```
#[derive(Debug, Clone)]
#[must_use]
pub struct ProjectSnapshot {
    revision: ProjectRevision,
    content: Arc<SnapshotContent>,
    owner: Arc<()>,
}
/// Opaque open-owner provenance without retaining any document or asset content.
#[derive(Debug, Clone)]
#[must_use]
pub(in crate::authoring) struct SnapshotLifetime(Arc<()>);
impl SnapshotLifetime {
    pub(in crate::authoring) fn matches(&self, snapshot: &ProjectSnapshot) -> bool {
        Arc::ptr_eq(&self.0, &snapshot.owner)
    }
}

impl ProjectSnapshot {
    pub(in crate::authoring) fn lifetime(&self) -> SnapshotLifetime {
        SnapshotLifetime(Arc::clone(&self.owner))
    }
    /// Complete retained requested backing for one pin, including its inline
    /// handle and all reachable owners without sharing credit. This is separate
    /// from encoded-size admission. See snapshot_storage's supported-build Arc
    /// assumption and allocator-overhead exclusions before using it as a grant.
    pub fn retained_storage_bytes(
        &self,
    ) -> Result<
        crate::snapshot_storage::SnapshotStorageBytes,
        crate::snapshot_storage::SnapshotStorageError,
    > {
        use crate::snapshot_storage::{HeapBacking, bytes};
        self.heap_backing()?.add(bytes::<Self>(1)?)
    }
    pub(super) fn shares_lifetime(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
    }
    pub(super) fn encoded_length(&self) -> usize {
        self.content.encoded.len()
    }
    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }
    pub fn document(&self) -> &ProjectDocument {
        &self.content.document
    }
    pub fn assets(&self) -> &CanonicalAssets {
        &self.content.assets
    }
}

crate::snapshot_storage::scalar!(ProjectRevision);
crate::snapshot_storage::fields!(SnapshotContent {
    document,
    assets,
    encoded
});
crate::snapshot_storage::fields!(ProjectSnapshot {
    revision,
    content,
    owner
});

/// Privileged publication primitive. 10B must still admit typed operation effects
/// and fresh creation IDs; a high-water floor alone cannot distinguish ID reuse
/// from legitimate restoration. Keep one mutable owner per opened lifetime.
#[derive(Debug)]
#[must_use]
pub struct DocumentRevisionOwner {
    current: ProjectSnapshot,
    script_floors: BTreeMap<NodeId, ScriptParameterHistory>,
    admitted_assets: CanonicalAssets,
}
impl OpenInstanceRegistry {
    /// Prepare a new independent lifetime, not active-project/audio replacement.
    pub fn open(
        &mut self,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> Result<DocumentRevisionOwner, RevisionError> {
        self.open_with(candidate, assets, getrandom::fill)
    }
    /// Trusted entropy injection; production callers must use OS randomness.
    pub fn open_with(
        &mut self,
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<DocumentRevisionOwner, RevisionError> {
        self.open_prepared(InitialDocument::prepare(candidate, assets)?, fill)
    }
    pub(super) fn open_prepared(
        &mut self,
        prepared: InitialDocument,
        fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<DocumentRevisionOwner, RevisionError> {
        let InitialDocument {
            content,
            script_floors,
        } = prepared;
        let owner = Arc::new(());
        let admitted_assets = content.assets.clone();
        let content = Arc::new(content);
        let instance = self.mint(fill)?;
        Ok(DocumentRevisionOwner {
            current: ProjectSnapshot {
                revision: ProjectRevision {
                    instance,
                    ordinal: RevisionOrdinal::ZERO,
                },
                content,
                owner,
            },
            script_floors,
            admitted_assets,
        })
    }
}
impl DocumentRevisionOwner {
    pub(super) fn admitted_assets(&self) -> &CanonicalAssets {
        &self.admitted_assets
    }
    pub(super) fn release_exclusive_assets(
        &mut self,
        selected: impl FnMut(crate::assets::AssetId) -> bool,
    ) {
        self.admitted_assets.release_exclusive_where(selected);
    }
    #[cfg(test)]
    pub(super) fn exhaust_revision_for_test(&mut self) {
        self.current.revision.ordinal = RevisionOrdinal(u64::MAX);
    }

    pub fn snapshot(&self) -> ProjectSnapshot {
        self.current.clone()
    }
    pub fn is_current(&self, snapshot: &ProjectSnapshot) -> bool {
        Arc::ptr_eq(&self.current.owner, &snapshot.owner)
            && self.current.revision == snapshot.revision
    }
    pub fn check_expected(&self, expected: ExpectedRevision) -> Result<(), RevisionError> {
        let actual = self.current.revision;
        if expected.0.instance != actual.instance {
            return Err(RevisionError::ForeignInstance { expected, actual });
        }
        if expected.0 != actual {
            return Err(RevisionError::StaleRevision { expected, actual });
        }
        Ok(())
    }
    /// Stage all fallible content/storage work, after the caller's typed operation
    /// authority/admission checks. Commit repeats the expected-base comparison.
    pub fn prepare(
        &self,
        expected: ExpectedRevision,
        mut candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> Result<PreparedDocumentSnapshot, RevisionError> {
        self.check_expected(expected)?;
        let current = self.current.document().data();
        if candidate.allocation.namespace() != current.allocation.namespace() {
            return Err(RevisionError::ForeignNamespace);
        }
        candidate.canonicalize();
        candidate.allocation = candidate.allocation.with_high_water(
            candidate
                .allocation
                .high_water()
                .max(current.allocation.high_water()),
        );
        candidate.for_each_script_mut(&mut |id, script| {
            if let Some(floor) = self.script_floors.get(&id) {
                *script = script.restore_parameters(floor)?;
            }
            Ok::<_, ScriptParameterStateError>(())
        })?;
        let document = candidate
            .validate(&assets)
            .map_err(|error| RevisionError::Document(Box::new(error)))?;
        let assets = assets.referenced_snapshot(document.data().sampling.asset_references())?;
        let admitted_assets = self.admitted_assets.retain_admitted(&assets)?;
        let script_floors = collect_script_floors(document.data(), self.script_floors.clone())?;
        let encoded = serde_json::to_vec(&document)?.into_boxed_slice();
        let next = publication_ordinal(
            self.current.revision,
            encoded != self.current.content.encoded,
        )?;
        let content = if next.is_some() {
            Arc::new(SnapshotContent {
                document,
                assets,
                encoded,
            })
        } else {
            Arc::clone(&self.current.content)
        };
        Ok(PreparedDocumentSnapshot {
            base: self.current.revision,
            owner: Arc::clone(&self.current.owner),
            content,
            next,
            script_floors,
            admitted_assets,
        })
    }
    /// Restore only a retained Application source from the same private lifetime.
    /// Ordinary rollback preserves no-op semantics after floor reconciliation.
    pub(super) fn prepare_capture_restore(
        &self,
        expected: ExpectedRevision,
        snapshot: &ProjectSnapshot,
    ) -> Result<PreparedDocumentSnapshot, RevisionError> {
        if !self.current.shares_lifetime(snapshot) {
            return Err(RevisionError::ForeignPreparation);
        }
        self.prepare(
            expected,
            snapshot.document().candidate(),
            snapshot.assets().clone(),
        )
    }

    /// Moving a nonempty undo/redo position is a real Application change even
    /// when floor reconciliation leaves the canonical bytes unchanged.
    pub(super) fn prepare_history_restore(
        &self,
        expected: ExpectedRevision,
        snapshot: &ProjectSnapshot,
    ) -> Result<PreparedDocumentSnapshot, RevisionError> {
        let mut prepared = self.prepare_capture_restore(expected, snapshot)?;
        if prepared.next.is_none() {
            prepared.next = publication_ordinal(self.current.revision, true)?;
        }
        Ok(prepared)
    }

    /// Check private owner identity even when independently minted public revisions
    /// happen to compare equal. No candidate authority comes from public counters.
    pub(super) fn check_capture(&self, snapshot: &ProjectSnapshot) -> Result<(), RevisionError> {
        if !Arc::ptr_eq(&self.current.owner, &snapshot.owner) {
            return Err(RevisionError::ForeignPreparation);
        }
        self.check_expected(snapshot.revision.expected())
    }

    /// The exclusive borrow makes this final owner/base check stable through publish.
    pub(super) fn reserve(
        &mut self,
        prepared: Box<PreparedDocumentSnapshot>,
    ) -> Result<ReservedDocumentSnapshot<'_>, RevisionError> {
        if !Arc::ptr_eq(&self.current.owner, &prepared.owner) {
            return Err(RevisionError::ForeignPreparation);
        }
        self.check_expected(prepared.base.expected())?;
        Ok(ReservedDocumentSnapshot {
            owner: self,
            prepared,
        })
    }

    /// The ordinary primitive uses the same reservation and infallible swap.
    pub fn commit(
        &mut self,
        prepared: PreparedDocumentSnapshot,
    ) -> Result<RevisionPublication, RevisionError> {
        Ok(self.reserve(Box::new(prepared))?.publish())
    }
}
fn collect_script_floors(
    document: &ProjectCandidate,
    mut floors: BTreeMap<NodeId, ScriptParameterHistory>,
) -> Result<BTreeMap<NodeId, ScriptParameterHistory>, RevisionError> {
    document.for_each_script(&mut |id, script| {
        let history = match floors.get(&id) {
            Some(floor) => script.parameters().retain_floor(floor)?,
            None => script.parameters().clone(),
        };
        floors.insert(id, history);
        Ok::<_, ScriptParameterStateError>(())
    })?;
    Ok(floors)
}

/// Validated draft has a base, but intentionally no public proposed revision.
#[derive(Debug)]
#[must_use]
pub struct PreparedDocumentSnapshot {
    base: ProjectRevision,
    owner: Arc<()>,
    content: Arc<SnapshotContent>,
    next: Option<RevisionOrdinal>,
    script_floors: BTreeMap<NodeId, ScriptParameterHistory>,
    admitted_assets: CanonicalAssets,
}
impl PreparedDocumentSnapshot {
    pub(super) fn publication_snapshot(&self) -> ProjectSnapshot {
        ProjectSnapshot {
            revision: ProjectRevision {
                instance: self.base.instance,
                ordinal: self.next.unwrap_or(self.base.ordinal),
            },
            content: Arc::clone(&self.content),
            owner: Arc::clone(&self.owner),
        }
    }
    pub(super) fn admitted_assets(&self) -> &CanonicalAssets {
        &self.admitted_assets
    }
    pub(super) fn effect(&self) -> SnapshotEffect {
        if self.next.is_some() {
            SnapshotEffect::Published
        } else {
            SnapshotEffect::Unchanged
        }
    }
    pub(super) fn encoded_length(&self) -> usize {
        self.content.encoded.len()
    }
    pub fn assets(&self) -> &CanonicalAssets {
        &self.content.assets
    }
    pub fn candidate(&self) -> &ProjectDocument {
        &self.content.document
    }
}
/// A private exclusive publication capability. Construction performs the last
/// fallible check; consuming it moves preallocated ownership without failure.
#[must_use]
pub(super) struct ReservedDocumentSnapshot<'a> {
    owner: &'a mut DocumentRevisionOwner,
    prepared: Box<PreparedDocumentSnapshot>,
}
impl ReservedDocumentSnapshot<'_> {
    pub(super) fn publish(self) -> RevisionPublication {
        let Self { owner, prepared } = self;
        let effect = if let Some(ordinal) = prepared.next {
            owner.current = ProjectSnapshot {
                revision: ProjectRevision {
                    instance: prepared.base.instance,
                    ordinal,
                },
                content: prepared.content,
                owner: prepared.owner,
            };
            owner.script_floors = prepared.script_floors;
            owner.admitted_assets = prepared.admitted_assets;
            SnapshotEffect::Published
        } else {
            SnapshotEffect::Unchanged
        };
        RevisionPublication {
            snapshot: owner.current.clone(),
            effect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotEffect {
    Published,
    Unchanged,
}
#[derive(Debug)]
#[must_use]
pub struct RevisionPublication {
    snapshot: ProjectSnapshot,
    effect: SnapshotEffect,
}
impl RevisionPublication {
    pub fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }
    pub const fn effect(&self) -> SnapshotEffect {
        self.effect
    }
}
#[derive(Debug, Error)]
pub enum RevisionError {
    #[error("invalid snapshot document: {0}")]
    Document(#[source] Box<DocumentError>),
    #[error("invalid captured asset: {0}")]
    Asset(#[from] AssetError),
    #[error("cannot reconcile Script allocation: {0}")]
    Script(#[from] ScriptParameterStateError),
    #[error("instance minting failed: {0}")]
    Mint(#[from] InstanceMintError),
    #[error("canonical document encoding failed: {0}")]
    Encoding(#[from] serde_json::Error),
    #[error("expected {expected} belongs to another open instance; current is {actual}")]
    ForeignInstance {
        expected: ExpectedRevision,
        actual: ProjectRevision,
    },
    #[error("expected revision {expected} is stale; current is {actual}")]
    StaleRevision {
        expected: ExpectedRevision,
        actual: ProjectRevision,
    },
    #[error("a within-instance publication cannot change project namespace")]
    ForeignNamespace,
    #[error("prepared snapshot belongs to another publication owner")]
    ForeignPreparation,
    #[error("the document revision counter is exhausted")]
    CounterExhausted,
}

fn publication_ordinal(
    base: ProjectRevision,
    changed: bool,
) -> Result<Option<RevisionOrdinal>, RevisionError> {
    if !changed {
        return Ok(None);
    }
    base.ordinal
        .checked_next()
        .map(Some)
        .ok_or(RevisionError::CounterExhausted)
}

/// Fully checked authoring data, with no open-instance or revision capability.
#[derive(Debug)]
pub(super) struct InitialDocument {
    content: SnapshotContent,
    script_floors: BTreeMap<NodeId, ScriptParameterHistory>,
}
impl InitialDocument {
    pub(super) fn prepare(
        candidate: ProjectCandidate,
        assets: CanonicalAssets,
    ) -> Result<Self, RevisionError> {
        let document = candidate
            .validate(&assets)
            .map_err(|error| RevisionError::Document(Box::new(error)))?;
        let assets = assets.referenced_snapshot(document.data().sampling.asset_references())?;
        let script_floors = collect_script_floors(document.data(), BTreeMap::new())?;
        let encoded = serde_json::to_vec(&document)?.into_boxed_slice();
        Ok(Self {
            content: SnapshotContent {
                document,
                assets,
                encoded,
            },
            script_floors,
        })
    }
    pub(super) fn document(&self) -> &ProjectDocument {
        &self.content.document
    }
    pub fn assets(&self) -> &CanonicalAssets {
        &self.content.assets
    }
    pub(super) fn encoded_length(&self) -> usize {
        self.content.encoded.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_gesture_owner_token_does_not_pin_trimmed_document_content() {
        use crate::authoring::operations::{
            AtomicEdit, GestureUpdateStatus, HistoryUnitCount, OperationEffect,
            OperationReservation, ProjectOperation,
        };
        let mut core = crate::authoring::operations::tests::core();
        let initial = core.snapshot();
        let content = Arc::downgrade(&initial.content);
        let pattern = &initial.document().data().patterns[0];
        let edit = || {
            AtomicEdit::single(ProjectOperation::SetNotePitch {
                pattern: pattern.id,
                note: pattern.note_order[0],
                pitch: synth_core_v2::MidiNote::new(62).unwrap(),
            })
        };
        let mut draft = core.begin_gesture(initial.revision().expected()).unwrap();
        assert_eq!(
            core.execute(initial.revision().expected(), edit())
                .unwrap()
                .effect(),
            OperationEffect::Complete
        );
        drop(initial);
        let _trim = core.trim_history(HistoryUnitCount::new(1)).unwrap();
        // The last prepared draft pins its original before snapshot until replaced.
        assert!(content.upgrade().is_some());
        let current = core.snapshot();
        let pattern = &current.document().data().patterns[0];
        let update = core
            .update_gesture(
                &mut draft,
                AtomicEdit::single(ProjectOperation::SetNotePitch {
                    pattern: pattern.id,
                    note: pattern.note_order[0],
                    pitch: synth_core_v2::MidiNote::new(63).unwrap(),
                }),
            )
            .unwrap();
        assert_eq!(update.status(), GestureUpdateStatus::Refused);
        assert!(content.upgrade().is_none());
        let OperationReservation::Ready(reserved) = core.reserve(draft.finish().unwrap()) else {
            panic!("the latest draft is an admitted refusal")
        };
        assert_eq!(reserved.publish().effect(), OperationEffect::None);
    }
    #[test]
    fn snapshot_storage_arc_layout_matches_the_isolated_request() {
        let (candidate, assets) = crate::canonical_test_fixture::fixture();
        let content = SnapshotContent {
            document: candidate.validate(&assets).unwrap(),
            assets,
            encoded: Vec::new().into_boxed_slice(),
        };
        let mut pin = None;
        let actual = allocation_counter::measure(|| {
            pin = Some(Arc::new(content));
        });
        assert_eq!(actual.count_total, 1);
        assert_eq!(
            u64::try_from(actual.bytes_current).unwrap(),
            crate::snapshot_storage::arc_body::<SnapshotContent>()
                .unwrap()
                .as_u64()
        );
        drop(pin);
    }
    #[test]
    fn token_encoding_is_exact_and_preconditions_are_not_registry_admission() {
        let registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
        for value in [
            "000102030405060708090a0b0c0d0e0f:0",
            "ffffffffffffffffffffffffffffffff:18446744073709551615",
        ] {
            let parsed = value.parse::<ExpectedRevision>().unwrap();
            assert_eq!(parsed.to_string(), value);
        }
        for value in [
            "",
            ":0",
            "000102030405060708090A0B0C0D0E0F:0",
            "000102030405060708090a0b0c0d0e0f:00",
            "000102030405060708090a0b0c0d0e0f:+1",
            "000102030405060708090a0b0c0d0e0f:1e0",
            "000102030405060708090a0b0c0d0e0f:18446744073709551616",
            "000102030405060708090a0b0c0d0e0f:0:1",
            "000102030405060708090a0b0c0d0e0f: 1",
        ] {
            assert!(value.parse::<ExpectedRevision>().is_err(), "{value}");
        }
        assert_eq!(registry.registered_count(), OpenInstanceCount::new(0));
    }
    #[test]
    fn registry_uses_eight_attempts_and_keeps_exclusions_without_snapshot_leases() {
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        let first = registry
            .mint(|bytes| {
                bytes.fill(7);
                Ok(())
            })
            .unwrap();
        let mut attempts = 0;
        assert!(matches!(
            registry.mint(|bytes| {
                attempts += 1;
                bytes.fill(7);
                Ok(())
            }),
            Err(InstanceMintError::CollisionLimit)
        ));
        assert_eq!(attempts, 8);
        assert_eq!(registry.registered_count().get(), 1);
        let mut attempts = 0;
        let second = registry
            .mint(|bytes| {
                attempts += 1;
                bytes.fill(if attempts == 1 { 7 } else { 8 });
                Ok(())
            })
            .unwrap();
        assert_ne!(first, second);
        assert_eq!(attempts, 2);
        let mut entropy_called = false;
        assert!(matches!(
            registry.mint(|_| {
                entropy_called = true;
                Ok(())
            }),
            Err(InstanceMintError::Capacity)
        ));
        assert!(!entropy_called);
    }
    #[test]
    fn entropy_and_zero_capacity_fail_without_registering_any_token() {
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
        assert!(matches!(
            registry.mint(|_| Err(getrandom::Error::UNSUPPORTED)),
            Err(InstanceMintError::Entropy(_))
        ));
        assert_eq!(registry.registered_count().get(), 0);
        let mut disabled = OpenInstanceRegistry::new(OpenInstanceCount::new(0));
        assert!(matches!(
            disabled.mint(|_| panic!("capacity must precede entropy")),
            Err(InstanceMintError::Capacity)
        ));
    }
    #[test]
    fn publication_counter_never_wraps_and_noop_at_max_remains_unchanged() {
        let mut base = ProjectRevision {
            instance: OpenInstanceId([0; 16]),
            ordinal: RevisionOrdinal::ZERO,
        };
        assert_eq!(publication_ordinal(base, false).unwrap(), None);
        assert_eq!(
            publication_ordinal(base, true).unwrap().unwrap().as_u64(),
            1
        );
        base.ordinal = RevisionOrdinal(u64::MAX - 1);
        assert_eq!(
            publication_ordinal(base, true).unwrap().unwrap().as_u64(),
            u64::MAX
        );
        base.ordinal = RevisionOrdinal(u64::MAX);
        assert_eq!(publication_ordinal(base, false).unwrap(), None);
        assert!(matches!(
            publication_ordinal(base, true),
            Err(RevisionError::CounterExhausted)
        ));
        assert_eq!(base.ordinal.as_u64(), u64::MAX);
    }
}
