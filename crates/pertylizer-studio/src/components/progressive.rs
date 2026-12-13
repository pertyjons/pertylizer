//! A progressive dial: each decade of its logarithmic scale takes an equal
//! share of the turn, so slow and fast values are equally easy to set. Its
//! track widens along the turn, as a taper is drawn, so it reads as a
//! different kind of dial from its neighbours; the part above the warm value
//! is drawn in the warning colour. The scale never changes. A typed value
//! outside it keeps its exact value, the pointer rests at the nearer end with
//! a dot beyond it, and a drag continues from where the value would lie on the
//! extended scale. The dial drives the field's own parameter, so its readout
//! follows. The face follows the Orbit study in pert-ui's knob lab.
use pert_ui::{
    ColorRole, LineCap, MetricRole, StrokeStyle,
    component::*,
    parameter::{AuthorityStatus, DeliveryStatus, EditOutcome, EditSession, Parameter},
};
use std::cell::Cell;

/// The share of the turn one arrow press, wheel step or Shift-free drag
/// pixel ratio moves, as on pert-ui's knob.
const STEP: f32 = 0.01;
const FINE: f32 = 0.1;
/// pert-ui's knob scale: 270 degrees, open at the bottom.
const START_DEGREES: f32 = 135.0;
const SWEEP_DEGREES: f32 = 270.0;
/// Segments drawn along the track, so its width can grow smoothly.
const SEGMENTS: u16 = 48;

/// A dial's logarithmic scale, and the value from which it is drawn warm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LogScale {
    low: f64,
    high: f64,
    warm: f64,
}

impl LogScale {
    /// `None` unless `0 < low <= warm <= high` and `low < high`, all finite.
    pub fn new(low: f32, high: f32, warm: f32) -> Option<Self> {
        let (low, high, warm) = (f64::from(low), f64::from(high), f64::from(warm));
        (low > 0.0 && high.is_finite() && low < high && (low..=high).contains(&warm))
            .then_some(Self { low, high, warm })
    }

    fn span(&self) -> f64 {
        (self.high / self.low).ln()
    }

    /// The value at a position. Positions outside 0..=1 extend the scale.
    pub fn value(&self, position: f32) -> f32 {
        let value = self.low * (self.span() * f64::from(position)).exp();
        // Bounded to the finite f32 range first, so the conversion only rounds.
        value.clamp(f64::from(f32::MIN_POSITIVE), f64::from(f32::MAX)) as f32
    }

    /// The position of a value on the extended scale. A value of zero or
    /// below has none, and rests at the start.
    pub fn position(&self, value: f32) -> f32 {
        let value = f64::from(value);
        if value.is_nan() || value <= 0.0 {
            return 0.0;
        }
        ((value / self.low).ln() / self.span()) as f32
    }

    /// Where the warm part of the track begins.
    fn warm(&self) -> f32 {
        self.position(self.warm as f32)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    Drag { y: f32, moved: bool },
    Key(KeyCode),
}

struct Active {
    edit: EditSession<f32>,
    gesture: Gesture,
    /// The position the gesture has reached, kept apart from the value so
    /// that small movements accumulate instead of rounding away.
    position: f32,
    /// Where the gesture began, so that returning there restores the exact
    /// value rather than its round trip through the scale.
    start: (f32, f32),
}

impl Active {
    /// The scale's ends, widened to include a start outside them, so a drag
    /// from a typed value never jumps to the scale.
    fn bounds(&self) -> (f32, f32) {
        (self.start.0.min(0.0), self.start.0.max(1.0))
    }
}

pub(crate) struct ProgressiveKnob {
    parameter: Parameter<f32>,
    scale: LogScale,
    value: f32,
    editable: bool,
    read_only: bool,
    hovered: bool,
    active: Option<Active>,
    clicks: ClickCounter,
    travel: Cell<f32>,
    refused: Option<String>,
}

impl ProgressiveKnob {
    pub fn new(parameter: Parameter<f32>, scale: LogScale) -> Self {
        Self {
            parameter,
            scale,
            value: 0.0,
            editable: false,
            read_only: false,
            hovered: false,
            active: None,
            clicks: ClickCounter::new(),
            travel: Cell::new(1.0),
            refused: None,
        }
    }

