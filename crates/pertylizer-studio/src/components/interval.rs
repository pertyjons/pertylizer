//! Window onto a bounded sheet. Only the editor knows what a column or row means.
//! Keep origins local to the sheet so long song positions never pass through f32.
mod overview;
pub(crate) use overview::{HEADER, MAP_HEIGHT, Span};
use pert_ui::{AxisMapping, GeometryError, TextStyle, component::*};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    scale: f64,
    first: f64,
    down: f32,
}

impl View {
    const FIT: Self = Self {
        scale: 1.,
        first: 0.,
        down: 0.,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geometry {
    pub body: Rect,
    axis: AxisMapping,
    window: u32,
    columns: u32,
    rows: u32,
    pub height: f32,
    view: View,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zone {
    Start,
    Body,
    End,
}

impl Geometry {
    pub fn zone(self, at: Point, start: f64, end: f64) -> Zone {
        let left = self.x(start);
        let right = self.x(end);
        let handle = ((right - left) * 0.25).min(6.);
        if at.x() < left + handle {
            Zone::Start
        } else if at.x() >= right - handle {
            Zone::End
        } else {
            Zone::Body
        }
    }

    fn layout(
        body: Rect,
        columns: u32,
        rows: u32,
        minimum_height: f32,
        window: u32,
        view: View,
    ) -> Result<Self, GeometryError> {
        let view = View {
            scale: view.scale.max(f64::from(window) / f64::from(columns)),
            ..view
        };
        let height = (body.height() / rows as f32).max(minimum_height);
        let width = f64::from(body.width()) * view.scale / f64::from(window);
        let first = view.first.clamp(
            0.,
            (f64::from(columns) - f64::from(window) / view.scale).max(0.),
        );
        let down = view
            .down
            .clamp(0., (height * rows as f32 - body.height()).max(0.));
        Ok(Self {
            body,
            axis: AxisMapping::new(first, width)?,
            columns,
            window,
            rows,
            height,
            view: View {
                first,
                down,
                ..view
            },
        })
    }

    pub fn x(self, column: f64) -> f32 {
        self.body.x() + self.axis.pixel(column) as f32
    }

    pub fn y(self, row: impl Into<u32>) -> f32 {
        self.body.y() + row.into() as f32 * self.height - self.view.down
    }

    pub fn width(self) -> f32 {
        self.axis.pixels_per_unit() as f32
    }

    pub fn cell(self, at: Point) -> Option<(u32, u32)> {
        if !self.body.contains(at) {
            return None;
        }
        // Compare the same rounded edges that painting uses. Both ranges are half open.
        let row = self.visible_rows().find(|r| at.y() < self.y(*r + 1))?;
        let mut range = self.visible_columns();
        let end = range.end;
        while range.start < range.end {
            let mid = range.start + (range.end - range.start) / 2;
            if at.x() < self.x(f64::from(mid + 1)) {
                range.end = mid
            } else {
                range.start = mid + 1
            }
        }
        let column = range.start;
        if column >= end {
            return None;
        }
        Some((column, row))
    }

    // Round outwards to include partially visible cells. View offsets are
    // nonnegative and the grid bounds cap the resulting integer ranges.
    pub fn visible_rows(self) -> std::ops::Range<u32> {
        let start = (self.view.down / self.height).floor() as u32;
        start
            ..self
                .rows
                .min(((self.view.down + self.body.height()) / self.height).ceil() as u32)
    }
    pub fn column(self, x: f32) -> f64 {
        self.axis.value(f64::from(x - self.body.x()))
    }
    pub fn window(self) -> (f64, f64) {
        (self.view.first, f64::from(self.window) / self.view.scale)
    }
    pub fn divisions(self) -> impl Iterator<Item = u32> {
        self.visible_columns()
            .step_by((3. / self.width()).ceil().max(1.) as usize)
    }
    pub fn visible_columns(self) -> std::ops::Range<u32> {
        self.view.first.floor() as u32
            ..self
                .columns
                .min((self.view.first + f64::from(self.window) / self.view.scale).ceil() as u32)
    }
    fn zoom(self, at: Point, factor: f64) -> Result<View, GeometryError> {
        let scale =
            (self.view.scale * factor).clamp(f64::from(self.window) / f64::from(self.columns), 8.);
        let width = f64::from(self.body.width()) * scale / f64::from(self.window);
        let anchor = f64::from((at.x() - self.body.x()).clamp(0., self.body.width()));
        let axis = self.axis.zoomed_at(width, anchor)?;
        Ok(View {
            scale,
            first: axis.start(),
            ..self.view
        })
    }

    fn pan(self, dx: f32, dy: f32) -> Result<View, GeometryError> {
        Ok(View {
            first: self.axis.panned(f64::from(dx))?.start(),
            down: self.view.down - dy,
            ..self.view
        })
    }

    /// The fixed ruler shares the content axis. Show subdivisions as space permits.
    pub fn ruler(self, p: &mut Painter, label: impl Fn(u32) -> String) -> Result<(), DrawError> {
        let area = Rect::new(
            self.body.x(),
            MAP_HEIGHT,
            self.body.width(),
            HEADER - MAP_HEIGHT,
        )?;
        let ink = p.color(ColorRole::OnSurface);
        let line = p.color(ColorRole::Outline);
        p.with_clip(area, |p| -> Result<(), DrawError> {
            p.fill_rect(area, p.color(ColorRole::SurfaceContainer));
            for column in self.divisions() {
                let x = self.x(f64::from(column));
                if x + self.width() <= area.x() || x >= area.x() + area.width() {
                    continue;
                }
                let divisions = if self.width() >= 224. {
                    16
                } else if self.width() >= 48. {
                    4
                } else {
                    1
                };
                for i in 0..divisions {
                    let pos = self.x(f64::from(column) + f64::from(i) / f64::from(divisions));
                    let h = if i == 0 {
                        area.height()
                    } else if i % 4 == 0 {
                        7.
                    } else {
                        3.
                    };
                    p.fill_line(Rect::new(pos, HEADER - h, 1., h)?, line);
                }
                let text = p.text(&label(column), None, TextStyle::Caption)?;
                let left = x.max(area.x());
                if left + text.size().width() + 6. <= x + self.width() {
                    text.paint(p, Point::new(left + 4., MAP_HEIGHT + 1.)?, ink)?;
                }
            }
            Ok(())
        })
    }
}

/// Each mounted editor retains its own view through layout and document updates.
pub(crate) struct IntervalGrid {
    geometry: std::rc::Rc<Cell<Option<Geometry>>>,
    view: Cell<View>,
    scrubbing: bool,
    overview: Option<overview::Grab>,
    pan: Option<(Point, Geometry)>,
}

impl Default for IntervalGrid {
    fn default() -> Self {
        Self {
            geometry: Default::default(),
            view: Cell::new(View::FIT),
            scrubbing: false,
            overview: None,
            pan: None,
        }
    }
}

impl IntervalGrid {
    pub fn observer(&self) -> std::rc::Rc<Cell<Option<Geometry>>> {
        self.geometry.clone()
    }
    pub fn get(&self) -> Option<Geometry> {
        self.geometry.get()
    }

    #[cfg(test)]
    pub fn arrange(
        &self,
        body: Option<Rect>,
        columns: u32,
        rows: u32,
        min_height: f32,
    ) -> Result<(), GeometryError> {
        self.sheet(body, columns, rows, min_height, columns)
    }
    pub fn sheet(
        &self,
        body: Option<Rect>,
        columns: u32,
        rows: u32,
        min_height: f32,
        window: u32,
    ) -> Result<(), GeometryError> {
        let Some(body) = body.filter(|r| !r.is_empty() && rows > 0 && columns > 0) else {
            self.geometry.set(None);
            return Ok(());
        };
        let g = Geometry::layout(
            body,
            columns,
            rows,
            min_height,
            window.min(columns),
            self.view.get(),
        )?;
        self.view.set(g.view);
        self.geometry.set(Some(g));
        Ok(())
    }

    fn show(&self, view: View) -> Result<(), GeometryError> {
        self.view.set(view);
        if let Some(g) = self.get() {
            self.sheet(Some(g.body), g.columns, g.rows, g.height, g.window)?;
        }
        Ok(())
    }

    pub fn jump(&self, delta: f64) -> Result<(), GeometryError> {
        let view = self.view.get();
        self.show(View {
            first: view.first + delta,
            ..view
        })
    }
    pub fn scroll_row(&self, row: usize) -> Result<(), GeometryError> {
        if let Some(g) = self.get() {
            self.show(View {
                down: row as f32 * g.height,
                ..g.view
            })?;
        }
        Ok(())
    }
    /// Advance by windows, without animating or changing zoom.
    pub fn reveal(&self, column: f64) -> Result<(), GeometryError> {
        if let Some(g) = self.get() {
            let (left, width) = g.window();
            if column < left || column >= left + width {
                self.jump((column / width).floor() * width - left)?;
            }
        }
        Ok(())
    }
    pub fn panning(&self) -> bool {
        self.scrubbing || self.overview.is_some() || self.pan.is_some()
    }

    pub fn reset_input(&mut self) {
        self.scrubbing = false;
        self.overview = None;
        self.pan = None;
    }

    pub fn key(&mut self, cx: &EventContext, key: KeyCode) -> Result<InputOutcome, RuntimeError> {
        if self.scrubbing {
            if key == KeyCode::Escape {
                self.scrubbing = false;
                cx.release_pointer();
            }
            return Ok(InputOutcome::Handled);
        }
        if self.finish_overview(cx, key)? {
            return Ok(InputOutcome::Handled);
        }
        match key {
            KeyCode::Equal | KeyCode::Minus if cx.modifiers().primary() => {
                let Some(g) = self.get() else {
                    return Ok(InputOutcome::Ignored);
                };
                self.show(g.zoom(
                    Point::new(g.body.x() + g.body.width() / 2., g.body.y())?,
                    if key == KeyCode::Equal { 2. } else { 0.5 },
                )?)?;
            }
            KeyCode::Home => self.show(View::FIT)?,
            KeyCode::Escape => {
                let Some((_, start)) = self.pan else {
                    return Ok(InputOutcome::Ignored);
                };
                self.show(start.view)?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        if self.pan.take().is_some() {
            cx.release_pointer();
        }
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }

    /// Consume navigation before the editor interprets a press as an edit.
    pub fn navigate(
        &mut self,
        cx: &EventContext,
        event: PointerEvent,
        follow: &pert_ui::Signal<bool>,
        mut seek: impl FnMut(f64) -> Result<(), RuntimeError>,
    ) -> Result<bool, RuntimeError> {
        if let Some((anchor, start)) = self.pan {
            match event.kind() {
                PointerKind::Move => {
                    let at = event.position();
                    self.show(start.pan(at.x() - anchor.x(), at.y() - anchor.y())?)?;
                    cx.invalidate(Invalidation::Paint);
                }
                PointerKind::Release(PointerButton::Middle) => {
                    self.pan = None;
                    cx.release_pointer();
                }
                _ => {}
            }
            return Ok(true);
        }
        if self.scrubbing {
            if event.kind() == PointerKind::Release(PointerButton::Primary) {
                self.scrubbing = false;
                cx.release_pointer();
            } else if event.kind() == PointerKind::Move
                && !event.is_refresh()
                && let (Some(g), Some(at)) = (self.get(), cx.to_local(event.position()))
            {
                seek(g.column(at.x().clamp(g.body.x(), g.body.x() + g.body.width() - 0.01)))?;
            }
            return Ok(true);
        }
        if self.overview_input(cx, event, follow)? {
            return Ok(true);
        }
        if event.is_outside() {
            return Ok(false);
        }
        let (Some(g), Some(at)) = (self.get(), cx.to_local(event.position())) else {
            return Ok(false);
        };
        if event.kind() == PointerKind::Press(PointerButton::Primary)
            && at.x() >= g.body.x()
            && (MAP_HEIGHT..HEADER).contains(&at.y())
        {
            cx.request_focus();
            seek(g.column(at.x()))?;
            cx.capture_pointer()?;
            self.scrubbing = true;
            return Ok(true);
        }
        let view = match event.kind() {
            PointerKind::Press(PointerButton::Middle) => {
                cx.request_focus();
                cx.capture_pointer()?;
                follow.set(false)?;
                self.pan = Some((event.position(), g));
                return Ok(true);
            }
            PointerKind::Pinch(factor) => g.zoom(at, f64::from(factor.get()))?,
            PointerKind::Scroll(delta) if cx.modifiers().primary() => {
                g.zoom(at, (-f64::from(delta.y()) / 200.).exp2())?
            }
            PointerKind::Scroll(delta) if delta.x().abs() > delta.y().abs() => {
                g.pan(-delta.x(), 0.)?
            }
            PointerKind::Scroll(delta) if cx.modifiers().shift => g.pan(-delta.y(), 0.)?,
            PointerKind::Scroll(delta) => g.pan(0., -delta.y())?,
            _ => return Ok(false),
        };
        self.show(view)?;
        if self.view.get() == g.view
            && matches!(event.kind(), PointerKind::Scroll(_))
            && !cx.modifiers().primary()
        {
            return Ok(false);
        }
        follow.set(false)?;
        cx.request_focus();
        cx.invalidate(Invalidation::Paint);
        Ok(true)
    }
}

/// A non-interactive readout for captured gestures. Hover help is suspended
/// during capture. Measure the live text before choosing a side of the pointer.
pub(crate) fn drag_tip(
    p: &mut Painter,
    at: Point,
    heading: &str,
    detail: &str,
) -> Result<(), DrawError> {
    let title = p.text(heading, None, TextStyle::Caption)?;
    let value = p.text(detail, None, TextStyle::Micro)?;
    let w = title.size().width().max(value.size().width()) + 18.;
    let h = title.size().height() + value.size().height() + 14.;
    let x = if at.x() + 14. + w <= p.size().width() {
        at.x() + 14.
    } else {
        at.x() - w - 14.
    };
    let y = if at.y() >= h + 12. {
        at.y() - h - 12.
    } else {
        at.y() + 16.
    };
    let x = x.clamp(0., (p.size().width() - w).max(0.));
    let y = y.clamp(0., (p.size().height() - h).max(0.));
    let rect = Rect::new(x, y, w, h)?;
    let paint = p
        .resolve_paint(pert_ui::PaintRole::TooltipBackground, rect)
        .unwrap_or_else(|| p.color(ColorRole::SurfaceContainer).into());
    p.draw_shape(
        rect,
        Shape::rounded(Length::from(5)),
        ShapeStyle::fill(paint).with_border(Length::from(1), p.color(ColorRole::TooltipBorder)),
    )?;
    let ink = p.color(ColorRole::OnTooltip);
    title.paint(p, Point::new(x + 9., y + 5.)?, ink)?;
    value.paint(p, Point::new(x + 9., y + 8. + title.size().height())?, ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_preserves_anchor_and_resizing_keeps_hit_testing_aligned() -> Result<(), GeometryError> {
        let grid = IntervalGrid::default();
        let body = Rect::new(44., 22., 640., 260.)?;
        grid.arrange(Some(body), 16, 13, 8.)?;
        let initial = grid.get().unwrap();
        let at = Point::new(initial.x(6.5), initial.y(7u32))?;
        grid.show(initial.zoom(at, 3.)?)?;
        let zoomed = grid.get().unwrap();
        assert!((zoomed.x(6.5) - at.x()).abs() < 0.001);
        assert_eq!(zoomed.cell(at), Some((6, 7)));
        grid.arrange(Some(Rect::new(44., 22., 384., 156.)?), 16, 13, 8.)?;
        let resized = grid.get().unwrap();
        assert_eq!(
            resized.cell(Point::new(resized.x(7.), resized.y(8u32))?),
            Some((7, 8))
        );
        assert_eq!(resized.cell(Point::new(43., 80.)?), None);
        assert_eq!(resized.cell(Point::new(200., 21.)?), None);
        assert_eq!(resized.cell(Point::new(428., 80.)?), None);
        Ok(())
    }

    #[test]
    fn hit_testing_stays_inside_the_fractional_window() -> Result<(), GeometryError> {
        let grid = IntervalGrid::default();
        let body = Rect::new(68., HEADER, 600.25, 180.)?;
        grid.sheet(Some(body), 65_536, 13, 5., 16)?;
        for first in [0., 123.75, 65400.125] {
            grid.show(View {
                first,
                scale: 2.,
                down: 0.,
            })?;
            let g = grid.get().unwrap();
            let right = body.x() + body.width();
            for x in [body.x(), right - 0.1, right.next_down(), right] {
                let point = Point::new(x, HEADER + 1.)?;
                let expected = g
                    .visible_columns()
                    .find(|c| body.contains(point) && x < g.x(f64::from(*c + 1)));
                assert_eq!(g.cell(point).map(|(c, _)| c), expected);
            }
        }
        Ok(())
    }

    #[test]
    fn compact_tracks_scroll_only_as_far_as_the_last_row() -> Result<(), GeometryError> {
        let grid = IntervalGrid::default();
        grid.arrange(Some(Rect::new(145., 24., 400., 72.)?), 4, 4, 36.)?;
        let at = Point::new(146., 24.)?;
        let first = grid.get().unwrap();
        assert_eq!(first.cell(at), Some((0, 0)));
        grid.show(first.pan(-500., -500.)?)?;
        let last = grid.get().unwrap();
        assert_eq!(last.cell(at), Some((0, 2)));
        assert_eq!(last.cell(Point::new(544., 95.)?), Some((3, 3)));
        assert_eq!(last.cell(Point::new(544., 96.)?), None);
        Ok(())
    }
}
