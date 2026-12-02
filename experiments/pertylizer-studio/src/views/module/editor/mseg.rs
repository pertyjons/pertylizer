//! A multi-segment envelope: its active segments, sustain point and loop.
use super::{Commit, Fields, Slot, graph};
use pert_ui::GeometryError;
use pert_ui::component::*;
use std::cell::Cell;
use synth_project_v2::authoring::revision::ExpectedRevision;

pub(super) const HELP: &str = "Drag a node to set its segment's level and where it ends; \
the next segment gives up or takes the time. Drag a hollow handle up or down to bend a \
segment. V2 has no MSEG playback yet, so bends are drawn as V1 shaped them.";

#[derive(Clone)]
struct Segment {
    time: Slot<f32>,
    level: Slot<f32>,
    curve: Slot<f32>,
}

/// A segment's time, level and bend, in native units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shape {
    time: f32,
    level: f32,
    curve: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Node(usize),
    Bend(usize),
}

struct Drag {
    target: Target,
    start: Point,
    origin: Vec<Shape>,
    scale: f32,
    current: Vec<Shape>,
    revision: ExpectedRevision,
}

pub(super) struct Mseg {
    segments: Vec<Segment>,
    count: Slot<i64>,
    sustain: Slot<i64>,
    looping: Slot<bool>,
    loop_start: Slot<i64>,
    loop_end: Slot<i64>,
    commit: Commit,
    columns: usize,
    shapes: Vec<Shape>,
    active: usize,
    marks: (Option<usize>, Option<(usize, usize)>),
    /// The longest time each segment's control admits.
    longest: Vec<f32>,
    size: Cell<Size>,
    hovered: Option<Target>,
    drag: Option<Drag>,
}

/// V1's bend over a segment's phase. Zero is straight.
fn bend(curve: f32, t: f32) -> f32 {
    if curve > 0.01 {
        t.powf(1.0 + 4.0 * curve)
    } else if curve < -0.01 {
        1.0 - (1.0 - t).powf(1.0 - 4.0 * curve)
    } else {
        t
    }
}

impl Mseg {
    pub fn new(fields: &Fields<'_>, commit: Commit, columns: usize) -> Option<Self> {
        let segments: Vec<Segment> = (0..16)
            .map_while(|index| {
                Some(Segment {
                    time: fields.number(&format!("segments/{index}/time"))?,
                    level: fields.number(&format!("segments/{index}/level"))?,
                    curve: fields.number(&format!("segments/{index}/curve"))?,
                })
            })
            .collect();
        (!segments.is_empty()).then_some(())?;
        Some(Self {
            count: fields.integer("active_count")?,
            sustain: fields.integer("sustain_segment")?,
            looping: fields.switch("loop_enabled")?,
            loop_start: fields.integer("loop_start")?,
            loop_end: fields.integer("loop_end")?,
            shapes: vec![Shape::default(); segments.len()],
            segments,
            commit,
            columns,
            active: 1,
            marks: (None, None),
            longest: Vec::new(),
            size: Cell::new(Size::ZERO),
            hovered: None,
            drag: None,
        })
    }

    fn shown(&self) -> &[Shape] {
        self.drag
            .as_ref()
            .map_or(&self.shapes, |drag| &drag.current)
    }

    fn scale(&self, shapes: &[Shape], plot: Rect) -> f32 {
        if let Some(drag) = &self.drag {
            return drag.scale;
        }
        let total: f32 = shapes.iter().take(self.active).map(|s| s.time).sum();
        plot.width() / total.max(0.001)
    }

    /// Where each active segment ends, after a start at level zero.
    fn nodes(&self, shapes: &[Shape]) -> Result<Vec<Point>, GeometryError> {
        let plot = graph::area(self.size.get())?;
        let scale = self.scale(shapes, plot);
        let bottom = plot.y() + plot.height();
        let mut x = plot.x();
        let mut nodes = vec![Point::new(x, bottom)?];
        for shape in shapes.iter().take(self.active) {
            x += shape.time * scale;
            nodes.push(Point::new(
                x,
                bottom - shape.level.clamp(0.0, 1.0) * plot.height(),
            )?);
        }
        Ok(nodes)
    }

    /// The point halfway through each segment's phase, on its curve.
    fn bends(&self, shapes: &[Shape], nodes: &[Point]) -> Result<Vec<Point>, GeometryError> {
        nodes
            .windows(2)
            .zip(shapes)
            .map(|(pair, shape)| {
                let (from, to) = (pair[0], pair[1]);
                Point::new(
                    (from.x() + to.x()) / 2.0,
                    from.y() + (to.y() - from.y()) * bend(shape.curve, 0.5),
                )
            })
            .collect()
    }

