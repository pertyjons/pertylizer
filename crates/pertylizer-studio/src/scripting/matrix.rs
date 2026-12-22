//! Modulation routes made on the canvas. A control output dropped on an input
//! that modulates a field, where the owned-patch path takes no direct cable,
//! becomes a route in the patch's Mod Matrix, which is added when the patch
//! has none with a free slot.
use crate::{document::Error, song::Song};
use synth_project_v2::authoring::presentation::{PortDirection, PortType};
use synth_project_v2::{
    authoring::{
        operations::{
            AtomicEdit, GraphConnection, GraphTarget, NativeNodeFactory, NodeDraft,
            ProjectOperation,
        },
        parameter_fields::ParameterOwner,
        presentation,
    },
    graph::{GraphDefinition, NodeDefinition},
    identity::{GraphId, NodeId},
    mod_matrix::{ModMatrixPosition, ModulationParameter, ModulationSource},
    parameter_reference::ParameterSelector,
    values::ParameterKey,
};

/// Where a route goes and what it connects.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct RoutePlan {
    graph: GraphId,
    /// The matrix and slot that take the route; none adds a matrix first.
    slot: Option<(NodeId, ModMatrixPosition)>,
    source: ModulationSource,
    destination: ModulationParameter,
}

/// A slot that holds a route or half of one, for marks outside the matrix's
/// card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RouteEnds {
    pub matrix: NodeId,
    pub slot: ModMatrixPosition,
    pub source: Option<ModulationSource>,
    pub destination: Option<ModulationParameter>,
}

impl RouteEnds {
    /// The node and output a signal source reads.
    pub fn socket(&self) -> Option<(NodeId, &str)> {
        match &self.source {
            Some(ModulationSource::Signal { node, port }) => Some((*node, port.as_str())),
            _ => None,
        }
    }

    /// The node and the key of the dial the route modulates: a native
    /// field, `cutoff`, or a Script parameter as its card keys it,
    /// `parameters-3`.
    pub fn field(&self) -> Option<(NodeId, String)> {
        let destination = self.destination.as_ref()?;
        let key = match &destination.parameter {
            ParameterSelector::Native(key) => key.as_str().to_owned(),
            ParameterSelector::Script(id) => format!("parameters-{}", id.as_u16()),
        };
        Some((destination.node, key))
    }

    /// The nodes the route joins, other than its matrix.
    pub fn ends(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.socket()
            .map(|(node, _)| node)
            .into_iter()
            .chain(self.destination.as_ref().map(|d| d.node))
    }
}

/// Every slot of a graph's matrices that names a source or a destination, in
/// matrix and slot order.
pub(crate) fn routes(graph: &GraphDefinition) -> Vec<RouteEnds> {
    let mut found = Vec::new();
    for node in &graph.nodes {
        let NodeDefinition::ModMatrix(matrix) = &node.definition else {
            continue;
        };
        for entry in matrix.slots() {
            if entry.source.is_some() || entry.destination.is_some() {
                found.push(RouteEnds {
                    matrix: node.id,
                    slot: entry.position,
                    source: entry.source.clone(),
                    destination: entry.destination.clone(),
                });
            }
        }
    }
    found
}

/// The end of a route a slot field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Source,
    Destination,
}

impl End {
    pub const BOTH: [Self; 2] = [Self::Source, Self::Destination];

    /// The field's path in its slot, `/slots/3/source`. The register
    /// addresses a slot by its index in the array, which is its position: a
    /// matrix holds every position once, in order.
    pub fn path(self, slot: ModMatrixPosition) -> String {
        let index = slot.as_u8();
        match self {
            Self::Source => format!("/slots/{index}/source"),
            Self::Destination => format!("/slots/{index}/destination"),
        }
    }
}

/// Brings a list of routes to one slot field's new native value, keeping the
/// list in matrix and slot order. A slot with neither end leaves the list.
pub(crate) fn follow(
    list: &mut Vec<RouteEnds>,
    order: &[NodeId],
    matrix: NodeId,
    slot: ModMatrixPosition,
    end: End,
    value: &serde_json::Value,
) -> Result<(), Error> {
    // Decode before touching the list, so a refused value changes nothing.
    let (source, destination) = match end {
        End::Source => (Some(serde_json::from_value(value.clone())?), None),
        End::Destination => (None, Some(serde_json::from_value(value.clone())?)),
    };
    let at = list
        .iter()
        .position(|r| r.matrix == matrix && r.slot == slot);
    let mut route = at.map_or_else(
        || RouteEnds {
            matrix,
            slot,
            source: None,
            destination: None,
        },
        |at| list.remove(at),
    );
    if let Some(source) = source {
        route.source = source;
    }
    if let Some(destination) = destination {
        route.destination = destination;
    }
    if route.source.is_some() || route.destination.is_some() {
        list.push(route);
    }
    let rank = |id: NodeId| order.iter().position(|o| *o == id);
    list.sort_by_key(|r| (rank(r.matrix), r.slot));
    Ok(())
}

