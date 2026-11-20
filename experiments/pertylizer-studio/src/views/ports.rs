//! Example patch ports, shared by the module layout and cable endpoints.
use pert_ui::{GeometryError, Point, Size};
use synth_engine_v2::{
    ir::{PortId, SignalDomain},
    node::{NodeKindId, catalog},
    validate::PortDirection,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Port {
    pub direction: PortDirection,
    pub id: PortId,
    pub domain: SignalDomain,
}

impl Port {
    pub const AUDIO_IN: Self = Self {
        direction: PortDirection::Input,
        id: PortId::FIRST,
        domain: SignalDomain::Audio,
    };
    pub const AUDIO_OUT: Self = Self {
        direction: PortDirection::Output,
        ..Self::AUDIO_IN
    };
    pub const CONTROL_IN: Self = Self {
        direction: PortDirection::Input,
        id: synth_engine_v2::node::AMPLIFIER_CONTROL,
        domain: SignalDomain::Control,
    };
    pub const CONTROL_OUT: Self = Self {
        direction: PortDirection::Output,
        id: PortId::FIRST,
        domain: SignalDomain::Control,
    };

    pub fn key(self) -> String {
        format!("{}-{}", self.direction, self.id.as_raw())
    }
    pub fn caption(self) -> String {
        let side = match self.direction {
            PortDirection::Input => "In",
            PortDirection::Output => "Out",
        };
        format!("{:?} {side}", self.domain)
    }
}

pub(super) fn filter_ports() -> Result<Vec<Port>, pert_ui::RuntimeError> {
    let filter = catalog()
        .into_iter()
        .find(|kind| kind.id == NodeKindId::Filter)
        .ok_or_else(|| {
            pert_ui::ApplicationError::new(std::io::Error::other("Filter missing from V2 catalog"))
        })?;
    Ok(filter
        .ports
        .into_iter()
        .map(|p| Port {
            direction: p.direction,
            id: p.id,
            domain: p.domain,
        })
        .collect())
}

pub(super) const SOCKET_RADIUS: f32 = 6.0;
pub(super) const RAIL_WIDTH: f32 = 28.0;

/// Coordinates local to the module. Only placement depends on order within a side.
pub(super) fn socket(size: Size, ports: &[Port], port: Port) -> Result<Point, GeometryError> {
    let preceding = ports
        .iter()
        .take_while(|p| **p != port)
        .filter(|p| p.direction == port.direction)
        .count();
    let y = super::module_frame::TITLE_HEIGHT + 36.0 + preceding as f32 * 24.0;
    let x = match port.direction {
        PortDirection::Input => RAIL_WIDTH / 2.0,
        PortDirection::Output => size.width() - RAIL_WIDTH / 2.0,
    };
    Point::new(x, y)
}