    fn shown(&self) -> Result<f32, RuntimeError> {
        let snapshot = self.parameter.snapshot().get()?;
        Ok(snapshot.preview.unwrap_or(snapshot.base))
    }

    fn begin(&mut self, cx: &mut EventContext, gesture: Gesture) -> Result<bool, RuntimeError> {
        if !self.editable || self.active.is_some() {
            return Ok(false);
        }
        let snapshot = self.parameter.snapshot().get()?;
        let edit = match self.parameter.begin_edit(cx, snapshot.revision) {
            Ok(edit) => edit,
            Err(error @ RuntimeError::Binding(_)) => {
                self.refused = Some(error.to_string());
                self.clicks.reset();
                cx.invalidate(Invalidation::Paint);
                return Ok(false);
            }
            Err(error) => return Err(error),
        };
        self.refused = None;
        let position = self.scale.position(snapshot.base);
        self.active = Some(Active {
            edit,
            gesture,
            position,
            start: (position, snapshot.base),
        });
        Ok(true)
    }

    /// Previews the value at a position, kept within the gesture's bounds.
    fn reach(&mut self, position: f32) -> Result<(), RuntimeError> {
        if let Some(active) = &mut self.active {
            let (low, high) = active.bounds();
            let position = position.clamp(low, high);
            active.position = position;
            let value = if position == active.start.0 {
                active.start.1
            } else {
                self.scale.value(position)
            };
            active.edit.update(value)?;
        }
        Ok(())
    }

    /// Previews an exact value, such as the default.
    fn reach_value(&mut self, value: f32) -> Result<(), RuntimeError> {
        if let Some(active) = &mut self.active {
            active.position = self.scale.position(value);
            active.edit.update(value)?;
        }
        Ok(())
    }

    fn finish(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        if let Some(active) = self.active.take() {
            let value = self.shown()?;
            if let EditOutcome::Rejected(reason) = active.edit.commit(value)? {
                self.refused = Some(reason.to_string());
            }
        }
        cx.release_pointer();
        cx.invalidate(Invalidation::Paint);
        Ok(())
    }

    fn cancel(&mut self, cx: &mut EventContext) {
        // Dropping the session cancels the edit and restores the value.
        self.active = None;
        cx.release_pointer();
        cx.invalidate(Invalidation::Paint);
    }

    fn move_to(&mut self, cx: &EventContext, y: f32) -> Result<(), RuntimeError> {
        let Some(Active {
            gesture: Gesture::Drag { y: previous, .. },
            position,
            ..
        }) = self.active
        else {
            return Ok(());
        };
        let delta = (previous - y) / cx.view_scale() / self.travel.get();
        if delta != 0.0 {
            let fine = if cx.modifiers().shift { FINE } else { 1.0 };
            self.reach(position + delta * fine)?;
            if let Some(active) = &mut self.active {
                active.gesture = Gesture::Drag { y, moved: true };
            }
            self.clicks.reset();
        }
        Ok(())
    }

    fn default_value(&self) -> Result<f32, RuntimeError> {
        Ok(self.parameter.spec()?.default_value())
    }

    /// The dial, the largest square that fits.
    fn dial(size: Size) -> Result<Rect, pert_ui::GeometryError> {
        let side = size.width().min(size.height());
        Rect::new(
            (size.width() - side) / 2.0,
            (size.height() - side) / 2.0,
            side,
            side,
        )
    }
}

impl Component for ProgressiveKnob {
    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let diameter = cx.metric(MetricRole::KnobDiameter);
        Ok(Size::new(diameter, diameter)?)
    }

