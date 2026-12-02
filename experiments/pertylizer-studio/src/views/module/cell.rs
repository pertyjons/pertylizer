//! A dial or stepper with its caption and readout, one grid cell wide.
use pert_ui::{IntoElement, component::*};

/// The modulation marks beside a dial.
#[derive(Clone, Copy, Default)]
pub(super) struct Marks {
    pub lfo: bool,
    pub envelope: bool,
}

pub(super) const CAPTION: f32 = 16.0;
pub(super) const READOUT: f32 = 18.0;
const GAP: f32 = 2.0;

/// Room beside the dial for a caption or readout wider than it.
const SIDES: f32 = 46.0;
/// Space between the columns, and the rows, of a card's grids.
pub(super) const GRID_GAP: f32 = 4.0;

/// The width every cell has, whatever its caption and unit.
pub(super) fn width(cx: &MeasureContext<'_>) -> f32 {
    cx.metric(MetricRole::KnobDiameter) + SIDES
}

/// The same width for a grid built now. Studio keeps one density, and a cell
/// that measures wider widens its column.
pub(super) fn minimum(ui: &pert_ui::Runtime) -> Result<Length, RuntimeError> {
    let theme = ui.theme();
    let metrics = theme.metrics(theme.density()?)?;
    Ok(Length::new(
        metrics.metric(MetricRole::KnobDiameter) + SIDES,
    )?)
}

pub(super) struct NumberCell {
    children: Vec<Element>,
    marks: Marks,
    has_dial: bool,
    badge: bool,
}

impl NumberCell {
    /// `face` is the dial; a stepper has none and fills the dial's place itself.
    pub fn new(
        caption: &str,
        face: Option<Element>,
        value: Element,
        badge: Option<Element>,
        marks: Marks,
    ) -> Self {
        let has_dial = face.is_some();
        let has_badge = badge.is_some();
        let caption = pert_ui::Label::new(caption.to_owned())
            .style(pert_ui::TextStyle::Caption)
            .overflow(pert_ui::TextOverflow::Ellipsis)
            .key("caption");
        Self {
            children: std::iter::once(caption)
                .chain(face)
                .chain([value])
                .chain(badge)
                .collect(),
            marks,
            has_dial,
            badge: has_badge,
        }
    }
}

impl Component for NumberCell {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn measure(&self, cx: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(
            space.width().unwrap_or_else(|| width(cx)),
            CAPTION + GAP + cx.metric(MetricRole::KnobDiameter) + READOUT,
        )?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let dial = cx.measurement().metric(MetricRole::KnobDiameter);
        let badge = if self.badge {
            cx.measure(cx.len() - 1, Constraints::default())?.width()
        } else {
            0.0
        };
        let room = (size.width() - badge - 2.0).max(0.0);
        let caption = cx.measure(0, Constraints::default())?.width().min(room);
        let left = ((size.width() - caption - badge) / 2.0).max(0.0);
        cx.place(0, Rect::new(left, 0.0, caption, CAPTION)?)?;
        let top = CAPTION + GAP;
        if self.has_dial {
            let x = (size.width() - dial) / 2.0;
            cx.place(1, Rect::new(x, top, dial, dial)?)?;
            cx.place(2, Rect::new(1.0, top + dial, size.width() - 2.0, READOUT)?)?;
        } else {
            let height = 28.0_f32.min(dial);
            let y = top + (dial - height) / 2.0;
            cx.place(1, Rect::new(4.0, y, size.width() - 8.0, height)?)?;
        }
        if self.badge {
            let last = cx.len() - 1;
            cx.place(last, Rect::new(left + caption + 1.0, 0.0, badge, CAPTION)?)?;
        }
        Ok(())
    }
    fn paint_foreground(&self, p: &mut Painter) -> Result<(), DrawError> {
        let y = CAPTION + GAP + p.metric(MetricRole::KnobDiameter) / 2.0 - 4.0;
        let width = p.size().width();
        for (shown, x, role, outline) in [
            (
                self.marks.lfo,
                2.0,
                ColorRole::Secondary,
                &[(0., 5.), (3., 1.), (7., 9.), (11., 5.)][..],
            ),
            (
                self.marks.envelope,
                width - 13.,
                ColorRole::Primary,
                &[(0., 9.), (3., 0.), (6., 5.), (9., 5.), (12., 9.)][..],
            ),
        ] {
            if shown {
                let points = outline
                    .iter()
                    .map(|(dx, dy)| Point::new(x + dx * 0.72, y + dy * 0.72))
                    .collect::<Result<Vec<_>, _>>()?;
                let color = p.color(role);
                p.stroke_polyline(
                    &points,
                    StrokeStyle::new(Length::new(1.08)?).with_cap(pert_ui::LineCap::Round),
                    color,
                )?;
            }
        }
        Ok(())
    }
}