/// Why a cable proposal is no route.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum NoRoute {
    /// Its ends are not a control output and an input that modulates a field.
    Ineligible,
    /// It is a route the patch cannot take.
    Refused(&'static str),
}

/// The route a cable proposal stands for, or why it is none.
pub(crate) fn plan(graph: &GraphDefinition, cable: &GraphConnection) -> Result<RoutePlan, NoRoute> {
    let field = eligible(graph, cable).map_err(|()| NoRoute::Ineligible)?;
    // Whether a module may modulate itself is the document's rule, as it is
    // for the card's pickers.
    let source = ModulationSource::Signal {
        node: cable.from.node,
        port: cable.from.port.clone(),
    };
    let destination = ModulationParameter {
        node: cable.to.node,
        parameter: ParameterSelector::Native(field),
    };
    let mut slot = None;
    for node in &graph.nodes {
        let NodeDefinition::ModMatrix(matrix) = &node.definition else {
            continue;
        };
        for entry in matrix.slots() {
            if entry.source.as_ref() == Some(&source)
                && entry.destination.as_ref() == Some(&destination)
            {
                return Err(NoRoute::Refused("This route already exists"));
            }
            let free =
                entry.source.is_none() && entry.destination.is_none() && entry.script.is_none();
            if free && slot.is_none() {
                slot = Some((node.id, entry.position));
            }
        }
    }
    Ok(RoutePlan {
        graph: graph.id,
        slot,
        source,
        destination,
    })
}

/// The field a cable's input modulates, when its output is a control signal
/// of the same voice patch.
fn eligible(graph: &GraphDefinition, cable: &GraphConnection) -> Result<ParameterKey, ()> {
    if cable.graph != graph.id {
        return Err(());
    }
    let node = |id| graph.nodes.iter().find(|n| n.id == id).ok_or(());
    let (from, to) = (node(cable.from.node)?, node(cable.to.node)?);
    let variant = |definition| ParameterOwner::Native(definition).variant().ok();
    variant(&from.definition)
        .and_then(|v| {
            presentation::ports(&v)
                .iter()
                .find(|p| p.direction == PortDirection::Output && p.key == cable.from.port.as_str())
        })
        .filter(|p| p.signal == PortType::Control)
        .ok_or(())?;
    let field = variant(&to.definition)
        .and_then(|v| {
            presentation::ports(&v)
                .iter()
                .find(|p| p.direction == PortDirection::Input && p.key == cable.to.port.as_str())
        })
        .and_then(|p| p.parameter)
        .map(|path| path.trim_start_matches('/'))
        .filter(|key| !key.contains('/'))
        .ok_or(())?;
    ParameterKey::try_from(field.to_owned()).map_err(|_| ())
}

/// Writes the route, adding a matrix first when the plan has no slot. A
/// matrix added for a route the document then refuses is taken back, so
/// the patch ends as it began. `placement` is part of adding a matrix.
/// Returns the matrix that holds the route.
pub(crate) fn apply(
    song: &mut Song,
    plan: RoutePlan,
    placement: Vec<ProjectOperation>,
) -> Result<NodeId, Error> {
    let voice = |song: &Song| -> Result<GraphDefinition, Error> {
        song.core
            .snapshot()
            .document()
            .data()
            .instruments
            .iter()
            .map(|i| &i.patch.graph)
            .find(|g| g.id == plan.graph)
            .cloned()
            .ok_or_else(|| "Instrument voice patch removed".into())
    };
    let (matrix, slot, added) = match plan.slot {
        Some((matrix, slot)) => (matrix, slot, false),
        None => {
            let before = voice(song)?;
            let add = ProjectOperation::AddNode {
                graph: GraphTarget::Existing(plan.graph),
                draft: NodeDraft {
                    description: String::new(),
                    factory: NativeNodeFactory::ModMatrix(Default::default()),
                },
            };
            let edit = std::iter::once(add).chain(placement).collect();
            crate::document::apply_all(song, AtomicEdit::new(edit))?;
            let matrix = voice(song)?
                .nodes
                .iter()
                .find(|n| !before.nodes.iter().any(|old| old.id == n.id))
                .ok_or("The new matrix is missing")?
                .id;
            // A new matrix's first slot.
            (matrix, ModMatrixPosition::try_from(0)?, true)
        }
    };
    let index = slot.as_u8();
    let fields = vec![
        (End::Source.path(slot), serde_json::to_string(&plan.source)?),
        (
            End::Destination.path(slot),
            serde_json::to_string(&plan.destination)?,
        ),
        (format!("/slots/{index}/amount"), "0".to_owned()),
        (format!("/slots/{index}/enabled"), "true".to_owned()),
    ];
    let expected = song.core.snapshot().revision().expected();
    if let Err(error) = song.write_fields_json(expected, matrix, &fields) {
        if added {
            let revision = song.core.snapshot().revision();
            if let Err(undo) = crate::song::restore(song, revision) {
                return Err(format!(
                    "{error}. Removing the matrix added for the route also failed: {undo}"
                )
                .into());
            }
        }
        return Err(error);
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests;