    fn arrange(&self, cx: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        self.travel
            .set(cx.measurement().metric(MetricRole::KnobTravel).max(1.0));
        Ok(())
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let snapshot = cx.read_paint(&self.parameter.snapshot())?;
        let spec = self.parameter.spec()?;
        let status = self
            .parameter
            .authority_status()
            .map(|status| cx.read_paint(&status))
            .transpose()?;
        let available = snapshot.available
            && cx.read_paint(&self.parameter.delivery_status())? != DeliveryStatus::Faulted;
        self.read_only = available && !spec.is_editable();
        self.editable = available
            && spec.is_editable()
            && matches!(
                status,
                None | Some(AuthorityStatus::Ready | AuthorityStatus::Resolved { .. })
            );
        if let Some(AuthorityStatus::Resolved {
            outcome: EditOutcome::Rejected(reason),
            ..
        }) = status
        {
            self.refused = Some(reason.to_string());
        }
        if let Some(active) = &self.active
            && let Some(outcome) = active.edit.outcome()?
        {
            if let EditOutcome::Rejected(reason) = outcome {
                self.refused = Some(reason.to_string());
            }
            self.active = None;
            cx.cancel_input();
        }
        self.hovered = cx.hovered();
        self.value = snapshot.preview.unwrap_or(snapshot.base);
        Ok(())
    }

    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let control = Self::dial(p.size())?;
        let active_contrast = self.editable || self.read_only;
        let role = |role| {
            if active_contrast {
                role
            } else {
                ColorRole::Muted
            }
        };
        let [x, y, side, _] = control.values();
        // Face units as in pert-ui's knob lab: 52 units reach the dial's edge.
        let unit = (side * 0.5 - p.metric(MetricRole::FocusWidth)) / 52.0;
        if unit > 0.0 {
            let center = Point::new(x + side * 0.5, y + side * 0.5)?;
            let exact = self.scale.position(self.value);
            let below = self.value < self.scale.value(0.0);
            let above = exact > 1.0;
            let n = exact.clamp(0.0, 1.0);
            let warm = self.scale.warm();
            let at = |position: f32, r: f32| {
                let angle = (START_DEGREES + SWEEP_DEGREES * position).to_radians();
                Point::new(
                    center.x() + r * unit * angle.cos(),
                    center.y() + r * unit * angle.sin(),
                )
            };
            let dot = |p: &mut Painter, point: Point, r: f32, role: ColorRole| {
                let r = r * unit;
                let color = p.color(role);
                p.fill_ellipse(
                    Rect::new(point.x() - r, point.y() - r, 2.0 * r, 2.0 * r)?,
                    color,
                )
            };
            let line = |p: &mut Painter, from: Point, to: Point, width: f32, role: ColorRole| {
                let color = p.color(role);
                p.stroke_polyline(
                    &[from, to],
                    StrokeStyle::new(Length::new((width * unit).max(0.8))?)
                        .with_cap(LineCap::Round),
                    color,
                )
            };
            let tint = |t: f32| {
                role(if t >= warm {
                    ColorRole::Warning
                } else {
                    ColorRole::Primary
                })
            };
            let face = if self.editable && self.hovered {
                ColorRole::SurfaceHover
            } else {
                ColorRole::SurfaceContainer
            };
            // The track widens along the turn; the lit part runs to the value.
            for i in 0..SEGMENTS {
                let from = f32::from(i) / f32::from(SEGMENTS);
                let to = f32::from(i + 1) / f32::from(SEGMENTS);
                let width = 1.5 + 9.0 * to;
                let lit = !below && to <= n + 0.5 / f32::from(SEGMENTS);
                let (width, role) = if lit {
                    (width, tint(from))
                } else {
                    (width * 0.45, ColorRole::Outline)
                };
                line(p, at(from, 43.0)?, at(to, 43.0)?, width, role)?;
            }
            dot(p, center, 35.0, ColorRole::Muted)?;
            dot(p, center, 30.0, face)?;
            let pointer = if below {
                role(ColorRole::Warning)
            } else {
                tint(n)
            };
            line(p, at(n, 6.0)?, at(n, 28.0)?, 7.0, pointer)?;
            // A value off the scale: a dot beyond the end it rests against.
            if below || above {
                let beyond = if above { 1.05 } else { -0.05 };
                dot(p, at(beyond, 44.0)?, 4.0, role(ColorRole::Warning))?;
            }
        }
        if p.focus_within() {
            p.focus_ring(
                control,
                Shape::rounded(Length::new(p.metric(MetricRole::CornerRadius))?),
            )?;
        }
        if self.refused.is_some() {
            p.stroke_shape(
                Rect::from_size(p.size()),
                Shape::rounded(Length::new(p.metric(MetricRole::CornerRadius))?),
                Length::new(p.metric(MetricRole::FocusWidth))?,
                p.color(ColorRole::Error),
            )?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        let mut details = ComponentDetails::default();
        details
            .properties
            .insert("value".into(), InspectValue::Number(self.value.into()));
        details.properties.insert(
            "position".into(),
            InspectValue::Number(self.scale.position(self.value).into()),
        );
        if let Some(reason) = &self.refused {
            details
                .properties
                .insert("edit_error".into(), InspectValue::Text(reason.clone()));
        }
        let name = self
            .parameter
            .spec()
            .map(|spec| spec.name().to_owned())
            .unwrap_or_default();
        details.semantics = Some(
            Semantics::new(SemanticRole::Slider)
                .name(name)
                .value(SemanticValue::Number {
                    value: self.value.into(),
                    minimum: Some(self.scale.low),
                    maximum: Some(self.scale.high),
                })
                .invalid(self.refused.is_some())
                .read_only(self.read_only)
                .disabled(!self.editable && !self.read_only),
        );
        details
    }