    fn hit(&self, at: Point) -> Result<Option<Target>, GeometryError> {
        let shapes = self.shown();
        let nodes = self.nodes(shapes)?;
        if let Some(index) = graph::nearest(&nodes[1..], at) {
            return Ok(Some(Target::Node(index)));
        }
        Ok(graph::nearest(&self.bends(shapes, &nodes)?, at).map(Target::Bend))
    }

    fn dragged(&self, drag: &Drag, at: Point) -> Result<Vec<Shape>, GeometryError> {
        let plot = graph::area(self.size.get())?;
        let mut shapes = drag.origin.clone();
        match drag.target {
            Target::Node(index) => {
                let moved = (at.x() - drag.start.x()) / drag.scale;
                let longest = |slot: usize| self.longest.get(slot).copied().unwrap_or(f32::MAX);
                let own = drag.origin[index].time;
                // The next active segment gives up the time, so later nodes stay.
                let next = (index + 1 < self.active).then(|| drag.origin[index + 1].time);
                let (mut lowest, mut highest) = (-own, longest(index) - own);
                if let Some(next) = next {
                    lowest = lowest.max(next - longest(index + 1));
                    highest = highest.min(next);
                }
                // Holding still keeps both times as authored.
                let moved = moved.clamp(lowest.min(0.0), highest.max(0.0));
                shapes[index].time = own + moved;
                if let Some(next) = next {
                    shapes[index + 1].time = next - moved;
                }
                // Relative to the press, so a grab beside a node does not jump it.
                shapes[index].level = (drag.origin[index].level
                    + (drag.start.y() - at.y()) / plot.height())
                .clamp(0.0, 1.0);
            }
            Target::Bend(index) => {
                let previous = index.checked_sub(1).map_or(0.0, |i| drag.origin[i].level);
                let rising = drag.origin[index].level >= previous;
                let up = (drag.start.y() - at.y()) / plot.height() * 2.0;
                let curve = drag.origin[index].curve + if rising { -up } else { up };
                shapes[index].curve = curve.clamp(-1.0, 1.0);
            }
        }
        Ok(shapes)
    }

    fn finish(&mut self) -> Result<(), RuntimeError> {
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        let mut fields = Vec::new();
        for ((segment, before), after) in self.segments.iter().zip(&drag.origin).zip(&drag.current)
        {
            for (slot, old, new) in [
                (&segment.time, before.time, after.time),
                (&segment.level, before.level, after.level),
                (&segment.curve, before.curve, after.curve),
            ] {
                if old != new {
                    fields.push(slot.write(&new)?);
                }
            }
        }
        self.commit.send(fields, drag.revision)
    }
}

