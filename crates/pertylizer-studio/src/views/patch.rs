//! Patch canvas with session-local layout and project-backed editing panels.
use super::module_frame::{
    Chrome, ModuleFrame, TITLE_ACTIONS_WIDTH, TITLE_HEIGHT, title_actions_width, title_height,
};
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{GeometryError, ListSelection, Runtime, TreeSource, ViewScale};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use synth_engine_v2::validate::PortDirection;
use synth_project_v2::{
    authoring::operations::GraphConnection,
    graph::GraphEndpoint,
    identity::{GraphId, NodeId},
};

/// The element key of a node's card.
fn card_key(node: NodeId) -> String {
    format!("node-{}", node.as_u64())
}

#[derive(Clone, Copy)]
struct Endpoint {
    module: NodeId,
    port: Port,
}

impl Endpoint {
    const fn new(module: NodeId, port: Port) -> Self {
        Self { module, port }
    }
}

struct Node {
    id: NodeId,
    position: Cell<Point>,
    size: Cell<Size>,
    ports: Vec<Port>,
}

#[derive(Clone, Copy)]
enum Gesture {
    Idle,
    Cable {
        start: Endpoint,
        cursor: Point,
        /// What releasing here would do, or why it would do nothing.
        hint: Option<Result<&'static str, &'static str>>,
    },
    Move {
        id: NodeId,
        start: Point,
        current: Point,
    },
    Pan {
        start: Point,
        preview: ViewTransform,
    },
}

/// The tree rows that trace a cable: each end's socket group and the cable's
/// own row beneath it.
struct Trace {
    from_socket: String,
    from_row: String,
    to_socket: String,
    to_row: String,
}

struct Cable {
    from: Endpoint,
    to: Endpoint,
    trace: Trace,
}
impl Cable {
    fn highlighted(&self, active: Option<&str>) -> bool {
        let t = &self.trace;
        active.is_some_and(|active| {
            [&t.from_socket, &t.from_row, &t.to_socket, &t.to_row]
                .into_iter()
                .any(|row| row == active)
        })
    }

    /// The module at the far end of a cable row: following a cable from one
    /// card leads to the other.
    fn far_end(&self, active: Option<&str>) -> Option<NodeId> {
        let active = active?;
        if active == self.trace.to_row {
            Some(self.from.module)
        } else if active == self.trace.from_row {
            Some(self.to.module)
        } else {
            None
        }
    }
}

type CableProposal = Result<GraphConnection, &'static str>;
type SubmitCable = Rc<dyn Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError>>;
#[derive(Clone, Default)]
pub(crate) struct CanvasMemory {
    pub(crate) menu_position: Rc<Cell<Option<Point>>>,
    layout: Rc<RefCell<Option<CanvasLayout>>>,
    submit: Rc<RefCell<Option<SubmitCable>>>,
}
impl CanvasMemory {
    pub fn place_at(&self, node: NodeId, point: Point) {
        if let Some(layout) = self.layout.borrow_mut().as_mut() {
            layout.positions.push((node, point));
        }
    }

    pub fn on_connect(
        &self,
        submit: impl Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError> + 'static,
    ) {
        self.submit.replace(Some(Rc::new(submit)));
    }
}

/// Cards whose authored left edges are this close share a column.
const COLUMN_REACH: f32 = 80.0;

struct CanvasLayout {
    view: ViewTransform,
    positions: Vec<(NodeId, Point)>,
}

pub(crate) struct PatchCanvas {
    memory: CanvasMemory,
    song: Rc<RefCell<crate::song::Song>>,
    sockets: Vec<(Endpoint, GraphId, GraphEndpoint)>,
    _live: super::module::Live,
    nodes: Vec<Node>,
    children: Vec<Element>,
    selection: ListSelection,
    module_tree: TreeSource,
    cables: Vec<Cable>,
    active_row: Option<String>,
    selected: Option<NodeId>,
    /// The Mod Matrix routes of the patch, as their fields change.
    routes: ReadSignal<Vec<crate::matrix::RouteEnds>>,
    /// The route its matrix card last showed, by matrix and slot.
    shown_route: Signal<Option<(NodeId, synth_project_v2::mod_matrix::ModMatrixPosition)>>,
    /// The cards the shown route joins, while its matrix is selected.
    related: Vec<NodeId>,
    view: ViewTransform,
    gesture: Gesture,
    place_project_cards: Cell<bool>,
    /// Cards to place once their size is known.
    added: RefCell<Vec<NodeId>>,
    title_height: Cell<f32>,
    title_actions_width: Cell<f32>,
}

