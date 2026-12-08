//! An ADSR envelope drawn as V2 plays it, with its four stages as handles.
use super::native::{Native, Typed, differs};
use super::{Commit, Fields, graph};
use pert_ui::GeometryError;
use pert_ui::component::*;
use std::cell::Cell;
use synth_core_v2::Seconds;
use synth_project_v2::authoring::revision::ExpectedRevision;
use synth_project_v2::native::{AuthoredSeconds, CurveShape};
use synth_project_v2::sampling::UnitValue;

pub(super) const HELP: &str = "Drag A and R for their times, D for decay time and sustain level, \
and S for the sustain level. V2 plays straight stages; a stage drawn in the warning colour \
has a curve the renderer refuses.";

/// The share of the width the sustain plateau takes, whatever the times.
const PLATEAU: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Handle {
    Attack,
    Decay,
    Sustain,
    Release,
}

const HANDLES: [Handle; 4] = [
    Handle::Attack,
    Handle::Decay,
    Handle::Sustain,
    Handle::Release,
];

/// Attack, decay, sustain and release, as the document holds them.
#[derive(Clone, Copy, Debug)]
struct Stages {
    attack: AuthoredSeconds,
    decay: AuthoredSeconds,
    sustain: UnitValue,
    release: AuthoredSeconds,
}

impl Stages {
    /// Attack, decay and release together: every timed stage.
    fn timed(self) -> f32 {
        self.attack.control() + self.decay.control() + self.release.control()
    }
}

struct Drag {
    handle: Handle,
    start: Point,
    origin: Stages,
    /// Pixels per second when the drag began. Holding it keeps the handle
    /// under the pointer while the other stages would rescale.
    scale: f32,
    current: Stages,
    revision: ExpectedRevision,
}

pub(super) struct Envelope {
    attack: Typed<AuthoredSeconds>,
    decay: Typed<AuthoredSeconds>,
    sustain: Typed<UnitValue>,
    release: Typed<AuthoredSeconds>,
    curves: [Typed<CurveShape>; 3],
    commit: Commit,
    columns: usize,
    /// None until the first update has read the fields.
    stages: Option<Stages>,
    /// Whether attack, decay and release are bent.
    bent: [bool; 3],
    /// The longest time each timed stage's dial admits.
    longest: [Option<AuthoredSeconds>; 3],
    size: Cell<Size>,
    hovered: Option<Handle>,
    drag: Option<Drag>,
}

impl Envelope {
    pub fn new(fields: &Fields<'_>, commit: Commit, columns: usize) -> Option<Self> {
        Some(Self {
            attack: fields.typed("attack")?,
            decay: fields.typed("decay")?,
            sustain: fields.typed("sustain")?,
            release: fields.typed("release")?,
            curves: [
                fields.typed("attack_curve")?,
                fields.typed("decay_curve")?,
                fields.typed("release_curve")?,
            ],
            commit,
            columns,
            stages: None,
            bent: [false; 3],
            longest: [None; 3],
            size: Cell::new(Size::ZERO),
            hovered: None,
            drag: None,
        })
    }

    fn shown(&self) -> Option<Stages> {
        self.drag.as_ref().map(|drag| drag.current).or(self.stages)
    }

    fn scale(&self, stages: Stages, plot: Rect) -> f32 {
        if let Some(drag) = &self.drag {
            return drag.scale;
        }
        plot.width() * (1.0 - PLATEAU) / stages.timed().max(0.001)
    }

    /// The start, the peak, the end of decay, the end of sustain and the end
    /// of release.
    fn points(&self, stages: Stages) -> Result<[Point; 5], GeometryError> {
        let plot = graph::area(self.size.get())?;
        let scale = self.scale(stages, plot);
        let bottom = plot.y() + plot.height();
        let level = bottom - stages.sustain.control() * plot.height();
        let peak = plot.x() + stages.attack.control() * scale;
        let decayed = peak + stages.decay.control() * scale;
        let held = decayed + plot.width() * PLATEAU;
        Ok([
            Point::new(plot.x(), bottom)?,
            Point::new(peak, plot.y())?,
            Point::new(decayed, level)?,
            Point::new(held, level)?,
            Point::new(held + stages.release.control() * scale, bottom)?,
        ])
    }

