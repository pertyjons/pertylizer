//! A mixer's input levels and master as a row of faders.
use super::{Commit, Fields, Slot};
use pert_ui::component::*;
use pert_ui::parameter::NormalizedValue;
use std::cell::Cell;
use synth_project_v2::authoring::revision::ExpectedRevision;

pub(super) const HELP: &str = "Drag a fader up or down. The mark is unity gain and the line \
below it silence; an input below the line is inverted.";

/// The travel of a fader, between its readout and its label.
const TRACK: f32 = 120.0;
const TOP: f32 = 20.0;
const THUMB: [f32; 2] = [22.0, 8.0];
/// The narrowest a fader's column may be, so readouts stay apart.
const COLUMN: f32 = 44.0;

struct Fader {
    slot: Slot<f32>,
    label: String,
    value: f32,
}

struct Drag {
    index: usize,
    start: f32,
    origin: NormalizedValue,
    /// The value at the press; a release that has not left it writes nothing.
    before: f32,
    current: f32,
    revision: ExpectedRevision,
}

pub(super) struct Faders {
    faders: Vec<Fader>,
    commit: Commit,
    columns: usize,
    size: Cell<Size>,
    hovered: Option<usize>,
    drag: Option<Drag>,
}

impl Faders {
    pub fn new(fields: &Fields<'_>, commit: Commit, columns: usize) -> Option<Self> {
        let mut faders: Vec<Fader> = (0..8)
            .map_while(|index| {
                Some(Fader {
                    slot: fields.number(&format!("input_levels/{index}"))?,
                    label: (index + 1).to_string(),
                    value: 0.0,
                })
            })
            .collect();
        faders.push(Fader {
            slot: fields.number("master")?,
            label: "Master".into(),
            value: 0.0,
        });
        (faders.len() > 1).then_some(Self {
            faders,
            commit,
            columns,
            size: Cell::new(Size::ZERO),
            hovered: None,
            drag: None,
        })
    }

    fn column(&self) -> f32 {
        self.size.get().width() / self.faders.len() as f32
    }

    fn index_at(&self, at: Point) -> Option<usize> {
        if at.x() < 0.0 || at.y() < 0.0 || at.y() > TOP + TRACK + 30.0 {
            return None;
        }
        let column = self.column();
        (0..self.faders.len()).find(|index| at.x() < column * (*index as f32 + 1.0))
    }

    fn shown(&self, index: usize) -> f32 {
        match &self.drag {
            Some(drag) if drag.index == index => drag.current,
            _ => self.faders.get(index).map_or(0.0, |fader| fader.value),
        }
    }

    /// Where a value sits on the track, from the top of the frame.
    fn height(&self, index: usize, value: f32) -> Result<f32, RuntimeError> {
        let spec = self.faders[index].slot.bound.parameter.spec()?;
        let position = spec.normalize(&value).map_or(0.5, |p| p.get());
        Ok(TOP + TRACK * (1.0 - position))
    }
}

