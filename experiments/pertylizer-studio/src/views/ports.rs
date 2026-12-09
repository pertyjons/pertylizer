//! Patch ports, shared by the module layout and cable endpoints.
use pert_ui::{ColorRole, GeometryError, Point, Size};
use synth_engine_v2::{ir::PortId, validate::PortDirection};

/// What a socket carries, as its color and cable weight show it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    Audio,
    Control,
    Gate,
}

impl Signal {
    pub fn of(signal: synth_project_v2::authoring::presentation::PortType) -> Self {
        use synth_project_v2::authoring::presentation::PortType;
        match signal {
            PortType::Audio => Self::Audio,
            PortType::Gate => Self::Gate,
            // MIDI does not reach a patch socket. Control is the nearest look.
            PortType::Control | PortType::Midi => Self::Control,
        }
    }

    pub fn role(self) -> ColorRole {
        match self {
            Self::Audio => ColorRole::Primary,
            Self::Control => ColorRole::Secondary,
            Self::Gate => ColorRole::Warning,
        }
    }

    /// A cable's stroke width before zoom.
    pub fn weight(self) -> f32 {
        match self {
            Self::Audio => 2.5,
            Self::Control | Self::Gate => 1.25,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Audio => "Audio",
            Self::Control => "Control",
            Self::Gate => "Gate",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Port {
    pub direction: PortDirection,
    pub id: PortId,
    pub signal: Signal,
}

/// A socket's key on its card, `in-cutoff_cv`.
pub(super) fn socket_key(side: PortDirection, name: &str) -> String {
    let side = match side {
        PortDirection::Input => "in",
        PortDirection::Output => "out",
    };
    format!("{side}-{name}")
}

pub(super) const SOCKET_RADIUS: f32 = 6.0;
/// From a card's edge to the center of its sockets.
pub(super) const SOCKET_INSET: f32 = 12.0;
/// From a socket's center to its label.
pub(super) const LABEL_GAP: f32 = SOCKET_RADIUS + 5.0;
/// The narrowest rail, when its labels are short.
pub(super) const RAIL_WIDTH: f32 = 28.0;
const PITCH: f32 = 24.0;

/// Coordinates local to the module. Only placement depends on order within a side.
pub(super) fn socket(
    size: Size,
    ports: &[Port],
    port: Port,
    title_height: f32,
) -> Result<Point, GeometryError> {
    let preceding = ports
        .iter()
        .take_while(|p| **p != port)
        .filter(|p| p.direction == port.direction)
        .count();
    let y = title_height + 36.0 + preceding as f32 * PITCH;
    let x = match port.direction {
        PortDirection::Input => SOCKET_INSET,
        PortDirection::Output => size.width() - SOCKET_INSET,
    };
    Point::new(x, y)
}