    /// Where each handle sits. Sustain sits in the middle of its plateau.
    fn handles(&self, stages: Stages) -> Result<[Point; 4], GeometryError> {
        let [_, peak, decayed, held, end] = self.points(stages)?;
        Ok([
            peak,
            decayed,
            Point::new((decayed.x() + held.x()) / 2.0, held.y())?,
            end,
        ])
    }

    fn dragged(&self, drag: &Drag, at: Point) -> Result<Stages, RuntimeError> {
        let plot = graph::area(self.size.get())?;
        let seconds = (at.x() - drag.start.x()) / drag.scale;
        // Relative to the press, so a grab beside a handle does not jump it.
        let level = || {
            let raw = drag.origin.sustain.control() + (drag.start.y() - at.y()) / plot.height();
            self.sustain.value(raw.clamp(0.0, 1.0))
        };
        // A time stays inside its own dial's range.
        let time = |field: &Typed<AuthoredSeconds>, stage: usize, origin: AuthoredSeconds| {
            let longest = self.longest[stage].map_or(f32::MAX, Native::control);
            field.value((origin.control() + seconds).clamp(0.0, longest.max(origin.control())))
        };
        let mut stages = drag.origin;
        match drag.handle {
            Handle::Attack => stages.attack = time(&self.attack, 0, drag.origin.attack)?,
            Handle::Decay => {
                stages.decay = time(&self.decay, 1, drag.origin.decay)?;
                stages.sustain = level()?;
            }
            Handle::Sustain => stages.sustain = level()?,
            Handle::Release => stages.release = time(&self.release, 2, drag.origin.release)?,
        }
        Ok(stages)
    }

    fn finish(&mut self) -> Result<(), RuntimeError> {
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        let (before, after) = (drag.origin, drag.current);
        let mut fields = Vec::new();
        for (field, before, after) in [
            (&self.attack, before.attack, after.attack),
            (&self.decay, before.decay, after.decay),
            (&self.release, before.release, after.release),
        ] {
            if differs(before, after) {
                fields.push(field.write(after)?);
            }
        }
        if differs(before.sustain, after.sustain) {
            fields.push(self.sustain.write(after.sustain)?);
        }
        self.commit.send(fields, drag.revision)
    }
}

