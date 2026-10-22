//! Persisted presentation intent and typed references; no frontend widget state.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::{
    document::{DocumentError, DocumentWalk},
    identity::{EditorLayoutId, GraphId, GroupId, InstrumentId, NodeId},
    identity_table::{EntityIdentity, EntityOwner},
    schema::required_option,
    values::{CanvasCoordinate, PortKey, ProjectColor, ViewZoom},
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasPosition {
    pub x: CanvasCoordinate,
    pub y: CanvasCoordinate,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport {
    pub origin: CanvasPosition,
    pub zoom: ViewZoom,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeLayout {
    pub node: NodeId,
    pub position: CanvasPosition,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExposedPort {
    pub label: String,
    pub node: NodeId,
    pub port: PortKey,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleGroup {
    pub id: GroupId,
    pub name: String,
    pub color: ProjectColor,
    pub position: CanvasPosition,
    pub collapsed: bool,
    pub members: Vec<NodeId>,
    pub inputs: Vec<ExposedPort>,
    pub outputs: Vec<ExposedPort>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphLayout {
    pub id: EditorLayoutId,
    pub graph: GraphId,
    pub nodes: Vec<NodeLayout>,
    pub groups: Vec<ModuleGroup>,
    #[serde(deserialize_with = "required_option")]
    pub viewport: Option<Viewport>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorMetadata {
    #[serde(deserialize_with = "required_option")]
    pub focused_instrument: Option<InstrumentId>,
    pub layouts: Vec<GraphLayout>,
    pub row_grid: EditorRowGrid,
    /// Absence of an entry means unassigned editor lane, never lane zero.
    pub note_lanes: Vec<NoteLaneIntent>,
}

impl EditorMetadata {
    pub(crate) fn canonicalize(&mut self) {
        self.note_lanes.sort_by_key(|entry| entry.note);
        for layout in &mut self.layouts {
            layout.nodes.sort_by_key(|node| node.node);
        }
    }
    pub(crate) fn walk(&self, walk: &mut DocumentWalk) {
        for entry in &self.note_lanes {
            walk.reference(entry.note, "editor.note_lane");
        }
        if let Some(id) = self.focused_instrument {
            walk.reference(id, "editor.focused_instrument");
        }
        for layout in &self.layouts {
            walk.root(layout.id);
            walk.reference(layout.graph, "layout.graph");
            let owner = EntityOwner::Entity(EntityIdentity::of(layout.graph));
            for node in &layout.nodes {
                walk.owned_reference(node.node, owner, "layout.node");
            }
            for group in &layout.groups {
                walk.owned(group.id, layout.id);
                for id in &group.members {
                    walk.owned_reference(*id, owner, "group.member");
                }
                for port in group.inputs.iter().chain(&group.outputs) {
                    walk.owned_reference(port.node, owner, "group.exposed_port");
                }
            }
        }
    }
    pub(crate) fn validate_structure(&self) -> Result<(), DocumentError> {
        if u64::from(self.row_grid.rows.as_u32())
            .checked_mul(self.row_grid.ticks_per_row.as_u64())
            .is_none()
        {
            return Err(DocumentError::EditorGridOverflow);
        }
        let lanes: BTreeSet<_> = self.note_lanes.iter().map(|entry| entry.note).collect();
        if lanes.len() != self.note_lanes.len() {
            return Err(DocumentError::DuplicateNoteLane);
        }
        let mut graphs = BTreeSet::new();
        for layout in &self.layouts {
            if !graphs.insert(layout.graph) {
                return Err(DocumentError::DuplicateGraphLayout(layout.graph));
            }
            let mut grouped_nodes = BTreeSet::new();
            for group in &layout.groups {
                let members: BTreeSet<_> = group.members.iter().copied().collect();
                let inputs: BTreeSet<_> = group
                    .inputs
                    .iter()
                    .map(|port| (port.node, &port.port))
                    .collect();
                let outputs: BTreeSet<_> = group
                    .outputs
                    .iter()
                    .map(|port| (port.node, &port.port))
                    .collect();
                if members.len() != group.members.len()
                    || inputs.len() != group.inputs.len()
                    || outputs.len() != group.outputs.len()
                {
                    return Err(DocumentError::DuplicateGroupReference);
                }
                for node in &group.members {
                    if !grouped_nodes.insert(*node) {
                        return Err(DocumentError::GroupMembershipConflict(*node));
                    }
                }
                for port in group.inputs.iter().chain(&group.outputs) {
                    if !members.contains(&port.node) {
                        return Err(DocumentError::ExposedPortNotMember {
                            group: group.id,
                            node: port.node,
                        });
                    }
                }
            }
            let unique: BTreeSet<_> = layout.nodes.iter().map(|node| node.node).collect();
            if unique.len() != layout.nodes.len() {
                return Err(DocumentError::DuplicateNodeLayout);
            }
        }
        Ok(())
    }
}

/// Presentation grid dimensions are separate from musical clip duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct EditorRowCount(std::num::NonZeroU32);
impl EditorRowCount {
    pub const fn as_u32(self) -> u32 {
        self.0.get()
    }
}
impl TryFrom<u32> for EditorRowCount {
    type Error = crate::values::ValueError;
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        std::num::NonZeroU32::new(value)
            .map(Self)
            .ok_or(crate::values::ValueError::Range)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct EditorTicksPerRow(std::num::NonZeroU64);
impl EditorTicksPerRow {
    pub const fn as_u64(self) -> u64 {
        self.0.get()
    }
}
impl TryFrom<u64> for EditorTicksPerRow {
    type Error = crate::values::ValueError;
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        std::num::NonZeroU64::new(value)
            .map(Self)
            .ok_or(crate::values::ValueError::Range)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorRowGrid {
    pub rows: EditorRowCount,
    pub ticks_per_row: EditorTicksPerRow,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct VoiceLaneIndex(u8);
impl VoiceLaneIndex {
    pub const fn new(value: u8) -> Self {
        Self(value)
    }
    pub const fn as_u8(self) -> u8 {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteLaneIntent {
    pub note: crate::identity::NoteId,
    pub lane: VoiceLaneIndex,
}