impl PatchCanvas {
    pub(crate) fn session(&self) -> CanvasMemory {
        self.memory.clone()
    }

    pub(crate) fn restore_session(&mut self, memory: CanvasMemory) -> Result<(), GeometryError> {
        if let Some(CanvasLayout { view, positions }) = &*memory.layout.borrow() {
            self.view = *view;
            self.nodes.sort_by_key(|n| {
                positions
                    .iter()
                    .position(|(id, _)| *id == n.id)
                    .unwrap_or(usize::MAX)
            });
            for node in &self.nodes {
                if let Some((_, point)) = positions.iter().find(|(id, _)| *id == node.id) {
                    node.position.set(*point);
                } else {
                    self.added.borrow_mut().push(node.id);
                }
            }
            self.place_project_cards.set(false);
        }
        self.memory = memory;
        Ok(())
    }

    fn remember_session(&self) {
        let mut saved = self.memory.layout.borrow_mut();
        let layout = saved.get_or_insert_with(|| CanvasLayout {
            view: self.view,
            positions: Vec::new(),
        });
        layout.view = self.view;
        layout.positions.clear();
        layout
            .positions
            .extend(self.nodes.iter().map(|n| (n.id, n.position.get())));
    }

    pub(crate) fn module_tree(&self) -> TreeSource {
        self.module_tree.clone()
    }

    fn transform(&self) -> ViewTransform {
        match self.gesture {
            Gesture::Pan { preview, .. } => preview,
            _ => self.view,
        }
    }

    fn rect(&self, node: &Node) -> Result<Rect, GeometryError> {
        let mut position = node.position.get();
        if let Gesture::Move { id, start, current } = self.gesture
            && id == node.id
        {
            position = Point::new(
                position.x() + current.x() - start.x(),
                position.y() + current.y() - start.y(),
            )?;
        }
        let size = node.size.get();
        Rect::new(position.x(), position.y(), size.width(), size.height())
    }

    /// Keeps authored columns and their vertical order when cards need more
    /// room than the layout gave them: columns move right, then cards move down.
    /// Only done on first placement, so dragging remains free.
    fn space_project_cards(&self) -> Result<(), GeometryError> {
        const GAP: f32 = 24.0;
        let mut order: Vec<_> = self.nodes.iter().collect();
        order.sort_by(|a, b| a.position.get().x().total_cmp(&b.position.get().x()));
        let mut columns: Vec<Vec<&Node>> = Vec::new();
        for node in order {
            let x = node.position.get().x();
            match columns.last_mut() {
                Some(column) if x - column[0].position.get().x() < COLUMN_REACH => {
                    column.push(node);
                }
                _ => columns.push(vec![node]),
            }
        }
        let mut free = f32::MIN;
        for column in columns {
            let left = column[0].position.get().x().max(free);
            let mut rows = column;
            rows.sort_by(|a, b| a.position.get().y().total_cmp(&b.position.get().y()));
            let mut top = f32::MIN;
            for node in rows {
                let y = node.position.get().y().max(top);
                let size = node.size.get();
                node.position.set(Point::new(left, y)?);
                top = y + size.height() + GAP / 2.0;
                free = free.max(left + size.width() + GAP);
            }
        }
        Ok(())
    }

    /// Puts new cards at the top left of the view, each beside the one before
    /// it so that their sockets stay accessible. Cards already there stay put.
    fn place_added_cards(&self) -> Result<(), GeometryError> {
        let origin = self.view.invert(Point::new(40., 40.)?)?;
        let added = std::mem::take(&mut *self.added.borrow_mut());
        for id in &added {
            let mut x = origin.x();
            for other in self.nodes.iter().filter(|n| !added.contains(&n.id)) {
                let rect = self.rect(other)?;
                if (rect.y() - origin.y()).abs() < 1. && rect.x() >= origin.x() - 1. {
                    x = x.max(rect.x() + rect.width() + 12.);
                }
            }
            if let Some(node) = self.nodes.iter().find(|n| n.id == *id) {
                node.position.set(Point::new(x, origin.y())?);
            }
        }
        Ok(())
    }