impl Component for Mseg {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        for (shape, segment) in self.shapes.iter_mut().zip(&self.segments) {
            *shape = Shape {
                time: segment.time.read(cx)?,
                level: segment.level.read(cx)?,
                curve: segment.curve.read(cx)?,
            };
        }
        let slot = |value: i64| usize::try_from(value).ok();
        self.active = slot(self.count.read(cx)?)
            .unwrap_or(1)
            .clamp(1, self.segments.len());
        let sustain = slot(self.sustain.read(cx)?).filter(|s| *s < self.active);
        let looped = if self.looping.read(cx)? {
            slot(self.loop_start.read(cx)?)
                .zip(slot(self.loop_end.read(cx)?))
                // A loop with an inactive end does not run; draw none rather
                // than a different loop.
                .filter(|(start, end)| start <= end && *end < self.active)
        } else {
            None
        };
        self.marks = (sustain, looped);
        self.longest = self
            .segments
            .iter()
            .map(|segment| {
                segment
                    .time
                    .bound
                    .parameter
                    .spec()
                    .map(|spec| spec.maximum())
            })
            .collect::<Result<_, _>>()?;
        Ok(())
    }

    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let width = super::width(cx, self.columns);
        Ok(Size::new(width, (width * 0.42).clamp(120.0, 190.0))?)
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
                let Some(target) = self.hit(at)? else {
                    return Ok(InputOutcome::Ignored);
                };
                let plot = graph::area(self.size.get())?;
                cx.capture_pointer()?;
                self.drag = Some(Drag {
                    target,
                    start: at,
                    origin: self.shapes.clone(),
                    scale: self.scale(&self.shapes, plot),
                    current: self.shapes.clone(),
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
                    let hovered = self.hit(at)?;
                    if hovered == self.hovered {
                        return Ok(InputOutcome::Ignored);
                    }
                    self.hovered = hovered;
                }
            }
            PointerKind::Release(PointerButton::Primary) if self.drag.is_some() => self.finish()?,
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
        let plot = graph::area(size)?;
        let shapes = self.shown();
        let nodes = self.nodes(shapes)?;
        let accent = painter.color(ColorRole::Primary);
        let (sustain, looped) = self.marks;
        if let Some((start, end)) = looped
            && let (Some(from), Some(to)) = (nodes.get(start), nodes.get(end + 1))
        {
            painter.fill_rect(
                Rect::new(
                    from.x(),
                    plot.y(),
                    (to.x() - from.x()).max(1.0),
                    plot.height(),
                )?,
                accent.with_alpha(0.08)?,
            );
            graph::caption(
                painter,
                "Loop",
                Point::new(from.x() + 3.0, plot.y())?,
                ColorRole::Muted,
            )?;
        }
        let mut line = vec![nodes[0]];
        for (pair, shape) in nodes.windows(2).zip(shapes) {
            let (from, to) = (pair[0], pair[1]);
            for step in 1..=16 {
                let t = step as f32 / 16.0;
                line.push(Point::new(
                    from.x() + (to.x() - from.x()) * t,
                    from.y() + (to.y() - from.y()) * bend(shape.curve, t),
                )?);
            }
        }
        graph::curve(painter, &line, plot.y() + plot.height(), accent)?;
        if let Some(node) = sustain.and_then(|index| nodes.get(index + 1)) {
            painter.fill_rect(
                Rect::new(node.x() - 0.75, plot.y(), 1.5, plot.height())?,
                painter.color(ColorRole::Warning),
            );
            graph::caption(
                painter,
                "S",
                Point::new(node.x() - 12.0, plot.y())?,
                ColorRole::Warning,
            )?;
        }
        let active = self.drag.as_ref().map(|drag| drag.target).or(self.hovered);
        let dragging = self.drag.as_ref().map(|drag| drag.target);
        let outline = StrokeStyle::new(Length::new(1.5)?);
        for (index, center) in self.bends(shapes, &nodes)?.into_iter().enumerate() {
            let radius = if active == Some(Target::Bend(index)) {
                5.0
            } else {
                3.5
            };
            painter.stroke_path(
                &pert_ui::Path::circle(center, Length::new(radius)?).map_err(DrawError::from)?,
                outline,
                accent.with_alpha(0.8)?,
            )?;
        }
        for (index, center) in nodes.iter().skip(1).enumerate() {
            let target = Some(Target::Node(index));
            graph::handle(
                painter,
                *center,
                accent,
                active == target,
                dragging == target,
            )?;
        }
        let total: f32 = shapes.iter().take(self.active).map(|s| s.time).sum();
        graph::caption(
            painter,
            &graph::seconds(total),
            Point::new(size.width(), 0.0)?,
            ColorRole::Muted,
        )?;
        let text = match active {
            Some(Target::Node(index)) => shapes.get(index).map(|shape| {
                format!(
                    "Segment {} · {} · {:.0}%",
                    index + 1,
                    graph::seconds(shape.time),
                    shape.level * 100.0
                )
            }),
            Some(Target::Bend(index)) => shapes
                .get(index)
                .map(|shape| format!("Segment {} curve {:+.0}%", index + 1, shape.curve * 100.0)),
            None => None,
        };
        if let Some(text) = text {
            graph::caption(painter, &text, Point::new(4.0, 0.0)?, ColorRole::OnSurface)?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        let shapes = self.shown();
        let describe = |shape: &Shape| format!("{}/{}/{}", shape.time, shape.level, shape.curve);
        let segments: Vec<String> = shapes.iter().take(self.active).map(describe).collect();
        super::details(
            "Multi-segment envelope",
            HELP,
            None,
            &[
                ("segments", segments.join(" ")),
                (
                    "loop",
                    self.marks
                        .1
                        .map(|(start, end)| format!("{start}-{end}"))
                        .unwrap_or_default(),
                ),
                (
                    "nodes",
                    self.nodes(shapes)
                        .map(|nodes| super::points(&nodes[1..]))
                        .unwrap_or_default(),
                ),
                (
                    "bends",
                    self.nodes(shapes)
                        .and_then(|nodes| self.bends(shapes, &nodes))
                        .map(|bends| super::points(&bends))
                        .unwrap_or_default(),
                ),
            ],
        )
    }
}
