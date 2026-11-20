//! Compact dial with a caption and an independently editable readout.
use pert_ui::{component::*, parameter::Parameter};

pub(super) struct KnobCell {
    children: Vec<Element>,
    bipolar: Option<Parameter<f32>>,
    deviation: f32,
}

const DIAL: f32 = 32.0;
const TOP: f32 = 20.0;

impl KnobCell {
    pub(super) fn new(
        label: Element,
        dial: Element,
        value: Element,
        bipolar: Option<Parameter<f32>>,
    ) -> Self {
        Self {
            children: vec![label, dial, value],
            bipolar,
            deviation: 0.0,
        }
    }
}

impl Component for KnobCell {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        if let Some(parameter) = &self.bipolar {
            let snapshot = cx.read_paint(&parameter.snapshot())?;
            let value = snapshot.preview.unwrap_or(snapshot.base);
            self.deviation = 2.0 * parameter.spec()?.normalize(&value)?.get() - 1.0;
        }
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::from([80, 74]))
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let width = size.width();
        let label = cx.measure(0, Constraints::default())?.width().min(width);
        cx.place(0, Rect::new((width - label) / 2.0, 0.0, label, TOP - 4.0)?)?;
        cx.place(1, Rect::new((width - DIAL) / 2.0, TOP, DIAL, DIAL)?)?;
        cx.place(2, Rect::new(2.0, TOP + DIAL, (width - 4.0).max(0.0), 22.0)?)?;
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let center = p.size().width() / 2.0;
        let disc = Rect::new(center - 12.0, TOP + 4.0, 24.0, 24.0)?;
        p.fill_ellipse(disc, p.color(ColorRole::SurfaceContainer))?;
        Ok(())
    }

    // pert-ui supports arcs from the minimum or the reset value. These
    // bipolar parameters have nonzero reset values, so paint their track
    // around the midpoint while retaining the native dial's input and focus.
    fn paint_foreground(&self, p: &mut Painter) -> Result<(), DrawError> {
        if self.bipolar.is_none() {
            return Ok(());
        }
        let center = Point::new(p.size().width() / 2.0, TOP + DIAL / 2.0)?;
        let stroke = p.metric(MetricRole::KnobStroke).min(DIAL / 4.0);
        let radius =
            Length::new(((DIAL - stroke) / 2.0 - p.metric(MetricRole::FocusWidth)).max(0.0))?;
        let width = Length::new(stroke)?;
        let sweep = 135.0 * self.deviation;
        p.stroke_arc(
            center,
            radius,
            135.0,
            270.0,
            width,
            p.color(ColorRole::Outline),
        )?;
        p.stroke_arc(
            center,
            radius,
            270.0 + sweep.min(0.0),
            sweep.abs(),
            width,
            p.color(ColorRole::Primary),
        )?;
        p.fill_rect(
            Rect::new(center.x() - 1.0, TOP - 3.0, 2.0, 4.0)?,
            p.color(ColorRole::OnSurface),
        );
        Ok(())
    }
}
