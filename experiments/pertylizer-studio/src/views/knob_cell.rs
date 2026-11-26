//! The knob-lab Bakelite face, with Studio's native parameter input and value editor.
use pert_ui::{component::*, parameter::Parameter};

/// Even tracks keep partial dial rows aligned with the complete rows above.
pub(super) struct KnobRow<const COLUMNS: usize>(Vec<Element>);

impl<const COLUMNS: usize> KnobRow<COLUMNS> {
    pub(super) fn new(children: impl IntoIterator<Item = Element>) -> Self {
        Self(children.into_iter().collect())
    }
}

impl<const COLUMNS: usize> Component for KnobRow<COLUMNS> {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.0)
    }
    fn measure(&self, cx: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        let mut width = 0.0_f32;
        let mut height = 0.0_f32;
        for i in 0..cx.len() {
            let size = cx.measure(i, Constraints::default())?;
            width = width.max(size.width());
            height = height.max(size.height());
        }
        Ok(Size::new(
            space.width().unwrap_or(width * COLUMNS as f32),
            height,
        )?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let width = size.width() / COLUMNS as f32;
        for i in 0..cx.len() {
            cx.place(i, Rect::new(i as f32 * width, 0.0, width, size.height())?)?;
        }
        Ok(())
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
}

pub(super) struct KnobCell {
    children: Vec<Element>,
    parameter: Parameter<f32>,
    format: Box<dyn Fn(f32) -> String>,
    readout: String,
    position: f32,
    bipolar: bool,
    available: bool,
    has_lfo: bool,
    has_envelope: bool,
}

impl KnobCell {
    pub(super) fn with_links(mut self, links: Option<&super::outline::CutoffLinks>) -> Self {
        if let Some(links) = links {
            self.has_lfo = links.has_lfo;
            self.has_envelope = links.has_envelope;
            self.children.push(links.element());
        }
        self
    }
    pub(super) fn new(
        label: Element,
        parameter: Parameter<f32>,
        dial_key: &str,
        value: Element,
        bipolar: bool,
        format: impl Fn(f32) -> String + 'static,
    ) -> Self {
        let dial = Element::new(dial_key, pert_ui::Knob::new(parameter.clone()));
        Self {
            children: vec![label, dial, value],
            parameter,
            format: Box::new(format),
            readout: String::new(),
            position: 0.0,
            bipolar,
            available: true,
            has_lfo: false,
            has_envelope: false,
        }
    }
}

// The reference uses a 270-degree sweep, twenty intervals and a longer mark
// every fifth interval. Its polar coordinates put zero degrees at twelve o'clock.
fn bakelite(
    p: &mut Painter,
    center: Point,
    diameter: f32,
    position: f32,
    bipolar: bool,
    available: bool,
) -> Result<(), DrawError> {
    let scale = diameter * 0.00975;
    let point = |angle: f32, radius: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        Point::new(
            center.x() + radius * scale * sin,
            center.y() - radius * scale * cos,
        )
    };
    let spoke = |p: &mut Painter, angle, r1, r2, width: f32, role| {
        p.stroke_polyline(
            &[point(angle, r1)?, point(angle, r2)?],
            StrokeStyle::new(Length::new((width * scale).max(0.8))?)
                .with_cap(pert_ui::LineCap::Round),
            p.color(role),
        )
    };
    // Cover the native face while preserving its outer focus/error indicators.
    let backdrop_radius = diameter * 0.5;
    p.fill_ellipse(
        Rect::new(
            center.x() - backdrop_radius,
            center.y() - backdrop_radius,
            diameter,
            diameter,
        )?,
        p.color(ColorRole::Surface),
    )?;
    let active = if available {
        ColorRole::Primary
    } else {
        ColorRole::Muted
    };
    let angle = -135.0 + 270.0 * position;
    let origin = if bipolar { 0.0_f32 } else { -135.0 };
    for index in 0..=20 {
        let tick = -135.0 + 13.5 * index as f32;
        let lit = (origin.min(angle)..=origin.max(angle)).contains(&tick);
        spoke(
            p,
            tick,
            44.0,
            if index % 5 == 0 { 52.0 } else { 49.0 },
            if lit { 4.8 } else { 1.5 },
            if lit { active } else { ColorRole::Outline },
        )?;
    }
    for (radius, role) in [
        (39.0, ColorRole::Muted),
        (33.0, ColorRole::SurfaceHover),
        (31.0, ColorRole::SurfaceContainer),
    ] {
        let r = radius * scale;
        p.fill_ellipse(
            Rect::new(center.x() - r, center.y() - r, 2.0 * r, 2.0 * r)?,
            p.color(role),
        )?;
    }
    spoke(p, angle, 4.0, 33.0, 8.5, active)
}

