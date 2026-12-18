//! Patch canvas with project-backed module positions and editing panels.
use super::module_frame::{
    Chrome, ModuleFrame, TITLE_ACTIONS_WIDTH, TITLE_HEIGHT, title_actions_width, title_height,
};
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{GeometryError, ListSelection, Runtime, ViewScale};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use synth_engine_v2::validate::PortDirection;
use synth_project_v2::{
    authoring::operations::GraphConnection,
    graph::GraphEndpoint,
    identity::{EdgeId, GraphId, NodeId},
};

mod positions;
use positions::{CanvasLayout, Card, beside};
pub(crate) use positions::{CanvasMemory, Origin, saved_positions};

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

impl Node {
    fn card(&self) -> Card {
        Card {
            id: self.id,
            position: self.position.get(),
            size: self.size.get(),
        }
    }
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
        tracker: DragTracker,
        id: NodeId,
        start: Point,
        current: Point,
    },
    Pan {
        start: Point,
        preview: ViewTransform,
    },
}

struct Cable {
    from: Endpoint,
    to: Endpoint,
    id: EdgeId,
}

type CableProposal = Result<GraphConnection, &'static str>;
pub(crate) struct PatchCanvas {
    memory: CanvasMemory,
    song: Rc<RefCell<crate::song::Song>>,
    sockets: Vec<(Endpoint, GraphId, GraphEndpoint)>,
    _live: super::module::Live,
    nodes: Vec<Node>,
    children: Vec<Element>,
    selection: ListSelection,
    modules: super::outline::Modules,
    cables: Vec<Cable>,
    navigation: super::outline::ModuleNavigation,
    highlighted: Vec<EdgeId>,
    selected: Option<NodeId>,
    /// The Mod Matrix routes of the patch, as their fields change.
    routes: ReadSignal<Vec<crate::matrix::RouteEnds>>,
    /// The route its matrix card last showed, by matrix and slot.
    shown_route: Signal<Option<(NodeId, synth_project_v2::mod_matrix::ModMatrixPosition)>>,
    /// The cards the shown route joins, while its matrix is selected.
    related: Vec<NodeId>,
    view: ViewTransform,
    gesture: Gesture,
    unplaced: RefCell<Vec<NodeId>>,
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
        if let Some(CanvasLayout { view, cards }) = &*memory.layout.borrow() {
            self.view = *view;
            self.nodes.sort_by_key(|n| {
                cards
                    .iter()
                    .position(|card| card.id == n.id)
                    .unwrap_or(usize::MAX)
            });
            for node in &self.nodes {
                if let Some(card) = cards.iter().find(|card| card.id == node.id) {
                    node.position.set(card.position);
                } else {
                    self.added.borrow_mut().push(node.id);
                }
            }
            self.unplaced.borrow_mut().clear();
        }
        self.memory = memory;
        Ok(())
    }

    fn remember_session(&self) {
        self.memory
            .remember(self.view, self.nodes.iter().map(Node::card));
    }

    pub(crate) fn modules(&self) -> super::outline::Modules {
        self.modules.clone()
    }

    fn transform(&self) -> ViewTransform {
        match self.gesture {
            Gesture::Pan { preview, .. } => preview,
            _ => self.view,
        }
    }

    fn rect(&self, node: &Node) -> Result<Rect, GeometryError> {
        let mut position = node.position.get();
        if let Gesture::Move {
            id, start, current, ..
        } = self.gesture
            && id == node.id
        {
            position = position.offset(current.x() - start.x(), current.y() - start.y())?;
        }
        let size = node.size.get();
        Rect::new(position.x(), position.y(), size.width(), size.height())
    }

    /// Stack only cards without saved positions below the authored layout.
    fn place_missing_cards(&self) -> Result<(), GeometryError> {
        let missing = std::mem::take(&mut *self.unplaced.borrow_mut());
        if missing.is_empty() {
            return Ok(());
        }
        let mut top = self
            .nodes
            .iter()
            .filter(|node| !missing.contains(&node.id))
            .map(|node| node.position.get().y() + node.size.get().height() + 12.)
            .fold(24., f32::max);
        for node in self.nodes.iter().filter(|node| missing.contains(&node.id)) {
            node.position.set(Point::new(24., top)?);
            top += node.size.get().height() + 12.;
        }
        Ok(())
    }

    /// Puts new cards at the top left of the view, each beside the one before
    /// it so that their sockets stay accessible. Cards already there stay put.
    fn place_added_cards(&self) -> Result<(), GeometryError> {
        let added = std::mem::take(&mut *self.added.borrow_mut());
        for id in &added {
            let others = self.nodes.iter().filter(|n| !added.contains(&n.id));
            let spot = beside(self.view, others.map(Node::card))?;
            if let Some(node) = self.nodes.iter().find(|n| n.id == *id) {
                node.position.set(spot);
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
            .apply(socket.offset(rect.x(), rect.y())?)
            .map(Some)
    }

    fn socket_at(&self, local: Point) -> Result<Option<Endpoint>, GeometryError> {
        let point = self.view.invert(local)?;
        for node in self.nodes.iter().rev() {
            if self.rect(node)?.contains(point) {
                for &(ep, _, _) in self.sockets.iter().filter(|(e, _, _)| e.module == node.id) {
                    if let Some(center) = self.endpoint_position(ep)? {
                        let radius = (ports::SOCKET_RADIUS + 4.) * self.view.scale().get();
                        if center.distance(local) <= radius {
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
        let trace = cx.read_paint(&self.navigation.trace.read_only())?;
        self.highlighted = trace
            .filter(|(node, _)| Some(*node) == self.selected)
            .map(|(_, edges)| edges)
            .unwrap_or_default();
        if let Some(node) = cx.read(&self.navigation.locate.read_only())?
            && self.selected == Some(node)
        {
            cx.notifier().request();
        }
        // Keep the session's paint and hit-test order together, including after deselection.
        if let Some(selected) = self.selected
            && self.nodes.last().is_some_and(|node| node.id != selected)
            && let Some(index) = self.nodes.iter().position(|node| node.id == selected)
        {
            self.nodes[index..].rotate_left(1);
            cx.request_layout();
        }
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

    fn deliver_notifications(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        let Some(id) = self.navigation.locate.get()? else {
            return Ok(());
        };
        let Some(node) = self.nodes.iter().find(|node| node.id == id) else {
            return Ok(());
        };
        self.navigation.locate.set(None)?;
        if let Some(size) = cx.size() {
            let card = self.rect(node)?;
            let scale = self.view.scale();
            // Keep the heading accessible even for a card taller than the viewport.
            let offset = |span: f32, start: f32, extent: f32| {
                ((span - extent * scale.get()) / 2.).max(0.) - start * scale.get()
            };
            self.view = ViewTransform::new(
                scale,
                Point::new(
                    offset(size.width(), card.x(), card.width()),
                    offset(size.height(), card.y(), card.height()),
                )?,
            );
            cx.invalidate(Invalidation::Layout);
        }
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
        self.place_missing_cards()?;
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
                self.navigation.trace.set(None)?;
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
                        tracker: DragTracker::new(event.position()),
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
                    Gesture::Move {
                        id,
                        start,
                        mut tracker,
                        ..
                    } => {
                        if tracker.advance(event.position()) == DragStep::Pending {
                            return Ok(InputOutcome::Handled);
                        }
                        Gesture::Move {
                            id,
                            start,
                            tracker,
                            current: self.view.invert(local)?,
                        }
                    }
                    Gesture::Pan { start, .. } => Gesture::Pan {
                        start,
                        preview: ViewTransform::new(
                            self.view.scale(),
                            self.view
                                .offset()
                                .offset(local.x() - start.x(), local.y() - start.y())?,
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
                    Gesture::Move {
                        id, start, current, ..
                    } if button == PointerButton::Primary => {
                        if start != current
                            && let Some(node) = self.nodes.iter().find(|node| node.id == id)
                        {
                            let rect = self.rect(node)?;
                            let position = Point::new(rect.x(), rect.y())?;
                            node.position.set(position);
                            self.remember_session();
                            if let Some(moved) = self.memory.moved.borrow().clone() {
                                cx.defer(move |ui| moved(ui))?;
                            }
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
                        offset.offset(-delta.x(), -delta.y())?,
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
        let highlighted = |c: &Cable| self.highlighted.contains(&c.id);
        // Paint traced cables last so a shared route stays visible.
        for cable in self
            .cables
            .iter()
            .filter(|c| !highlighted(c))
            .chain(self.cables.iter().filter(|c| highlighted(c)))
        {
            let (from, to) = (cable.from, cable.to);
            let traced = highlighted(cable);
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
                    Shadow::POPUP,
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
                            .filter(|c| self.highlighted.contains(&c.id))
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
                    .description("Drag modules; middle-drag to pan; Ctrl/Cmd+wheel to zoom."),
            ),
            ..ComponentDetails::default()
        }
    }
}

mod names;
pub(crate) use names::PatchNames;
mod stockholm;
pub(crate) use stockholm::Surroundings;
