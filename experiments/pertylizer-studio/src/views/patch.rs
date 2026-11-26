//! Patch canvas with session-local layout and project-backed editing panels.
use super::module_frame::{ModuleFrame, TITLE_ACTIONS_WIDTH, TITLE_HEIGHT};
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{GeometryError, Label, ListSelection, Runtime, TreeSource, ViewScale};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};
use synth_engine_v2::ir::SignalDomain;
use synth_engine_v2::validate::PortDirection;
use synth_project_v2::{
    authoring::operations::GraphConnection, graph::GraphEndpoint, identity::GraphId,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DemoModule {
    Oscillator,
    Filter,
    Amplifier,
    Envelope,
    Output,
    Script,
    Project(synth_project_v2::identity::NodeId),
}

impl DemoModule {
    fn key(self) -> String {
        match self {
            Self::Oscillator => "oscillator",
            Self::Filter => "filter",
            Self::Amplifier => "amplifier",
            Self::Envelope => "envelope",
            Self::Script => "script",
            Self::Output => "output",
            Self::Project(id) => return format!("node-{}", id.as_u64()),
        }
        .to_owned()
    }

    fn preview_parameters(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Oscillator => &[("waveform", "Waveform: Saw"), ("tune", "Tune: 0 st")],
            Self::Amplifier => &[("level", "Level: -6 dB")],
            Self::Envelope => &[
                ("attack", "Attack: 20 ms"),
                ("decay", "Decay: 180 ms"),
                ("sustain", "Sustain: 70%"),
                ("release", "Release: 400 ms"),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
struct Endpoint {
    module: DemoModule,
    port: Port,
}

impl Endpoint {
    const fn new(module: DemoModule, port: Port) -> Self {
        Self { module, port }
    }
}

// Only the fixed example connections. Script parameter reads have their own binding.
const CABLES: [(Endpoint, Endpoint); 4] = [
    (
        Endpoint::new(DemoModule::Oscillator, Port::AUDIO_OUT),
        Endpoint::new(DemoModule::Filter, Port::AUDIO_IN),
    ),
    (
        Endpoint::new(DemoModule::Filter, Port::AUDIO_OUT),
        Endpoint::new(DemoModule::Amplifier, Port::AUDIO_IN),
    ),
    (
        Endpoint::new(DemoModule::Amplifier, Port::AUDIO_OUT),
        Endpoint::new(DemoModule::Output, Port::AUDIO_IN),
    ),
    (
        Endpoint::new(DemoModule::Envelope, Port::CONTROL_OUT),
        Endpoint::new(DemoModule::Amplifier, Port::CONTROL_IN),
    ),
];

struct Node {
    id: DemoModule,
    position: Cell<Point>,
    title: String,
    size: Cell<Size>,

    ports: Vec<Port>,
}

fn module_outline(
    nodes: &[Node],
    filter_parameters: Vec<(String, super::outline::OutlineContent)>,
    script_parameters: Vec<(String, super::outline::OutlineContent)>,
) -> super::outline::Outline {
    use DemoModule::*;
    let mut tree = super::outline::Outline::default();
    for group in ["Generators", "Processors", "Modulators", "Outputs"] {
        tree.add("", group, group);
    }
    for node in nodes {
        let group = match node.id {
            Oscillator => "Generators",
            Filter | Amplifier => "Processors",
            Envelope | Script => "Modulators",
            Output => "Outputs",
            Project(_) => continue,
        };
        let module = format!("module-{}", node.id.key());
        tree.add(group, &module, node.title.clone());
        let parameters = format!("{module}/parameters");
        let connections = format!("{module}/connections");
        let properties = format!("{module}/properties");
        tree.add(&module, &parameters, "Parameters");
        tree.add(&module, &connections, "Connections");
        tree.add(&module, &properties, "Properties");
        let fields = match node.id {
            Filter => filter_parameters.as_slice(),
            Script => script_parameters.as_slice(),
            _ => &[],
        };
        for (key, text) in fields {
            tree.add_content(&parameters, &format!("{parameters}/{key}"), text.clone());
        }
        for (key, text) in node.id.preview_parameters() {
            tree.add(&parameters, &format!("{parameters}/{key}"), *text);
        }
        tree.add(
            &properties,
            &format!("{properties}/source"),
            if matches!(node.id, Filter | Script) {
                "Source: V2 project · master effects"
            } else {
                "Source: Studio preview"
            },
        );
        tree.add(
            &properties,
            &format!("{properties}/type"),
            format!("Type: {}", node.title),
        );
        for port in &node.ports {
            tree.add(
                &properties,
                &format!("{properties}/{}", port.key()),
                format!("Port: {}", port.caption()),
            );
        }
        if node.id == Output {
            tree.add(
                &properties,
                &format!("{properties}/channels"),
                "Channels: Stereo",
            );
        }
        for (from, to) in CABLES {
            if node.id != from.module && node.id != to.module {
                continue;
            }
            let key = format!(
                "{connections}/{}-{}-{}-{}",
                from.module.key(),
                from.port.key(),
                to.module.key(),
                to.port.key()
            );
            let label = if from.module == node.id {
                format!(
                    "{} → {} · {}",
                    from.port.caption(),
                    to.module.key(),
                    to.port.caption()
                )
            } else {
                format!(
                    "{} ← {} · {}",
                    to.port.caption(),
                    from.module.key(),
                    from.port.caption()
                )
            };
            tree.add(&connections, &key, label);
        }
        match node.id {
            Script => {
                tree.add(
                    &connections,
                    &format!("{connections}/cutoff"),
                    "Reads Filter · Cutoff",
                );
                tree.add(
                    &connections,
                    &format!("{connections}/depth"),
                    "Automation → Depth",
                );
                tree.add(
                    &properties,
                    &format!("{properties}/domain"),
                    "Domain: Control rate",
                );
            }
            Filter => tree.add(
                &connections,
                &format!("{connections}/script"),
                "Cutoff → YAMS Script",
            ),
            _ => {}
        }
    }
    tree
}

#[derive(Clone, Copy)]
enum Gesture {
    Idle,
    Cable {
        start: Endpoint,
        cursor: Point,
        hint: Option<Result<(), &'static str>>,
    },
    Move {
        id: DemoModule,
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
    // Only modulation of Cutoff participates in the trace experiment.
    cutoff_rows: Option<(String, String, String)>,
}
impl Cable {
    fn highlighted(&self, active: Option<&str>) -> bool {
        self.cutoff_rows
            .as_ref()
            .is_some_and(|(group, row, source)| {
                active == Some(group.as_str())
                    || active == Some(row.as_str())
                    || active == Some(source.as_str())
            })
    }
}

type CableProposal = Result<GraphConnection, &'static str>;
type SubmitCable = Rc<dyn Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError>>;
#[derive(Clone, Default)]
pub(crate) struct CanvasMemory {
    layout: Rc<RefCell<Option<CanvasLayout>>>,
    submit: Rc<RefCell<Option<SubmitCable>>>,
}
impl CanvasMemory {
    pub fn on_connect(
        &self,
        submit: impl Fn(&mut Runtime, CableProposal) -> Result<(), RuntimeError> + 'static,
    ) {
        self.submit.replace(Some(Rc::new(submit)));
    }
}

struct CanvasLayout {
    view: ViewTransform,
    positions: Vec<(DemoModule, Point)>,
}

pub(crate) struct PatchCanvas {
    memory: CanvasMemory,
    song: Option<Rc<RefCell<crate::song::Song>>>,
    sockets: Vec<(Endpoint, GraphId, GraphEndpoint)>,
    _deliveries: super::editing::Deliveries,
    nodes: Vec<Node>,
    children: Vec<Element>,
    selection: ListSelection,
    module_tree: TreeSource,
    cables: Vec<Cable>,
    active_row: Option<String>,
    selected: Option<DemoModule>,
    view: ViewTransform,
    gesture: Gesture,
    place_project_cards: Cell<bool>,
}

impl PatchCanvas {
    pub(crate) fn new(ui: &mut Runtime, selection: ListSelection) -> Result<Self, RuntimeError> {
        use DemoModule::*;
        let panels = super::editing::build(ui)?;
        let mut filter = Some(panels.filter);
        let mut script = Some(panels.script);
        let definitions = [
            (Script, 707.0, 320.0, "YAMS Script"),
            (Oscillator, 40.0, 85.0, "Oscillator"),
            (Filter, 240.0, 85.0, "Filter"),
            (Amplifier, 707.0, 85.0, "Amplifier"),
            (Envelope, 40.0, 384.0, "Envelope"),
            (Output, 935.0, 85.0, "Output"),
        ];
        let nodes = definitions
            .into_iter()
            .map(|(id, x, y, title)| {
                Ok(Node {
                    id,
                    position: Cell::new(Point::new(x, y)?),
                    title: title.into(),
                    size: Cell::new(match id {
                        Script => Size::new(240.0, 278.0)?,
                        Filter => Size::new(396.0, 312.0)?,
                        Amplifier => Size::new(185.0, 220.0)?,
                        Output => Size::new(150.0, 220.0)?,
                        _ => Size::new(180.0, 220.0)?,
                    }),
                    ports: match id {
                        Filter => ports::filter_ports()?,
                        Oscillator => vec![Port::AUDIO_OUT],
                        Amplifier => vec![Port::AUDIO_IN, Port::CONTROL_IN, Port::AUDIO_OUT],
                        Output => vec![Port::AUDIO_IN],
                        Envelope => vec![Port::CONTROL_OUT],
                        Script | Project(_) => Vec::new(),
                    },
                })
            })
            .collect::<Result<Vec<_>, RuntimeError>>()?;
        for (from, to) in CABLES {
            for endpoint in [from, to] {
                if !nodes
                    .iter()
                    .any(|node| node.id == endpoint.module && node.ports.contains(&endpoint.port))
                {
                    return Err(
                        pert_ui::ApplicationError::new(std::io::Error::other(format!(
                            "Unknown example endpoint on {}: {}",
                            endpoint.module.key(),
                            endpoint.port.key()
                        )))
                        .into(),
                    );
                }
            }
        }
        let children = nodes
            .iter()
            .map(|node| {
                Ok(Element::new(
                    node.id.key(),
                    ModuleFrame::new(
                        ui,
                        (selection.clone(), format!("module-{}", node.id.key())),
                        &node.title,
                        match node.id {
                            Filter => filter.take().ok_or(RuntimeError::Unmounted)?,
                            Script => script.take().ok_or(RuntimeError::Unmounted)?,
                            Output => {
                                Element::new("content", Label::new("Stereo\n\nAudio disconnected"))
                            }
                            _ => Element::new(
                                "content",
                                Label::new(
                                    node.id
                                        .preview_parameters()
                                        .iter()
                                        .map(|(_, text)| *text)
                                        .collect::<Vec<_>>()
                                        .join("\n"),
                                ),
                            ),
                        },
                        &node.ports,
                        |port| {
                            CABLES.iter().any(|(from, to)| {
                                [from, to]
                                    .iter()
                                    .any(|e| e.module == node.id && e.port == port)
                            })
                        },
                    )?,
                ))
            })
            .collect::<Result<Vec<_>, RuntimeError>>()?;
        let module_tree = TreeSource::new(module_outline(
            &nodes,
            panels.filter_parameters,
            panels.script_parameters,
        ));
        Ok(Self {
            memory: CanvasMemory::default(),
            sockets: Vec::new(),
            song: None,
            module_tree,
            cables: CABLES
                .iter()
                .map(|&(from, to)| Cable {
                    from,
                    to,
                    cutoff_rows: None,
                })
                .collect(),
            active_row: None,
            _deliveries: panels.deliveries,
            children,
            nodes,
            selection,
            selected: None,
            view: ViewTransform::IDENTITY,
            gesture: Gesture::Idle,
            place_project_cards: Cell::new(false),
        })
    }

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
                    // Keep the sockets of successive additions accessible without moving the first card.
                    let origin = view.invert(Point::new(40., 40.)?)?;
                    let mut x = origin.x();
                    for _ in 0..positions.len() {
                        if !positions
                            .iter()
                            .any(|(_, p)| (p.y() - origin.y()).abs() < 1. && (p.x() - x).abs() < 1.)
                        {
                            break;
                        }
                        x += 380.;
                    }
                    node.position.set(Point::new(x, origin.y())?);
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

    // Preserve authored columns and vertical order when taller cards need space.
    // Only do this on first placement, so dragging remains free.
    fn space_project_cards(&self) -> Result<(), GeometryError> {
        let mut order: Vec<_> = self.nodes.iter().collect();
        order.sort_by(|a, b| {
            let a = a.position.get();
            let b = b.position.get();
            a.y().total_cmp(&b.y()).then(a.x().total_cmp(&b.x()))
        });
        let mut placed: Vec<Rect> = Vec::new();
        for node in order {
            let p = node.position.get();
            let size = node.size.get();
            let mut y = p.y();
            for rect in &placed {
                if p.x() < rect.x() + rect.width() + 12.0 && rect.x() < p.x() + size.width() + 12.0
                {
                    y = y.max(rect.y() + rect.height() + 12.0);
                }
            }
            node.position.set(Point::new(p.x(), y)?);
            placed.push(Rect::new(p.x(), y, size.width(), size.height())?);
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
            .and_then(|key| self.nodes.iter().find(|n| n.id.key() == key).map(|n| n.id));
        if let Some(cable) = self.cables.iter().find(|c| {
            c.cutoff_rows.as_ref().is_some_and(|(_, row, source)| {
                Some(row) == active.as_ref() || Some(source) == active.as_ref()
            })
        }) {
            self.selected = Some(cable.from.module);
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
            .position(|node| node.id.key() == key)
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
        for index in 0..cx.len() {
            let key = cx.measurement().key(index)?;
            if let Some(node) = self.nodes.iter().find(|node| node.id.key() == key)
                && matches!(node.id, DemoModule::Project(_))
            {
                node.size.set(cx.measure(index, Constraints::default())?);
            }
        }
        if self.place_project_cards.get() {
            self.space_project_cards()?;
            self.place_project_cards.set(false);
        }
        self.remember_session();
        for index in 0..cx.len() {
            let key = cx.measurement().key(index)?;
            if let Some(node) = self.nodes.iter().find(|node| node.id.key() == key) {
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
            PointerKind::Press(PointerButton::Primary) if matches!(self.gesture, Gesture::Idle) => {
                let point = self.view.invert(local)?;
                let mut hit = None;
                let mut title_hit = false;
                for node in self.nodes.iter().rev() {
                    if self.rect(node)?.contains(point) {
                        hit = Some(node.id);
                        let rect = self.rect(node)?;
                        title_hit = point.y() < rect.y() + TITLE_HEIGHT
                            && point.x() < rect.x() + rect.width() - TITLE_ACTIONS_WIDTH;
                        break;
                    }
                }
                self.selection
                    .set_active(hit.map(|id| format!("module-{}", id.key())))?;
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
                            self.propose_cable(start, end).and_then(|cable| {
                                self.song
                                    .as_ref()
                                    .ok_or("No editable patch")?
                                    .borrow()
                                    .check_connection(&cable)
                            })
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
            let modulation = from.port.domain == SignalDomain::Control;
            let color = painter.color(if traced {
                ColorRole::FocusRing
            } else if modulation {
                ColorRole::Secondary
            } else {
                ColorRole::Primary
            });
            let middle = if modulation {
                end.x() - (ports::RAIL_WIDTH / 2.0 + 12.0) * view.scale().get()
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
                    (if traced {
                        4.0
                    } else if modulation {
                        1.0
                    } else {
                        2.5
                    }) * view.scale().get(),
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
                let text = painter.text(
                    result.err().unwrap_or("Release to connect"),
                    None,
                    pert_ui::TextStyle::Caption,
                )?;
                let size = text.size();
                let x = (cursor.x() + 10.)
                    .min(painter.size().width() - size.width() - 6.)
                    .max(0.);
                let y = (cursor.y() - size.height() - 6.).max(0.);
                painter.fill_rect(
                    Rect::new(x, y, size.width() + 6., size.height() + 4.)?,
                    painter.color(ColorRole::Surface),
                );
                text.paint(
                    painter,
                    Point::new(x + 3., y + 2.)?,
                    painter.color(ColorRole::OnSurface),
                )?;
            }
        }
        if let Some(node) = self
            .nodes
            .iter()
            .find(|node| Some(node.id) == self.selected)
        {
            let rect = self.rect(node)?;
            let view = self.transform();
            let origin = view.apply(Point::new(rect.x(), rect.y())?)?;
            let rect = Rect::new(
                origin.x(),
                origin.y(),
                rect.width() * view.scale().get(),
                rect.height() * view.scale().get(),
            )?;
            let color = painter.color(ColorRole::Primary);
            painter.stroke_polyline(
                &[
                    Point::new(rect.x(), rect.y())?,
                    Point::new(rect.x() + rect.width(), rect.y())?,
                    Point::new(rect.x() + rect.width(), rect.y() + rect.height())?,
                    Point::new(rect.x(), rect.y() + rect.height())?,
                    Point::new(rect.x(), rect.y())?,
                ],
                StrokeStyle::new(Length::new(2.0)?),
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
                    "selected_module".to_owned(),
                    InspectValue::Text(self.selected.map(|id| id.key()).unwrap_or_default()),
                ),
            ]
            .into_iter()
            .collect(),
            semantics: Some(
                Semantics::new(SemanticRole::Group)
                    .name("Example patch canvas")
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
