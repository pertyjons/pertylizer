//! Stable identities of lowered modulations.
use super::*;

/// Stable authored target identity for a lowered project Mod Grid route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub enum ModGridTargetIdentity {
    Node(synth_project_v2::identity::NodeId),
    TrackMix(synth_project_v2::identity::TrackId),
    ChannelMix(synth_project_v2::identity::ChannelId),
    TrackSend {
        track: synth_project_v2::identity::TrackId,
        target: synth_project_v2::identity::BusId,
    },
    BusMix(synth_project_v2::identity::BusId),
    InstanceTrim(synth_project_v2::identity::InstrumentId),
    PatchTrim(synth_project_v2::identity::PatchId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub enum NativeModulationIdentity {
    /// Route lowered from a patch-local modulation matrix node.
    Matrix {
        owner: LogicalNodeIdentity,
        position: ModMatrixPosition,
    },
    /// Route lowered from a project-level Mod Grid edge and concrete target.
    ModGrid {
        grid: synth_project_v2::identity::GraphId,
        edge: synth_project_v2::identity::EdgeId,
        assignment: Option<synth_project_v2::identity::TrackId>,
        target: ModGridTargetIdentity,
        parameter: ParameterId,
    },
}

impl NativeModulationIdentity {
    pub const fn new(owner: LogicalNodeIdentity, position: ModMatrixPosition) -> Self {
        Self::Matrix { owner, position }
    }
    pub const fn mod_grid(
        grid: synth_project_v2::identity::GraphId,
        edge: synth_project_v2::identity::EdgeId,
        assignment: Option<synth_project_v2::identity::TrackId>,
        target: ModGridTargetIdentity,
        parameter: ParameterId,
    ) -> Self {
        Self::ModGrid {
            grid,
            edge,
            assignment,
            target,
            parameter,
        }
    }
    pub const fn matrix_owner(self) -> Option<LogicalNodeIdentity> {
        match self {
            Self::Matrix { owner, .. } => Some(owner),
            Self::ModGrid { .. } => None,
        }
    }
    pub const fn matrix_position(self) -> Option<ModMatrixPosition> {
        match self {
            Self::Matrix { position, .. } => Some(position),
            Self::ModGrid { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LoweredModulation {
    pub(super) identity: NativeModulationIdentity,
    pub(super) ir: IrModulation,
}

impl LoweredModulation {
    pub(in super::super) const fn new(
        identity: NativeModulationIdentity,
        ir: IrModulation,
    ) -> Self {
        Self { identity, ir }
    }
    pub const fn identity(self) -> NativeModulationIdentity {
        self.identity
    }
    pub const fn ir(self) -> IrModulation {
        self.ir
    }
}