    fn focusable(&self) -> bool {
        self.editable || self.read_only
    }

    fn input_reset(&mut self) {
        self.active = None;
        self.clicks.reset();
    }

    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        e: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        let y = e.position().y();
        let dragging = matches!(
            self.active.as_ref().map(|a| a.gesture),
            Some(Gesture::Drag { .. })
        );
        match e.kind() {
            PointerKind::Press(PointerButton::Primary) if self.read_only => {
                cx.request_focus();
            }
            PointerKind::Press(PointerButton::Primary)
                if self.begin(cx, Gesture::Drag { y, moved: false })? =>
            {
                cx.request_focus();
                if self
                    .clicks
                    .press(cx.now(), e.position(), PointerButton::Primary)
                    > 1
                {
                    // A double-click restores the exact default.
                    self.clicks.reset();
                    let default = self.default_value()?;
                    self.reach_value(default)?;
                    self.finish(cx)?;
                } else {
                    cx.capture_pointer()?;
                }
            }
            PointerKind::Move if dragging => self.move_to(cx, y)?,
            PointerKind::Release(PointerButton::Primary) if dragging => {
                if !e.is_outside() {
                    self.move_to(cx, y)?;
                }
                if matches!(
                    self.active.as_ref().map(|a| a.gesture),
                    Some(Gesture::Drag { moved: false, .. })
                ) {
                    // A click without movement records no edit.
                    self.cancel(cx);
                } else {
                    self.finish(cx)?;
                }
            }
            PointerKind::Scroll(delta)
                if cx.focused() && delta.y() != 0.0 && self.active.is_none() =>
            {
                let fine = if cx.modifiers().shift { FINE } else { 1.0 };
                if self.begin(cx, Gesture::Drag { y, moved: false })? {
                    if let Some(from) = self.active.as_ref().map(|a| a.position) {
                        self.reach(from - delta.y().signum() * STEP * fine)?;
                    }
                    self.finish(cx)?;
                }
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        Ok(InputOutcome::Handled)
    }

    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        e: KeyEvent,
        k: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        let key = k.control_key(e);
        if key == KeyCode::Escape && self.active.is_some() {
            self.cancel(cx);
            return Ok(InputOutcome::Handled);
        }
        let held = self.active.as_ref().map(|a| a.gesture) == Some(Gesture::Key(e.code));
        if held && e.transition == KeyTransition::Released {
            self.finish(cx)?;
            return Ok(InputOutcome::Handled);
        }
        let step = STEP * if k.modifiers().shift { FINE } else { 1.0 };
        // Relative to the gesture's position, read once it has begun.
        let target = match key {
            KeyCode::Home => Target::At(0.0),
            KeyCode::End => Target::At(1.0),
            KeyCode::Backspace => Target::Default,
            KeyCode::PageUp => Target::By(10.0 * step),
            KeyCode::PageDown => Target::By(-10.0 * step),
            KeyCode::ArrowUp | KeyCode::ArrowRight => Target::By(step),
            KeyCode::ArrowDown | KeyCode::ArrowLeft => Target::By(-step),
            _ => return Ok(InputOutcome::Ignored),
        };
        let modifiers = k.modifiers();
        let reach = |knob: &mut Self| match target {
            Target::At(position) => knob.reach(position),
            Target::By(delta) => match knob.active.as_ref().map(|a| a.position) {
                Some(from) => knob.reach(from + delta),
                None => Ok(()),
            },
            // Backspace restores the exact default, as on pert-ui's knob.
            Target::Default => {
                let default = knob.default_value()?;
                knob.reach_value(default)
            }
        };
        match e.transition {
            KeyTransition::Pressed
                if !modifiers.control
                    && !modifiers.alt
                    && !modifiers.super_key
                    && self.begin(cx, Gesture::Key(e.code))? =>
            {
                reach(self)?;
            }
            KeyTransition::Repeated if held => reach(self)?,
            _ => return Ok(InputOutcome::Ignored),
        }
        Ok(InputOutcome::Handled)
    }
}

