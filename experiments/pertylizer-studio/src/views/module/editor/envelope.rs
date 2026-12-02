//! An ADSR envelope drawn as V2 plays it, with its four stages as handles.
use super::{Commit, Fields, Slot, graph};
use pert_ui::GeometryError;
use pert_ui::component::*;
use std::cell::Cell;
use synth_project_v2::authoring::revision::ExpectedRevision;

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

/// Attack, decay, sustain and release, in native units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stages {
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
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
    attack: Slot<f32>,
    decay: Slot<f32>,
    sustain: Slot<f32>,
    release: Slot<f32>,
    curves: [Slot<f32>; 3],
    commit: Commit,
    columns: usize,
    stages: Stages,
    /// Whether attack, decay and release are bent.
    bent: [bool; 3],
    /// The longest time each field's control admits.
    longest: f32,
    size: Cell<Size>,
    hovered: Option<Handle>,
    drag: Option<Drag>,
}

impl Envelope {
    pub fn new(fields: &Fields<'_>, commit: Commit, columns: usize) -> Option<Self> {
        Some(Self {
            attack: fields.number("attack")?,
            decay: fields.number("decay")?,
            sustain: fields.number("sustain")?,
            release: fields.number("release")?,
            curves: [
                fields.number("attack_curve")?,
                fields.number("decay_curve")?,
                fields.number("release_curve")?,
            ],
            commit,
            columns,
            stages: Stages::default(),
            bent: [false; 3],
            longest: 10.0,
            size: Cell::new(Size::ZERO),
            hovered: None,
            drag: None,
        })
    }

    fn shown(&self) -> Stages {
        self.drag.as_ref().map_or(self.stages, |drag| drag.current)
    }

    fn scale(&self, stages: Stages, plot: Rect) -> f32 {
        if let Some(drag) = &self.drag {
            return drag.scale;
        }
        let total = stages.attack + stages.decay + stages.release;
        plot.width() * (1.0 - PLATEAU) / total.max(0.001)
    }

    /// The start, the peak, the end of decay, the end of sustain and the end
    /// of release.
    fn points(&self, stages: Stages) -> Result<[Point; 5], GeometryError> {
        let plot = graph::area(self.size.get())?;
        let scale = self.scale(stages, plot);
        let bottom = plot.y() + plot.height();
        let level = bottom - stages.sustain.clamp(0.0, 1.0) * plot.height();
        let peak = plot.x() + stages.attack * scale;
        let decayed = peak + stages.decay * scale;
        let held = decayed + plot.width() * PLATEAU;
        Ok([
            Point::new(plot.x(), bottom)?,
            Point::new(peak, plot.y())?,
            Point::new(decayed, level)?,
            Point::new(held, level)?,
            Point::new(held + stages.release * scale, bottom)?,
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

    fn dragged(&self, drag: &Drag, at: Point) -> Result<Stages, GeometryError> {
        let plot = graph::area(self.size.get())?;
        let seconds = (at.x() - drag.start.x()) / drag.scale;
        // Relative to the press, so a grab beside a handle does not jump it.
        let level =
            (drag.origin.sustain + (drag.start.y() - at.y()) / plot.height()).clamp(0.0, 1.0);
        let time = |origin: f32| (origin + seconds).clamp(0.0, self.longest);
        let mut stages = drag.origin;
        match drag.handle {
            Handle::Attack => stages.attack = time(drag.origin.attack),
            Handle::Decay => {
                stages.decay = time(drag.origin.decay);
                stages.sustain = level;
            }
            Handle::Sustain => stages.sustain = level,
            Handle::Release => stages.release = time(drag.origin.release),
        }
        Ok(stages)
    }

    fn finish(&mut self) -> Result<(), RuntimeError> {
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        let mut fields = Vec::new();
        for (slot, before, after) in [
            (&self.attack, drag.origin.attack, drag.current.attack),
            (&self.decay, drag.origin.decay, drag.current.decay),
            (&self.sustain, drag.origin.sustain, drag.current.sustain),
            (&self.release, drag.origin.release, drag.current.release),
        ] {
            if before != after {
                fields.push(slot.write(&after)?);
            }
        }
        self.commit.send(fields, drag.revision)
    }
}

impl Component for Envelope {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.stages = Stages {
            attack: self.attack.read(cx)?,
            decay: self.decay.read(cx)?,
            sustain: self.sustain.read(cx)?,
            release: self.release.read(cx)?,
        };
        for (bent, slot) in self.bent.iter_mut().zip(&self.curves) {
            *bent = slot.read(cx)? != 0.0;
        }
        self.longest = [&self.attack, &self.decay, &self.release]
            .into_iter()
            .map(|slot| slot.bound.parameter.spec().map(|spec| spec.maximum()))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .fold(0.0, f32::max);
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
                let stages = self.stages;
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
                } else {
                    let hovered =
                        graph::nearest(&self.handles(self.stages)?, at).map(|index| HANDLES[index]);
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
        let stages = self.shown();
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
        let total = stages.attack + stages.decay + stages.release;
        graph::caption(
            painter,
            &format!("A+D+R {}", graph::seconds(total)),
            Point::new(size.width(), 2.0)?,
            ColorRole::Muted,
        )?;
        if let Some(handle) = dragged.or(self.hovered) {
            let text = match handle {
                Handle::Attack => format!("Attack {}", graph::seconds(stages.attack)),
                Handle::Decay => format!(
                    "Decay {} · Sustain {:.0}%",
                    graph::seconds(stages.decay),
                    stages.sustain * 100.0
                ),
                Handle::Sustain => format!("Sustain {:.0}%", stages.sustain * 100.0),
                Handle::Release => format!("Release {}", graph::seconds(stages.release)),
            };
            graph::caption(painter, &text, Point::new(4.0, 2.0)?, ColorRole::OnSurface)?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        let stages = self.shown();
        super::details(
            "Envelope",
            HELP,
            None,
            &[
                ("attack", stages.attack.to_string()),
                ("decay", stages.decay.to_string()),
                ("sustain", stages.sustain.to_string()),
                ("release", stages.release.to_string()),
                (
                    "hovered",
                    self.hovered
                        .map(|handle| format!("{handle:?}"))
                        .unwrap_or_default(),
                ),
                (
                    "handles",
                    self.handles(stages)
                        .map(|handles| super::points(&handles))
                        .unwrap_or_default(),
                ),
            ],
        )
    }
}