impl Component for KnobCell {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let snapshot = cx.read_paint(&self.parameter.snapshot())?;
        let value = snapshot.preview.unwrap_or(snapshot.base);
        let spec = self.parameter.spec()?;
        self.position = spec.normalize(&value)?.get();
        self.available = snapshot.available && spec.is_editable();
        self.readout = (self.format)(value);
        Ok(())
    }
    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let diameter = cx.metric(MetricRole::KnobDiameter);
        let caption = cx.measure(0, Constraints::default())?.width();
        let badge = if cx.len() > 3 {
            cx.measure(3, Constraints::default())?.width() + 2.0
        } else {
            0.0
        };
        let spec = self.parameter.spec()?;
        let mut width = (diameter + 32.0).max(caption + badge + 4.0);
        for value in [spec.minimum(), spec.maximum()] {
            let sample = (self.format)(value);
            width = width.max(
                cx.text(&sample, None, pert_ui::TextStyle::MonospaceCaption)?
                    .size()
                    .width()
                    + 4.0,
            );
        }
        Ok(Size::new(width, diameter + 36.0)?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let d = cx.measurement().metric(MetricRole::KnobDiameter);
        let w = size.width();
        let label = cx.measure(0, Constraints::default())?.width().min(w);
        let badge = if cx.len() > 3 {
            cx.measure(3, Constraints::default())?.width() + 2.0
        } else {
            0.0
        };
        let left = ((w - label - badge) / 2.0).max(0.0);
        cx.place(0, Rect::new(left, 0.0, label, 16.0)?)?;
        if cx.len() > 3 {
            cx.place(3, Rect::new(left + label + 2.0, 0.0, badge - 2.0, 16.0)?)?;
        }
        cx.place(1, Rect::new((w - d) / 2.0, 16.0, d, d)?)?;
        cx.place(2, Rect::new(1.0, d + 16.0, (w - 2.0).max(0.0), 20.0)?)?;
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        if p.focus_within() {
            p.stroke_shape(
                Rect::from_size(p.size()),
                Shape::rounded(Length::new(4.0)?),
                Length::new(1.0)?,
                p.color(ColorRole::FocusRing),
            )?;
        }
        Ok(())
    }
    fn paint_foreground(&self, p: &mut Painter) -> Result<(), DrawError> {
        let d = p.metric(MetricRole::KnobDiameter);
        let w = p.size().width();
        bakelite(
            p,
            Point::new(w / 2.0, 16.0 + d / 2.0)?,
            d,
            self.position,
            self.bipolar,
            self.available,
        )?;
        let y = 16.0 + d / 2.0 - 4.0;
        for (shown, x, role, outline) in [
            (
                self.has_lfo,
                2.0,
                ColorRole::Secondary,
                &[(0., 5.), (3., 1.), (7., 9.), (11., 5.)][..],
            ),
            (
                self.has_envelope,
                w - 13.,
                ColorRole::Primary,
                &[(0., 9.), (3., 0.), (6., 5.), (9., 5.), (12., 9.)][..],
            ),
        ] {
            if shown {
                let points = outline
                    .iter()
                    .map(|(dx, dy)| Point::new(x + dx * 0.72, y + dy * 0.72))
                    .collect::<Result<Vec<_>, _>>()?;
                p.stroke_polyline(
                    &points,
                    StrokeStyle::new(Length::new(1.08)?).with_cap(pert_ui::LineCap::Round),
                    p.color(role),
                )?;
            }
        }
        if !p.focus_within() {
            // At rest, show the lab's centered, plain readout. The underlying
            // editor owns hit testing, draft text, validation and focus.
            p.fill_rect(
                Rect::new(0.0, d + 16.0, w, 20.0)?,
                p.color(ColorRole::Surface),
            );
            let text = p.text(&self.readout, None, pert_ui::TextStyle::MonospaceCaption)?;
            text.paint(
                p,
                Point::new((w - text.size().width()) / 2.0, d + 16.0)?,
                p.color(ColorRole::OnSurface),
            )?;
        }
        Ok(())
    }
}