#[derive(Clone, Copy)]
enum Target {
    At(f32),
    By(f32),
    Default,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_decade_takes_an_equal_share_of_the_turn() -> Result<(), String> {
        let scale = LogScale::new(0.01, 1000.0, 20.0).ok_or("scale")?;
        for (value, position) in [(0.01, 0.0), (0.1, 0.2), (1.0, 0.4), (100.0, 0.8)] {
            assert!((scale.position(value) - position).abs() < 1e-6, "{value}");
            assert!((scale.value(position) - value).abs() <= value * 1e-5);
        }
        assert!((scale.value(1.0) - 1000.0).abs() < 1e-2);
        // The warm part begins at 20 Hz, about two thirds of the turn.
        assert!((scale.warm() - 0.660_206).abs() < 1e-5, "{}", scale.warm());
        // Values off the scale keep a place on its extension, so a drag from
        // them continues without a jump; zero rests at the start.
        assert!(scale.position(5000.0) > 1.0);
        assert!(scale.position(0.001) < 0.0);
        assert_eq!(scale.position(0.0), 0.0);
        assert!((scale.value(scale.position(5000.0)) - 5000.0).abs() < 0.1);
        assert!(LogScale::new(0.0, 1.0, 0.5).is_none());
        assert!(LogScale::new(1.0, 1.0, 1.0).is_none());
        assert!(LogScale::new(1.0, 10.0, 20.0).is_none());
        Ok(())
    }

    #[test]
    fn read_only_parameter_stays_focusable_and_refuses_edits()
    -> Result<(), Box<dyn std::error::Error>> {
        use pert_ui::{
            Element, KeyCode, Runtime, Viewport,
            parameter::{ParameterId, ParameterSpec},
            testing::Driver,
        };
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(120.0, 120.0, 1.0)?)?;
        let spec = ParameterSpec::new("Rate", 0.0, f32::MAX, 1.0)?.read_only();
        let (parameter, _host) = ui.parameter(ParameterId::new(1, 1, "rate")?, spec)?;
        let scale = LogScale::new(0.01, 1000.0, 20.0).ok_or("scale")?;
        let root = ui.mount_tree(Element::new("rate", ProgressiveKnob::new(parameter, scale)))?;
        let mut driver = Driver::new(&mut ui);
        driver.settle()?;
        driver.click(&root)?;
        assert_eq!(driver.runtime().focused(), Some(root.clone()));
        let semantics = driver.semantics(&root)?;
        assert!(semantics.read_only);
        assert!(!semantics.disabled);
        driver.key(KeyCode::ArrowUp)?;
        driver.settle()?;
        assert_eq!(
            driver.semantics(&root)?.value,
            Some(SemanticValue::Number {
                value: 1.0,
                minimum: Some(f64::from(0.01_f32)),
                maximum: Some(1000.0),
            })
        );
        Ok(())
    }
}
