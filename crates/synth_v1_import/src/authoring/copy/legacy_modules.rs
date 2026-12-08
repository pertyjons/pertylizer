//! Captured legacy-module source adapter for the central identity service.
//! Old addresses are temporary input identities, never canonical references.
pub mod bound;
pub mod connections;
pub mod effects;
pub mod library;
use crate::authoring::saved_modules::{
    SavedModuleError, SavedModuleSourceKey, SavedNativeModuleBatchDraft, SavedNativeModuleContext,
    SavedNativeModules,
};
use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};
use synth_core::params::ModuleType;
use synth_project_v2::{
    authoring::{
        AllocationAuthority,
        revision::{DocumentRevisionOwner, ProjectSnapshot},
    },
    identity::{AllocationError, AllocationState, GraphId, NodeId},
};
use thiserror::Error;

/// V1's u16 source component, including zero; not a canonical entity ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyModuleInstance(u16);
impl LegacyModuleInstance {
    /// Full V1 source instance domain, including zero; not a native identity.
    pub const fn new(value: u16) -> Self {
        Self(value)
    }
    pub const fn as_u16(self) -> u16 {
        self.0
    }
}
/// Parsed source address. Parsing supplies no provenance or mutation authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyModuleAddress {
    kind: ModuleType,
    instance: LegacyModuleInstance,
}
impl LegacyModuleAddress {
    pub const fn kind(self) -> ModuleType {
        self.kind
    }
    pub const fn instance(self) -> LegacyModuleInstance {
        self.instance
    }
}
#[derive(Debug, Clone, Copy, Error)]
pub enum LegacyModuleParseError {
    #[error("legacy module address must have exactly one hyphen")]
    Separator,
    #[error("legacy module address needs an exact canonical type prefix")]
    Prefix,
    #[error("legacy module instance must parse as a u16")]
    Instance,
}
impl FromStr for LegacyModuleAddress {
    type Err = LegacyModuleParseError;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut parts = text.split('-');
        let (Some(prefix), Some(number), None) = (parts.next(), parts.next(), parts.next()) else {
            return Err(LegacyModuleParseError::Separator);
        };
        let kind = ModuleType::from_prefix(prefix).ok_or(LegacyModuleParseError::Prefix)?;
        let instance = number
            .parse()
            .map(LegacyModuleInstance)
            .map_err(|_| LegacyModuleParseError::Instance)?;
        Ok(Self { kind, instance })
    }
}
impl fmt::Display for LegacyModuleAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}-{}",
            self.kind.prefix(),
            self.instance.as_u16()
        )
    }
}
#[derive(Debug, Clone)]
#[must_use]
pub struct LegacyModuleBinding {
    source: SavedModuleSourceKey,
    address: LegacyModuleAddress,
    node: NodeId,
}
impl LegacyModuleBinding {
    pub fn source(&self) -> &SavedModuleSourceKey {
        &self.source
    }
    pub const fn address(&self) -> LegacyModuleAddress {
        self.address
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
}
/// A reference interpreted in exactly one immutable conversion source plan.
#[derive(Debug, Clone)]
#[must_use]
pub struct LegacySourceNode {
    address: LegacyModuleAddress,
    plan: Arc<()>,
}
#[derive(Debug, Error)]
pub enum LegacyModuleIdentityError {
    #[error(transparent)]
    Source(#[from] SavedModuleError),
    #[error("legacy module key {key:?}: {error}")]
    Parse {
        key: SavedModuleSourceKey,
        #[source]
        error: LegacyModuleParseError,
    },
    #[error("legacy declarations {first:?} and {second:?} identify the same {address}")]
    Duplicate {
        address: LegacyModuleAddress,
        first: SavedModuleSourceKey,
        second: SavedModuleSourceKey,
    },
    #[error("legacy identity {address} disagrees with saved kind {declared:?}")]
    KindMismatch {
        address: LegacyModuleAddress,
        declared: ModuleType,
    },
    #[error("destination graph {graph} is not a captured canonical DSP graph")]
    DestinationGraph { graph: GraphId },
    #[error("captured legacy destination belongs to another owner or is no longer current")]
    DestinationNotCurrent,
    #[error("legacy source reference {address} has no declaration in this plan")]
    Missing { address: LegacyModuleAddress },
    #[error("legacy source reference belongs to another captured plan")]
    ForeignSourceToken,
    #[error("legacy context {key:?}: {reason}")]
    Context {
        key: SavedModuleSourceKey,
        reason: &'static str,
    },
    #[error(transparent)]
    Allocation(#[from] AllocationError),
}
fn parse(key: &SavedModuleSourceKey) -> Result<LegacyModuleAddress, LegacyModuleIdentityError> {
    key.as_str()
        .parse()
        .map_err(|error| LegacyModuleIdentityError::Parse {
            key: key.clone(),
            error,
        })
}
/// Staged identity data only. The immutable source and captured destination
/// remain attached; planning neither reserves allocation nor publishes content.
#[derive(Debug)]
#[must_use]
pub struct LegacyModuleIdentityPlan {
    source: SavedNativeModules,
    destination: ProjectSnapshot,
    bindings: BTreeMap<LegacyModuleAddress, LegacyModuleBinding>,
    allocation: AllocationState,
    token: Arc<()>,
}
pub trait LegacyModulesPlanExt {
    fn plan_legacy_module_identities(
        &self,
        source: SavedNativeModules,
    ) -> Result<LegacyModuleIdentityPlan, LegacyModuleIdentityError>;
}
impl LegacyModulesPlanExt for DocumentRevisionOwner {
    fn plan_legacy_module_identities(
        &self,
        source: SavedNativeModules,
    ) -> Result<LegacyModuleIdentityPlan, LegacyModuleIdentityError> {
        let destination = self.snapshot();
        let allocation = destination.document().data().allocation.clone();
        LegacyModuleIdentityPlan::capture(destination, source, allocation)
    }
}
impl LegacyModuleIdentityPlan {
    fn capture(
        destination: ProjectSnapshot,
        source: SavedNativeModules,
        allocation: AllocationState,
    ) -> Result<Self, LegacyModuleIdentityError> {
        Self::capture_in_candidate(
            destination.clone(),
            source,
            allocation,
            destination.document().data(),
        )
    }
    fn capture_in_candidate(
        destination: ProjectSnapshot,
        source: SavedNativeModules,
        allocation: AllocationState,
        candidate: &synth_project_v2::document::ProjectCandidate,
    ) -> Result<Self, LegacyModuleIdentityError> {
        if !candidate
            .dsp_graph_captures()
            .any(|capture| capture.graph().id == source.graph())
        {
            return Err(LegacyModuleIdentityError::DestinationGraph {
                graph: source.graph(),
            });
        }
        let mut declarations = BTreeMap::new();
        for (key, declared) in source.declarations()? {
            let address = parse(&key)?;
            if address.kind() != declared {
                return Err(LegacyModuleIdentityError::KindMismatch { address, declared });
            }
            if let Some(first) = declarations.insert(address, key.clone()) {
                return Err(LegacyModuleIdentityError::Duplicate {
                    address,
                    first,
                    second: key,
                });
            }
        }
        let authority = AllocationAuthority::open(allocation);
        let mut batch = authority.begin();
        let mut bindings = BTreeMap::new();
        for (address, source) in declarations {
            bindings.insert(
                address,
                LegacyModuleBinding {
                    source,
                    address,
                    node: batch.allocate()?,
                },
            );
        }
        let allocation = batch.candidate_snapshot(&authority)?;
        Ok(Self {
            source,
            destination,
            bindings,
            allocation,
            token: Arc::new(()),
        })
    }
}
impl LegacyModuleIdentityPlan {
    pub const fn graph(&self) -> GraphId {
        self.source.graph()
    }
    pub const fn destination(&self) -> &ProjectSnapshot {
        &self.destination
    }
    pub const fn candidate_allocation(&self) -> &AllocationState {
        &self.allocation
    }
    pub fn bindings(&self) -> impl ExactSizeIterator<Item = &LegacyModuleBinding> {
        self.bindings.values()
    }
    pub fn qualify(
        &self,
        key: &SavedModuleSourceKey,
    ) -> Result<LegacySourceNode, LegacyModuleIdentityError> {
        let address = parse(key)?;
        if !self.bindings.contains_key(&address) {
            return Err(LegacyModuleIdentityError::Missing { address });
        }
        Ok(LegacySourceNode {
            address,
            plan: Arc::clone(&self.token),
        })
    }
    /// A destination ID cannot be passed as a source capability.
    /// ```compile_fail,E0308
    /// use synth_project_v2::identity::NodeId;
    /// use synth_v1_import::authoring::copy::legacy_modules::LegacyModuleIdentityPlan;
    /// fn wrong_source(plan: &LegacyModuleIdentityPlan, node: NodeId) {
    ///     let _ = plan.remap(&node);
    /// }
    /// ```
    pub fn remap(&self, source: &LegacySourceNode) -> Result<NodeId, LegacyModuleIdentityError> {
        if !Arc::ptr_eq(&self.token, &source.plan) {
            return Err(LegacyModuleIdentityError::ForeignSourceToken);
        }
        self.bindings
            .get(&source.address)
            .map(LegacyModuleBinding::node)
            .ok_or(LegacyModuleIdentityError::Missing {
                address: source.address,
            })
    }
    /// Required immediately before later candidate publication, in addition to
    /// ordinary graph/value/resource admission and the owner's commit check.
    pub fn check_destination(
        &self,
        owner: &DocumentRevisionOwner,
    ) -> Result<(), LegacyModuleIdentityError> {
        if owner.is_current(&self.destination) {
            Ok(())
        } else {
            Err(LegacyModuleIdentityError::DestinationNotCurrent)
        }
    }
    /// Use exactly the captured source and planned IDs. Actual constructor and
    /// descriptor data remain the private host's explicit responsibility.
    pub fn prepare_modules(
        &self,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<SavedNativeModuleBatchDraft, LegacyModuleIdentityError> {
        self.check_contexts(contexts)?;
        self.source.prepare(contexts).map_err(Into::into)
    }
    fn check_contexts(
        &self,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<(), LegacyModuleIdentityError> {
        let by_key: BTreeMap<_, _> = self
            .bindings
            .values()
            .map(|binding| (&binding.source, binding))
            .collect();
        for context in contexts {
            let binding =
                by_key
                    .get(&context.source)
                    .ok_or_else(|| LegacyModuleIdentityError::Context {
                        key: context.source.clone(),
                        reason: "source key is not an original declaration in this plan",
                    })?;
            if binding.node != context.node || binding.address.kind() != context.kind {
                return Err(LegacyModuleIdentityError::Context {
                    key: context.source.clone(),
                    reason: "node or kind differs from this plan",
                });
            }
        }
        Ok(())
    }
}
