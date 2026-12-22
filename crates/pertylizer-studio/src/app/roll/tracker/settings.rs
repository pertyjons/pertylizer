//! Tracker display settings and tools.
use super::*;

#[derive(Clone)]
pub(in crate::app::roll) struct Settings {
    pub enabled: Signal<bool>,
    pub(super) record: Signal<bool>,
    pub(super) octave: Signal<MidiNote>,
    pub(super) velocity: Signal<Level>,
    pub(super) length: Signal<TickSpan>,
    pub(super) advance: Signal<TickSpan>,
    pub spacing: Signal<Option<TickSpan>>,
    pub compact: Signal<bool>,
    pub hex: Signal<bool>,
    pub map: Signal<bool>,
}

impl Settings {
    pub fn new(ui: &Runtime, enabled: Signal<bool>) -> Self {
        Self {
            enabled,
            record: ui.signal(false),
            octave: ui.signal(LOW),
            velocity: ui.signal(Level(NoteVelocity::new(UnitValue::MAX))),
            length: ui.signal(STEP),
            advance: ui.signal(STEP),
            spacing: ui.signal(None),
            compact: ui.signal(false),
            hex: ui.signal(true),
            map: ui.signal(true),
        }
    }
    pub fn tools(
        &self,
        ui: &impl pert_ui::StateOwner,
        prefix: &str,
    ) -> Result<Element, RuntimeError> {
        use pert_ui::{Choice, InlineSelect, Toggle};
        let lengths = || {
            [
                ("1/32", 120),
                ("1/16", 240),
                ("1/8", 480),
                ("1/4", 960),
                ("1/2", 1920),
            ]
        };
        let ticks = || lengths().map(|(name, n)| Choice::new(TickSpan::new(n), name));
        let pitches = (1..=8)
            .map(|octave| MidiNote::new((octave + 1) * 12).map(|n| Choice::new(n, note_name(n))))
            .collect::<Result<Vec<_>, _>>()
            .map_err(pert_ui::ApplicationError::new)?;
        let levels = [32u8, 64, 80, 96, 112, 127]
            .into_iter()
            .map(|v| {
                UnitValue::try_from(f32::from(v) / 127.)
                    .map(|u| Choice::new(Level(NoteVelocity::new(u)), v.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(pert_ui::ApplicationError::new)?;
        let tools = Row::new([
            Toggle::new(self.record.clone(), "Step Record").key(format!("{prefix}-step-record")),
            InlineSelect::new(ui, self.octave.clone(), pitches)
                .map_err(pert_ui::ApplicationError::new)?
                .label("Base")
                .key("octave"),
            InlineSelect::new(ui, self.velocity.clone(), levels)
                .map_err(pert_ui::ApplicationError::new)?
                .label("Vel")
                .key("velocity"),
            InlineSelect::new(ui, self.length.clone(), ticks())
                .map_err(pert_ui::ApplicationError::new)?
                .label("Length")
                .key("length"),
            InlineSelect::new(
                ui,
                self.advance.clone(),
                std::iter::once(Choice::new(TickSpan::new(0), "Stay")).chain(ticks()),
            )
            .map_err(pert_ui::ApplicationError::new)?
            .label("Advance")
            .key("advance"),
            InlineSelect::new(
                ui,
                self.spacing.clone(),
                std::iter::once(Choice::new(None, "Project"))
                    .chain(lengths().map(|(name, n)| Choice::new(Some(TickSpan::new(n)), name))),
            )
            .map_err(pert_ui::ApplicationError::new)?
            .label("Rows")
            .key("spacing"),
            Toggle::new(self.hex.clone(), "Hex").key(format!("{prefix}-hex")),
            Toggle::new(self.compact.clone(), "Compact").key("compact"),
        ])
        .key("step-tools");
        Ok(panels::toolbar(tools, "tracker-actions"))
    }
}