    fn endpoint_position(&self, endpoint: Endpoint) -> Result<Option<Point>, GeometryError> {
        let Some(node) = self.nodes.iter().find(|node| node.id == endpoint.module) else {
            return Ok(None);
        };
        let rect = self.rect(node)?;
        let socket = ports::socket(
            Size::new(rect.width(), rect.height())?,
            &node.ports,
            endpoint.port,
            self.title_height.get(),
        )?;
        self.transform()
            .apply(Point::new(rect.x() + socket.x(), rect.y() + socket.y())?)
            .map(Some)
    }

    fn socket_at(&self, local: Point) -> Result<Option<Endpoint>, GeometryError> {
        let point = self.view.invert(local)?;
        for node in self.nodes.iter().rev() {
            if self.rect(node)?.contains(point) {
                for &(ep, _, _) in self.sockets.iter().filter(|(e, _, _)| e.module == node.id) {
                    if let Some(center) = self.endpoint_position(ep)? {
                        let radius = (ports::SOCKET_RADIUS + 4.) * self.view.scale().get();
                        if (center.x() - local.x()).hypot(center.y() - local.y()) <= radius {
                            return Ok(Some(ep));
                        }
                    }
                }
                break;
            }
        }
        Ok(None)
    }

    fn propose_cable(&self, start: Endpoint, end: Endpoint) -> CableProposal {
        if start.port.direction == end.port.direction {
            return Err("Choose one output and one input");
        }
        let (from, to) = if start.port.direction == PortDirection::Output {
            (start, end)
        } else {
            (end, start)
        };
        let address = |ep: Endpoint| {
            self.sockets
                .iter()
                .find(|(socket, _, _)| socket.module == ep.module && socket.port == ep.port)
                .ok_or("Socket no longer available")
        };
        let (_, source_graph, from) = address(from)?;
        let (_, target_graph, to) = address(to)?;
        if source_graph != target_graph {
            return Err("Choose ports in the same graph");
        }
        Ok(GraphConnection {
            graph: *source_graph,
            from: from.clone(),
            to: to.clone(),
        })
    }

    fn zoom(&mut self, factor: f32, anchor: Point) -> Result<(), RuntimeError> {
        let content = self.view.invert(anchor)?;
        // Saturation is intentional for viewport magnification, never musical data.
        let scale = ViewScale::new((self.view.scale().get() * factor).clamp(0.4, 2.0))?;
        self.view = ViewTransform::new(
            scale,
            Point::new(
                anchor.x() - content.x() * scale.get(),
                anchor.y() - content.y() * scale.get(),
            )?,
        );
        Ok(())
    }
}