impl Component for Envelope {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.stages = Some(Stages {
            attack: self.attack.read(cx)?,
            decay: self.decay.read(cx)?,
            sustain: self.sustain.read(cx)?,
            release: self.release.read(cx)?,
        });
        for (bent, curve) in self.bent.iter_mut().zip(&self.curves) {
            *bent = curve.read(cx)?.control() != 0.0;
        }
        for (longest, field) in
            self.longest
                .iter_mut()
                .zip([&self.attack, &self.decay, &self.release])
        {
            *longest = Some(field.maximum()?);
        }
        Ok(())
    }

    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let width = super::width(cx, self.columns);
        Ok(Size::new(width, (width * 0.4).clamp(96.0, 150.0))?)
    }

    fn arrange(&self, _: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        self.size.set(size);
        Ok(())
    }

    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.kind() == PointerKind::Leave {
            // A drag draws its own handle; the hover must not return after it.
            if self.hovered.take().is_some() {
                cx.invalidate(Invalidation::Paint);
            }
            return Ok(InputOutcome::Ignored);
        }
        let Some(at) = cx.to_local(event.position()) else {
            return Ok(InputOutcome::Ignored);
        };
        match event.kind() {
            PointerKind::Press(PointerButton::Primary) => {
                let Some(stages) = self.stages else {
                    return Ok(InputOutcome::Ignored);
                };
                let Some(index) = graph::nearest(&self.handles(stages)?, at) else {
                    return Ok(InputOutcome::Ignored);
                };
                let plot = graph::area(self.size.get())?;
                cx.capture_pointer()?;
                self.drag = Some(Drag {
                    handle: HANDLES[index],
                    start: at,
                    origin: stages,
                    scale: self.scale(stages, plot),
                    current: stages,
                    revision: self.commit.revision(),
                });
            }
            PointerKind::Move => {
                if let Some(drag) = &self.drag {
                    let current = self.dragged(drag, at)?;
                    if let Some(drag) = &mut self.drag {
                        drag.current = current;
                    }
                } else if let Some(stages) = self.stages {
                    let hovered =
                        graph::nearest(&self.handles(stages)?, at).map(|index| HANDLES[index]);
                    if hovered == self.hovered {
                        return Ok(InputOutcome::Ignored);
                    }
                    self.hovered = hovered;
                }
            }
            PointerKind::Release(PointerButton::Primary) if self.drag.is_some() => {
                self.finish()?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }

    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.drag = None;
        cx.invalidate(Invalidation::Paint);
    }

    fn paint(&self, painter: &mut Painter) -> Result<(), DrawError> {
        let size = painter.size();
        graph::frame(painter, size)?;
        let Some(stages) = self.shown() else {
            return Ok(());
        };
        let points = self.points(stages)?;
        let plot = graph::area(size)?;
        let baseline = plot.y() + plot.height();
        let accent = painter.color(ColorRole::Primary);
        let warning = painter.color(ColorRole::Warning);
        graph::curve(painter, &points, baseline, accent)?;
        // A bent stage does not play: the renderer refuses any curve but zero.
        for (segment, bent) in [(0, self.bent[0]), (1, self.bent[1]), (3, self.bent[2])] {
            if bent {
                painter.stroke_polyline(
                    &[points[segment], points[segment + 1]],
                    StrokeStyle::new(Length::new(3.0)?),
                    warning,
                )?;
            }
        }
        let dragged = self.drag.as_ref().map(|drag| drag.handle);
        for (handle, center) in HANDLES.iter().zip(self.handles(stages)?) {
            let active = dragged.or(self.hovered) == Some(*handle);
            graph::handle(painter, center, accent, active, dragged == Some(*handle))?;
        }
        graph::caption(
            painter,
            &format!(
                "A+D+R {}",
                Seconds::new(stages.timed())
                    .map_or_else(|_| format!("{} s", stages.timed()), graph::seconds)
            ),
            Point::new(size.width(), 2.0)?,
            ColorRole::Muted,
        )?;
        if let Some(handle) = dragged.or(self.hovered) {
            let text = match handle {
                Handle::Attack => format!("Attack {}", graph::seconds(stages.attack.as_seconds())),
                Handle::Decay => format!(
                    "Decay {} · Sustain {:.0}%",
                    graph::seconds(stages.decay.as_seconds()),
                    stages.sustain.control() * 100.0
                ),
                Handle::Sustain => format!("Sustain {:.0}%", stages.sustain.control() * 100.0),
                Handle::Release => {
                    format!("Release {}", graph::seconds(stages.release.as_seconds()))
                }
            };
            graph::caption(painter, &text, Point::new(4.0, 2.0)?, ColorRole::OnSurface)?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        let stages = self.shown();
        let shown = |value: Option<f32>| value.map(|v| v.to_string()).unwrap_or_default();
        super::details(
            "Envelope",
            HELP,
            None,
            &[
                ("attack", shown(stages.map(|s| s.attack.control()))),
                ("decay", shown(stages.map(|s| s.decay.control()))),
                ("sustain", shown(stages.map(|s| s.sustain.control()))),
                ("release", shown(stages.map(|s| s.release.control()))),
                (
                    "hovered",
                    self.hovered
                        .map(|handle| format!("{handle:?}"))
                        .unwrap_or_default(),
                ),
                (
                    "handles",
                    stages
                        .and_then(|stages| self.handles(stages).ok())
                        .map(|handles| super::points(&handles))
                        .unwrap_or_default(),
                ),
            ],
        )
    }
}
