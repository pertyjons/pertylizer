//! Complete global return/master insert preparation against reserved cold owners.
mod reporting;
mod source;
use super::*;
use crate::{
    authoring::{
        copy::legacy_modules::library::instruments::mixer::LegacyReturnKey,
        saved_modules::SavedModuleCount,
    },
    conversion::{
        catalogue::Catalogue,
        graph_parts::effect_chain::*,
        report::{Normalization, Omission},
        source::{JsonPointer, SourceDocument},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{MasterBus, ReturnBus},
    editor::{EditorLayoutScope, EditorLayoutVersion, EditorMetadata, GraphLayout},
    graph::GraphDefinition,
    identity::{AllocationError, BusId, GraphId, NodeId, PersistentId},
};

#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct GlobalEffectCarrierCount(usize);
impl GlobalEffectCarrierCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct GlobalEffectLimits {
    pub carriers: GlobalEffectCarrierCount,
    pub modules: SavedModuleCount,
    pub fields: SourceRecordFieldCount,
}
#[derive(Debug)]
pub struct GlobalEffectContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub master: &'a MasterBus,
    pub returns: &'a [ReturnBus],
    pub catalogue: &'a Catalogue,
    pub limits: GlobalEffectLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum GlobalEffectError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Chain(#[from] EffectChainError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error("global effect carriers or raw effects exceed a trusted limit")]
    Limit,
    #[error("constructed global bus roles differ from their source reservations")]
    Context,
}
#[derive(Debug)]
struct Chain {
    graph: GraphDefinition,
    order: Vec<NodeId>,
    layout: Option<GraphLayout>,
    bindings: EffectChainBindings,
    trace: EffectChainTrace,
}
#[derive(Clone, Copy, Debug)]
enum OrderPolicy {
    Field,
    Contribution,
    RepairedEmptyContribution,
}
#[derive(Debug, Clone, Copy)]
enum RowOrigin {
    Source,
    DefaultAnchor,
}
#[derive(Debug)]
struct Row {
    origin: RowOrigin,
    source: JsonPointer,
    action: Action,
}
#[derive(Debug)]
enum Action {
    Bus(BusId),
    Order {
        bus: Option<BusId>,
        normalization: Option<Normalization>,
        policy: OrderPolicy,
    },
    OmittedValue(Omission),
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedGlobalEffects {
    source: Arc<SourceDocument>,
    master: (BusId, GraphId),
    returns: BTreeMap<BusId, GraphId>,
    chains: BTreeMap<BusId, Chain>,
    rows: Vec<Row>,
}
impl ConvertedGlobalEffects {
    pub fn bindings(&self, bus: BusId) -> Option<&EffectChainBindings> {
        self.chains.get(&bus).map(|chain| &chain.bindings)
    }
    fn matches_owners(&self, master: &MasterBus, returns: &[ReturnBus]) -> bool {
        if (master.id, master.effects.id) != self.master || returns.len() != self.returns.len() {
            return false;
        }
        let mut seen = BTreeSet::new();
        returns
            .iter()
            .all(|bus| seen.insert(bus.id) && self.returns.get(&bus.id) == Some(&bus.effects.id))
    }
    /// Only unpublished candidate chain/order/layout parts are replaced. Faders,
    /// sends and unrelated editor metadata remain owned by their own stages.
    pub fn apply_to(
        &self,
        master: &mut MasterBus,
        returns: &mut [ReturnBus],
        editor: &mut EditorMetadata,
    ) -> Result<(), GlobalEffectError> {
        if !self.matches_owners(master, returns) {
            return Err(GlobalEffectError::Context);
        }
        let graphs: BTreeSet<_> = self.chains.values().map(|chain| chain.graph.id).collect();
        // All owner roles are checked before the first mutation.
        if let Some(chain) = self.chains.get(&master.id) {
            master.effects.clone_from(&chain.graph);
            master.effect_order.clone_from(&chain.order);
        }
        for bus in returns {
            if let Some(chain) = self.chains.get(&bus.id) {
                bus.effects.clone_from(&chain.graph);
                bus.effect_order.clone_from(&chain.order);
            }
        }
        editor.layouts.retain(|layout| {
            !layout
                .scope
                .graph()
                .is_some_and(|graph| graphs.contains(&graph))
        });
        editor.layouts.extend(
            self.chains
                .values()
                .filter_map(|chain| chain.layout.clone()),
        );
        Ok(())
    }
}

pub fn prepare_global_effects(
    context: GlobalEffectContext<'_>,
    allocation: &mut AllocationBatch,
) -> Result<ConvertedGlobalEffects, GlobalEffectError> {
    context
        .owners
        .check_allocation(allocation, context.authority)?;
    let snapshot = allocation.candidate_snapshot(context.authority)?;
    snapshot.validate_id(context.master.id)?;
    snapshot.validate_id(context.master.effects.id)?;
    if context.master.id.ordinal() == context.master.effects.id.ordinal() {
        return Err(GlobalEffectError::Context);
    }
    let source = context.owners.census().source().clone();
    let returns = return_roles(&context, allocation)?;
    let mut records = BTreeMap::<BusId, Vec<JsonPointer>>::new();
    records.insert(context.master.id, Vec::new());
    for bus in returns.keys() {
        records.insert(*bus, Vec::new());
    }
    let mut rows = Vec::new();
    source::collect(
        &context,
        allocation,
        &source,
        &returns,
        &mut records,
        &mut rows,
    )?;
    let mut chains = BTreeMap::new();
    for (bus, paths) in records {
        let graph = if bus == context.master.id {
            context.master.effects.id
        } else {
            *returns.get(&bus).ok_or(GlobalEffectError::Context)?
        };
        let (parts, trace) = convert_effect_chain(
            source.clone(),
            &paths,
            graph,
            context.catalogue,
            allocation,
            EffectChainLimits {
                modules: context.limits.modules,
                fields: context.limits.fields,
            },
        )?;
        let layout = if parts.positions.is_empty() {
            None
        } else {
            Some(GraphLayout {
                version: EditorLayoutVersion,
                id: allocation.allocate()?,
                scope: EditorLayoutScope::Graph { graph },
                nodes: parts.positions,
                groups: Vec::new(),
                viewport: None,
            })
        };
        chains.insert(
            bus,
            Chain {
                graph: parts.graph,
                order: parts.order,
                layout,
                bindings: parts.bindings,
                trace,
            },
        );
    }
    Ok(ConvertedGlobalEffects {
        source,
        master: (context.master.id, context.master.effects.id),
        returns,
        chains,
        rows,
    })
}
fn return_roles(
    context: &GlobalEffectContext<'_>,
    allocation: &AllocationBatch,
) -> Result<BTreeMap<BusId, GraphId>, GlobalEffectError> {
    let source = context.owners.census().source();
    let mut reserved = BTreeMap::new();
    for (_, pool) in context.owners.census().pools() {
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                continue;
            }
            let key = entry.key().ok_or(GlobalEffectError::Context)?;
            let ReservedOwnerResolution::Reserved(owner) =
                context
                    .owners
                    .resolve(source, allocation, context.authority, key)?
            else {
                return Err(GlobalEffectError::Context);
            };
            let ordinals = match owner {
                ReservedProjectOwner::ReturnBus(owner) => {
                    reserved.insert(owner.bus(), owner.effects());
                    vec![owner.bus().ordinal(), owner.effects().ordinal()]
                }
                ReservedProjectOwner::Instrument(owner) => vec![
                    owner.instrument().ordinal(),
                    owner.patch().ordinal(),
                    owner.channel().ordinal(),
                    owner.graphs().voice().ordinal(),
                    owner.graphs().effects().ordinal(),
                ],
                ReservedProjectOwner::NoteGraph(id) | ReservedProjectOwner::ModGraph(id) => {
                    vec![id.ordinal()]
                }
                ReservedProjectOwner::Track(id) => vec![id.ordinal()],
                ReservedProjectOwner::Pattern(id) => vec![id.ordinal()],
                ReservedProjectOwner::Section(id) => vec![id.ordinal()],
            };
            let overlaps_master = ordinals.iter().any(|ordinal| {
                *ordinal == context.master.id.ordinal()
                    || *ordinal == context.master.effects.id.ordinal()
            });
            if overlaps_master {
                return Err(GlobalEffectError::Context);
            }
        }
    }
    let mut result = BTreeMap::new();
    let mut graphs = BTreeSet::from([context.master.effects.id]);
    for bus in context.returns {
        if bus.id == context.master.id
            || reserved.get(&bus.id) != Some(&bus.effects.id)
            || result.insert(bus.id, bus.effects.id).is_some()
            || !graphs.insert(bus.effects.id)
        {
            return Err(GlobalEffectError::Context);
        }
    }
    Ok(result)
}