impl Component for PatchCanvas {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }

    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let active = cx.read_paint(&self.selection.active())?;
        self.selected = active
            .as_deref()
            .and_then(|key| key.split('/').next())
            .and_then(|key| key.strip_prefix("module-"))
            .and_then(|key| {
                self.nodes
                    .iter()
                    .find(|n| card_key(n.id) == key)
                    .map(|n| n.id)
            });
        if let Some(far) = self
            .cables
            .iter()
            .find_map(|cable| cable.far_end(active.as_deref()))
        {
            self.selected = Some(far);
        }
        // Keep the session's paint and hit-test order together, including after deselection.
        if let Some(selected) = self.selected
            && self.nodes.last().is_some_and(|node| node.id != selected)
            && let Some(index) = self.nodes.iter().position(|node| node.id == selected)
        {
            self.nodes[index..].rotate_left(1);
            cx.request_layout();
        }
        self.active_row = active;
        let routes = cx.read_paint(&self.routes)?;
        self.related = match cx.read_paint(&self.shown_route.read_only())? {
            Some((matrix, slot)) if self.selected == Some(matrix) => routes
                .iter()
                .find(|r| r.matrix == matrix && r.slot == slot)
                .map(|route| route.ends().filter(|id| *id != matrix).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        Ok(())
    }

    fn focusable(&self) -> bool {
        true
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn stacks_children(&self) -> bool {
        true
    }

    fn child_stacking_priority(&self, key: &str) -> i32 {
        // Keep drawing and the reverse-order hit test in agreement. Unique
        // priorities prevent the runtime from independently raising a child.
        self.nodes
            .iter()
            .position(|node| card_key(node.id) == key)
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }

    fn child_transform(&self) -> ViewTransform {
        self.transform()
    }

    fn measure(&self, _: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(
            space.width().unwrap_or(1000.0),
            space.height().unwrap_or(600.0),
        )?)
    }

    fn arrange(&self, cx: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        let control_height = cx.metric(MetricRole::ControlHeight);
        self.title_height.set(title_height(control_height));
        self.title_actions_width
            .set(title_actions_width(control_height));
        for index in 0..cx.len() {
            let key = cx.measurement().key(index)?;
            if let Some(node) = self.nodes.iter().find(|node| card_key(node.id) == key) {
                node.size.set(cx.measure(index, Constraints::default())?);
            }
        }
        if self.place_project_cards.get() {
            self.space_project_cards()?;
            self.place_project_cards.set(false);
        }
        self.place_added_cards()?;
        self.remember_session();
        for index in 0..cx.len() {
            let key = cx.measurement().key(index)?;
            if let Some(node) = self.nodes.iter().find(|node| card_key(node.id) == key) {
                cx.place(index, self.rect(node)?)?;
            }
        }
        Ok(())
    }

    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        let Some(local) = cx.to_local(event.position()) else {
            return Ok(InputOutcome::Ignored);
        };
        match event.kind() {
            PointerKind::Press(PointerButton::Secondary) => {
                let point = self.view.invert(local)?;
                for node in &self.nodes {
                    if self.rect(node)?.contains(point) {
                        return Ok(InputOutcome::Handled);
                    }
                }
                if !matches!(self.gesture, Gesture::Idle) {
                    return Ok(InputOutcome::Handled);
                }
                self.memory.menu_position.set(Some(point));
                return Ok(InputOutcome::Ignored);
            }
            PointerKind::Press(PointerButton::Primary) if matches!(self.gesture, Gesture::Idle) => {
                let point = self.view.invert(local)?;
                let mut hit = None;
                let mut title_hit = false;
                for node in self.nodes.iter().rev() {
                    if self.rect(node)?.contains(point) {
                        hit = Some(node.id);
                        let rect = self.rect(node)?;
                        title_hit = point.y() < rect.y() + self.title_height.get()
                            && point.x() < rect.x() + rect.width() - self.title_actions_width.get();
                        break;
                    }
                }
                self.selection
                    .set_active(hit.map(|id| format!("module-{}", card_key(id))))?;
                cx.request_focus();
                if let Some(start) = self.socket_at(local)? {
                    cx.capture_pointer()?;
                    self.gesture = Gesture::Cable {
                        start,
                        cursor: local,
                        hint: None,
                    };
                } else if let Some(id) = hit.filter(|_| title_hit) {
                    cx.capture_pointer()?;
                    self.gesture = Gesture::Move {
                        id,
                        start: point,
                        current: point,
                    };
                }
            }
            PointerKind::Press(PointerButton::Middle) if matches!(self.gesture, Gesture::Idle) => {
                cx.request_focus();
                cx.capture_pointer()?;
                self.gesture = Gesture::Pan {
                    start: local,
                    preview: self.view,
                };
            }
            PointerKind::Move if !event.is_refresh() => {
                self.gesture = match self.gesture {
                    Gesture::Cable { start, .. } => Gesture::Cable {
                        start,
                        cursor: local,
                        hint: self.socket_at(local)?.map(|end| {
                            self.propose_cable(start, end)
                                .and_then(|cable| self.song.borrow().cable_hint(&cable))
                        }),
                    },
                    Gesture::Move { id, start, .. } => Gesture::Move {
                        id,
                        start,
                        current: self.view.invert(local)?,
                    },
                    Gesture::Pan { start, .. } => Gesture::Pan {
                        start,
                        preview: ViewTransform::new(
                            self.view.scale(),
                            Point::new(
                                self.view.offset().x() + local.x() - start.x(),
                                self.view.offset().y() + local.y() - start.y(),
                            )?,
                        ),
                    },
                    Gesture::Idle => return Ok(InputOutcome::Ignored),
                };
            }
            PointerKind::Release(button) => {
                match self.gesture {
                    Gesture::Cable { start, .. } if button == PointerButton::Primary => {
                        if let Some(end) = self.socket_at(local)?
                            && let Some(submit) = self.memory.submit.borrow().clone()
                        {
                            let proposal = self.propose_cable(start, end);
                            cx.defer(move |ui| submit(ui, proposal))?;
                        }
                    }
                    Gesture::Move { id, .. } if button == PointerButton::Primary => {
                        if let Some(node) = self.nodes.iter().find(|node| node.id == id) {
                            let rect = self.rect(node)?;
                            let position = Point::new(rect.x(), rect.y())?;
                            node.position.set(position);
                        }
                    }
                    Gesture::Pan { .. } if button == PointerButton::Middle => {
                        self.view = self.transform();
                    }
                    _ => return Ok(InputOutcome::Ignored),
                }
                self.gesture = Gesture::Idle;
                cx.release_pointer();
            }
            PointerKind::Scroll(delta) if matches!(self.gesture, Gesture::Idle) => {
                if cx.modifiers().primary() && delta.y() != 0.0 {
                    self.zoom(if delta.y() > 0.0 { 1.0 / 1.1 } else { 1.1 }, local)?;
                } else {
                    let offset = self.view.offset();
                    self.view = ViewTransform::new(
                        self.view.scale(),
                        Point::new(offset.x() - delta.x(), offset.y() - delta.y())?,
                    );
                }
            }
            PointerKind::Pinch(factor) if matches!(self.gesture, Gesture::Idle) => {
                self.zoom(factor.get(), local)?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Layout);
        Ok(InputOutcome::Handled)
    }

    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        keyboard: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.transition != KeyTransition::Pressed {
            return Ok(InputOutcome::Ignored);
        }
        if event.requests_context_menu(keyboard.modifiers()) {
            self.memory.menu_position.set(None);
        }
        match keyboard.control_key(event) {
            KeyCode::Escape => self.cancel_input(cx),
            KeyCode::Home => {
                self.cancel_input(cx);
                self.view = ViewTransform::IDENTITY;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Layout);
        Ok(InputOutcome::Handled)
    }

    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.input_reset();
        cx.release_pointer();
        cx.invalidate(Invalidation::Layout);
    }

    fn input_reset(&mut self) {
        self.gesture = Gesture::Idle;
    }

    fn focus_lost(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        self.cancel_input(cx);
        Ok(())
    }

    fn paint(&self, painter: &mut Painter) -> Result<(), DrawError> {
        let background = painter.color(ColorRole::Background);
        painter.fill_rect(Rect::from_size(painter.size()), background);
        let view = self.child_transform();
        let grid = painter.color(ColorRole::Outline);
        let spacing = 24.0 * view.scale().get();
        let mut x = view.offset().x().rem_euclid(spacing);
        while x < painter.size().width() {
            let mut y = view.offset().y().rem_euclid(spacing);
            while y < painter.size().height() {
                painter.fill_rect(Rect::new(x, y, 1.0, 1.0)?, grid);
                y += spacing;
            }
            x += spacing;
        }
        let active = self.active_row.as_deref();
        // Paint traced cables last so a shared route stays visible.
        for cable in self
            .cables
            .iter()
            .filter(|c| !c.highlighted(active))
            .chain(self.cables.iter().filter(|c| c.highlighted(active)))
        {
            let (from, to) = (cable.from, cable.to);
            let traced = cable.highlighted(active);
            let Some(start) = self.endpoint_position(from)? else {
                continue;
            };
            let Some(end) = self.endpoint_position(to)? else {
                continue;
            };
            let signal = from.port.signal;
            let modulation = signal != super::ports::Signal::Audio;
            let color = painter.color(if traced {
                ColorRole::FocusRing
            } else {
                signal.role()
            });
            let middle = if modulation {
                end.x() - (ports::SOCKET_INSET + 12.0) * view.scale().get()
            } else {
                (start.x() + end.x()) / 2.0
            };
            painter.stroke_polyline(
                &[
                    start,
                    Point::new(middle, start.y())?,
                    Point::new(middle, end.y())?,
                    end,
                ],
                StrokeStyle::new(Length::new(
                    (if traced { 4.0 } else { signal.weight() }) * view.scale().get(),
                )?),
                color,
            )?;
        }
        Ok(())
    }

    fn paint_foreground(&self, painter: &mut Painter) -> Result<(), DrawError> {
        if let Gesture::Cable {
            start,
            cursor,
            hint,
        } = self.gesture
            && let Some(origin) = self.endpoint_position(start)?
        {
            painter.stroke_polyline(
                &[origin, cursor],
                StrokeStyle::new(Length::new(2.5)?),
                painter.color(if matches!(hint, Some(Err(_))) {
                    ColorRole::Error
                } else {
                    ColorRole::FocusRing
                }),
            )?;
            if let Some(result) = hint {
                let (Ok(text) | Err(text)) = result;
                let text = painter.text(text, None, pert_ui::TextStyle::Caption)?;
                let size = text.size();
                let pad_x = painter.metric(MetricRole::TooltipPadding);
                let pad_y = (pad_x * 0.75).max(2.0);
                let box_w = size.width() + 2.0 * pad_x;
                let box_h = size.height() + 2.0 * pad_y;
                let x = (cursor.x() + 10.)
                    .min(painter.size().width() - box_w)
                    .max(0.);
                let y = (cursor.y() - box_h - 4.).max(0.);
                let badge = Rect::new(x, y, box_w, box_h)?;
                let shape = Shape::rounded(Length::new(painter.metric(MetricRole::CornerRadius))?);
                painter.shadow_shape(
                    badge,
                    shape,
                    BoxShadow::POPUP,
                    painter.color(ColorRole::Shadow),
                );
                let fill = painter
                    .resolve_paint(PaintRole::PopupBackground, badge)
                    .unwrap_or_else(|| painter.color(ColorRole::Surface).into());
                painter.draw_shape(
                    badge,
                    shape,
                    ShapeStyle::fill(fill).with_border(
                        Length::new(painter.metric(MetricRole::BorderWidth))?,
                        painter.color(ColorRole::PanelBorder),
                    ),
                )?;
                text.paint(
                    painter,
                    Point::new(x + pad_x, y + pad_y)?,
                    painter.color(ColorRole::OnSurface),
                )?;
            }
        }
        // The selected card, and the cards its shown route joins.
        let outlined = self
            .nodes
            .iter()
            .filter(|node| self.related.contains(&node.id))
            .map(|node| (node, ColorRole::FocusRing))
            .chain(
                self.nodes
                    .iter()
                    .filter(|node| Some(node.id) == self.selected)
                    .map(|node| (node, ColorRole::Primary)),
            );
        let corner = painter.metric(MetricRole::CornerRadius);
        for (node, role) in outlined {
            let rect = self.rect(node)?;
            let view = self.transform();
            let origin = view.apply(Point::new(rect.x(), rect.y())?)?;
            let rect = Rect::new(
                origin.x(),
                origin.y(),
                rect.width() * view.scale().get(),
                rect.height() * view.scale().get(),
            )?;
            let color = painter.color(role);
            painter.stroke_shape(
                rect,
                Shape::rounded(Length::new(corner * view.scale().get())?),
                Length::new(2.0)?,
                color,
            )?;
        }
        Ok(())
    }

    fn inspect(&self) -> ComponentDetails {
        ComponentDetails {
            properties: [
                (
                    "cable_count".to_owned(),
                    InspectValue::Text(self.cables.len().to_string()),
                ),
                (
                    "highlighted_cables".to_owned(),
                    InspectValue::Text(
                        self.cables
                            .iter()
                            .filter(|c| c.highlighted(self.active_row.as_deref()))
                            .count()
                            .to_string(),
                    ),
                ),
                (
                    "cable_hint".to_owned(),
                    InspectValue::Text(match self.gesture {
                        Gesture::Cable {
                            hint: Some(Ok(text) | Err(text)),
                            ..
                        } => text.to_owned(),
                        _ => String::new(),
                    }),
                ),
                (
                    "selected_module".to_owned(),
                    InspectValue::Text(self.selected.map(card_key).unwrap_or_default()),
                ),
                (
                    "route_modules".to_owned(),
                    InspectValue::Text(
                        self.related
                            .iter()
                            .map(|id| card_key(*id))
                            .collect::<Vec<_>>()
                            .join(" "),
                    ),
                ),
            ]
            .into_iter()
            .collect(),
            semantics: Some(
                Semantics::new(SemanticRole::Group)
                    .name("Patch canvas")
                    .description(
                        "Drag modules; middle-drag to pan; Ctrl/Cmd+wheel to zoom. No audio.",
                    ),
            ),
            ..ComponentDetails::default()
        }
    }
}

mod names;
pub(crate) use names::PatchNames;
mod stockholm;
pub(crate) use stockholm::Surroundings;