impl Component for Faders {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        for fader in &mut self.faders {
            fader.value = fader.slot.read(cx)?;
        }
        Ok(())
    }

    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let least = COLUMN * self.faders.len() as f32;
        Ok(Size::new(
            super::width(cx, self.columns).max(least),
            TOP + TRACK + 34.0,
        )?)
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
                let Some(index) = self.index_at(at) else {
                    return Ok(InputOutcome::Ignored);
                };
                let value = self.faders[index].value;
                let spec = self.faders[index].slot.bound.parameter.spec()?;
                cx.capture_pointer()?;
                self.drag = Some(Drag {
                    index,
                    start: at.y(),
                    origin: spec.normalize(&value).unwrap_or(NormalizedValue::MIN),
                    before: value,
                    current: value,
                    revision: self.commit.revision(),
                });
            }
            PointerKind::Move => {
                if let Some(drag) = &self.drag {
                    let spec = self.faders[drag.index].slot.bound.parameter.spec()?;
                    let position = drag.origin.get() + (drag.start - at.y()) / TRACK;
                    let position =
                        NormalizedValue::try_from(position.clamp(0.0, 1.0)).unwrap_or(drag.origin);
                    let current = spec.denormalize(position);
                    if let Some(drag) = &mut self.drag {
                        drag.current = current;
                    }
                } else {
                    let hovered = self.index_at(at);
                    if hovered == self.hovered {
                        return Ok(InputOutcome::Ignored);
                    }
                    self.hovered = hovered;
                }
            }
            PointerKind::Release(PointerButton::Primary) => {
                let Some(drag) = self.drag.take() else {
                    return Ok(InputOutcome::Ignored);
                };
                let fader = &self.faders[drag.index];
                if drag.current != drag.before {
                    self.commit
                        .send(vec![fader.slot.write(&drag.current)?], drag.revision)?;
                }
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
        let column = self.column();
        let outline = painter.color(ColorRole::Outline);
        let accent = painter.color(ColorRole::Primary);
        let inverted = painter.color(ColorRole::Secondary);
        let muted = painter.color(ColorRole::Muted);
        for index in 0..self.faders.len() {
            let center = column * (index as f32 + 0.5);
            let value = self.shown(index);
            let height = |value: f32| self.height(index, value).map_err(DrawError::from);
            // The track, silence and unity.
            painter.fill_rect(Rect::new(center - 1.5, TOP, 3.0, TRACK)?, outline);
            let zero = height(0.0)?;
            let unity = height(1.0)?;
            painter.fill_rect(Rect::new(center - 9.0, zero, 18.0, 1.0)?, muted);
            painter.fill_rect(Rect::new(center - 6.0, unity, 12.0, 2.0)?, muted);
            let level = height(value)?;
            let (from, to) = (level.min(zero), level.max(zero));
            painter.fill_rect(
                Rect::new(center - 1.5, from, 3.0, (to - from).max(0.0))?,
                if value < 0.0 { inverted } else { accent },
            );
            let active = self.drag.as_ref().map(|drag| drag.index).or(self.hovered) == Some(index);
            painter.draw_shape(
                Rect::new(
                    center - THUMB[0] / 2.0,
                    level - THUMB[1] / 2.0,
                    THUMB[0],
                    THUMB[1],
                )?,
                Shape::rounded(Length::new(2.0)?),
                ShapeStyle::fill(if active {
                    accent
                } else {
                    painter.color(ColorRole::OnSurface)
                }),
            )?;
            let fader = &self.faders[index];
            let label = painter.text(&fader.label, Some(column), pert_ui::TextStyle::Caption)?;
            label.paint(
                painter,
                Point::new(center - label.size().width() / 2.0, TOP + TRACK + 6.0)?,
                painter.color(ColorRole::OnSurface),
            )?;
            let readout = painter.text(
                &format!("{:.0}", value * 100.0),
                Some(column),
                pert_ui::TextStyle::Caption,
            )?;
            readout.paint(
                painter,
                Point::new(center - readout.size().width() / 2.0, 0.0)?,
                if active { accent } else { muted },
            )?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        let values: Vec<(String, String)> = self
            .faders
            .iter()
            .enumerate()
            .map(|(index, fader)| (fader.label.to_lowercase(), self.shown(index).to_string()))
            .collect();
        let pairs: Vec<(&str, String)> = values
            .iter()
            .map(|(k, v)| (k.as_str(), v.clone()))
            .collect();
        let thumbs: Vec<Point> = (0..self.faders.len())
            .filter_map(|index| {
                let y = self.height(index, self.shown(index)).ok()?;
                Point::new(self.column() * (index as f32 + 0.5), y).ok()
            })
            .collect();
        let mut pairs = pairs;
        pairs.push(("thumbs", super::points(&thumbs)));
        super::details("Levels", HELP, None, &pairs)
    }
}
