//! The grid every card section shares, so columns line up down a card.
use super::cell;
use pert_ui::component::*;

/// Children in equal columns. A child may span several, and the rows are as
/// tall as their tallest child.
pub(super) struct CellGrid {
    children: Vec<Element>,
    columns: usize,
    span: usize,
}

impl CellGrid {
    pub fn new(columns: usize, span: usize, children: impl IntoIterator<Item = Element>) -> Self {
        Self {
            children: children.into_iter().collect(),
            columns: columns.max(1),
            span: span.clamp(1, columns.max(1)),
        }
    }

    fn per_row(&self) -> usize {
        self.columns / self.span
    }

    /// Each child's column origin, and each row's height.
    fn rows(&self, cx: &MeasureContext<'_>, column: f32) -> Result<Vec<f32>, RuntimeError> {
        let space = Constraints::new(Some(column * self.span as f32), None)?;
        let mut rows = vec![0.0_f32; cx.len().div_ceil(self.per_row())];
        for index in 0..cx.len() {
            let height = cx.measure(index, space)?.height();
            let row = &mut rows[index / self.per_row()];
            *row = row.max(height);
        }
        Ok(rows)
    }
}

const ROW_GAP: f32 = 4.0;

impl Component for CellGrid {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let column = cell::width(cx);
        let rows = self.rows(cx, column)?;
        let gaps = ROW_GAP * rows.len().saturating_sub(1) as f32;
        Ok(Size::new(
            column * self.columns as f32,
            rows.iter().sum::<f32>() + gaps,
        )?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let column = size.width() / self.columns as f32;
        let rows = self.rows(cx.measurement(), column)?;
        let width = column * self.span as f32;
        let mut top = 0.0;
        for index in 0..cx.len() {
            let at = index % self.per_row();
            let row = index / self.per_row();
            if index > 0 && at == 0 {
                top += rows[row - 1] + ROW_GAP;
            }
            cx.place(index, Rect::new(at as f32 * width, top, width, rows[row])?)?;
        }
        Ok(())
    }
}
