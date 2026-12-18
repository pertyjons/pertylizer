//! Module positions between the canvas and the project's saved layout.
use super::{CableProposal, NodeId};
use pert_ui::{GeometryError, Runtime, component::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use synth_project_v2::{
    document::{InstrumentInstance, ProjectCandidate},
    editor::{CanvasPosition, EditorLayoutScope, NodeLayout},
    values::{CanvasCoordinate, ValueError},
};

/// The saved layout entries of one instrument's modules.
pub(crate) fn saved_positions(
    data: &ProjectCandidate,
    instrument: &InstrumentInstance,
) -> Vec<NodeLayout> {
    let graphs = [instrument.patch.graph.id, instrument.channel.inserts.id];
    data.editor
        .layouts
        .iter()
        .filter(|layout| match layout.scope {
            EditorLayoutScope::Instrument { instrument: id } => id == instrument.id,
            EditorLayoutScope::Graph { graph } => graphs.contains(&graph),
        })
        .flat_map(|layout| layout.nodes.iter().cloned())
        .collect()
}

/// Saved columns open slightly wider than authored, for the cards' sockets.
const COLUMN_STRETCH: f32 = 1.08;
const MARGIN: f32 = 24.0;
/// Saved and shown positions closer than this are the same position.
const SETTLED: f32 = 0.01;

/// The saved position shown at the canvas margin. It is fixed when a document
/// opens, so moving the leftmost module leaves the others where they are.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Origin {
    x: f32,
    y: f32,
}

impl Origin {
    pub fn of(layouts: &[NodeLayout]) -> Self {
        let least = |axis: fn(&CanvasPosition) -> CanvasCoordinate| {
            layouts
                .iter()
                .map(|layout| axis(&layout.position).as_f32())
                .reduce(f32::min)
                .unwrap_or_default()
        };
        Self {
            x: least(|position| position.x),
            y: least(|position| position.y),
        }
    }

    pub fn shown(self, saved: CanvasPosition) -> Result<Point, GeometryError> {
        Point::new(
            MARGIN + (saved.x.as_f32() - self.x) * COLUMN_STRETCH,
            MARGIN + saved.y.as_f32() - self.y,
        )
    }

    fn saved(self, shown: Point) -> Result<CanvasPosition, ValueError> {
        Ok(CanvasPosition {
            x: CanvasCoordinate::try_from((shown.x() - MARGIN) / COLUMN_STRETCH + self.x)?,
            y: CanvasCoordinate::try_from(shown.y() - MARGIN + self.y)?,
        })
    }
}

/// A module card as the canvas last laid it out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Card {
    pub id: NodeId,
    pub position: Point,
    pub size: Size,
}

/// A free spot at the top left of the view, beside the cards already there so
/// that their sockets stay accessible.
pub(super) fn beside(
    view: ViewTransform,
    cards: impl Iterator<Item = Card>,
) -> Result<Point, GeometryError> {
    let origin = view.invert(Point::new(40., 40.)?)?;
    let mut x = origin.x();
    for card in cards {
        if (card.position.y() - origin.y()).abs() < 1. && card.position.x() >= origin.x() - 1. {
            x = x.max(card.position.x() + card.size.width() + 12.);
        }
    }
    Point::new(x, origin.y())
}

pub(super) struct CanvasLayout {
    pub view: ViewTransform,
    pub cards: Vec<Card>,
}

/// The cards as a document opened, with the saved layout they came from.
/// Undoing the first move also restores cards that had no saved position.
#[derive(Default)]
struct Opened {
    saved: Vec<NodeLayout>,
    cards: Vec<Card>,
}

type SubmitCable = Rc<dyn Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError>>;
type Moved = Rc<dyn Fn(&mut Runtime) -> Result<(), RuntimeError>>;

/// What a canvas keeps while structural edits rebuild it.
#[derive(Clone, Default)]
pub(crate) struct CanvasMemory {
    pub(crate) menu_position: Rc<Cell<Option<Point>>>,
    pub(super) layout: Rc<RefCell<Option<CanvasLayout>>>,
    pub(super) submit: Rc<RefCell<Option<SubmitCable>>>,
    pub(super) moved: Rc<RefCell<Option<Moved>>>,
    opened: Rc<RefCell<Opened>>,
    origin: Origin,
}

impl CanvasMemory {
    pub(super) fn new(origin: Origin, saved: &[NodeLayout]) -> Self {
        Self {
            origin,
            opened: Rc::new(RefCell::new(Opened {
                saved: saved.to_vec(),
                cards: Vec::new(),
            })),
            ..Self::default()
        }
    }

    pub(super) fn remember(&self, view: ViewTransform, cards: impl Iterator<Item = Card>) {
        let cards: Vec<_> = cards.collect();
        let mut opened = self.opened.borrow_mut();
        if opened.cards.is_empty() {
            opened.cards.clone_from(&cards);
        }
        self.layout.replace(Some(CanvasLayout { view, cards }));
    }

    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// Where a module added without a chosen point goes.
    pub fn free_spot(&self) -> Result<Option<Point>, GeometryError> {
        self.layout
            .borrow()
            .as_ref()
            .map(|layout| beside(layout.view, layout.cards.iter().copied()))
            .transpose()
    }

    pub fn saved_at(&self, point: Point) -> Result<CanvasPosition, ValueError> {
        self.origin.saved(point)
    }

    /// Puts a card at a point, whether the canvas shows it yet or not.
    pub fn place_at(&self, node: NodeId, point: Point) {
        if let Some(layout) = self.layout.borrow_mut().as_mut() {
            match layout.cards.iter_mut().find(|card| card.id == node) {
                Some(card) => card.position = point,
                None => layout.cards.push(Card {
                    id: node,
                    position: point,
                    size: Size::ZERO,
                }),
            }
        }
    }

    /// The positions to save so that the document opens as it looks now. The
    /// first save includes cards that had no saved position.
    pub fn unsaved(
        &self,
        saved: &[NodeLayout],
    ) -> Result<Vec<(NodeId, CanvasPosition)>, ValueError> {
        let layout = self.layout.borrow();
        let Some(layout) = layout.as_ref() else {
            return Ok(Vec::new());
        };
        let mut moves = Vec::new();
        for card in &layout.cards {
            let position = self.origin.saved(card.position)?;
            let settled = saved.iter().find(|s| s.node == card.id).is_some_and(|s| {
                (s.position.x.as_f32() - position.x.as_f32()).abs() < SETTLED
                    && (s.position.y.as_f32() - position.y.as_f32()).abs() < SETTLED
            });
            if !settled {
                moves.push((card.id, position));
            }
        }
        Ok(moves)
    }

    /// Follows a saved layout changed by history. Returns whether it changed.
    pub fn follow(
        &self,
        before: &[NodeLayout],
        after: &[NodeLayout],
    ) -> Result<bool, GeometryError> {
        if before == after {
            return Ok(false);
        }
        let opened = self.opened.borrow();
        if opened.saved == after {
            for card in &opened.cards {
                self.place_at(card.id, card.position);
            }
        } else {
            for layout in after {
                self.place_at(layout.node, self.origin.shown(layout.position)?);
            }
        }
        Ok(true)
    }

    pub fn on_connect(
        &self,
        submit: impl Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError> + 'static,
    ) {
        self.submit.replace(Some(Rc::new(submit)));
    }

    /// Runs after a drag leaves a card somewhere new.
    pub fn on_move(&self, moved: impl Fn(&mut Runtime) -> Result<(), RuntimeError> + 'static) {
        self.moved.replace(Some(Rc::new(moved)));
    }
}
