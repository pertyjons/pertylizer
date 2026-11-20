//! Patch canvas with session-local layout and project-backed editing panels.
use super::module_frame::{ModuleFrame, TITLE_ACTIONS_WIDTH, TITLE_HEIGHT};
use super::ports::{self, Port};
use pert_ui::component::*;
use pert_ui::{GeometryError, Label, Runtime, ViewScale};
use synth_engine_v2::ir::SignalDomain;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DemoModule {
    Oscillator,
    Filter,
    Amplifier,
    Envelope,
    Output,
    Script,
}

impl DemoModule {
    fn key(self) -> &'static str {
        match self {
            Self::Oscillator => "oscillator",
            Self::Filter => "filter",
            Self::Amplifier => "amplifier",
            Self::Envelope => "envelope",
            Self::Script => "script",
            Self::Output => "output",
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
    position: Point,
    title: &'static str,
    description: &'static str,
    ports: Vec<Port>,
}

#[derive(Clone, Copy)]
enum Gesture {
    Idle,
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

pub(crate) struct PatchCanvas {
    _deliveries: super::editing::Deliveries,
    nodes: Vec<Node>,
    children: Vec<Element>,
    selected: Option<DemoModule>,
    view: ViewTransform,
    gesture: Gesture,
}

impl PatchCanvas {
    pub(crate) fn new(ui: &mut Runtime) -> Result<Self, RuntimeError> {
        use DemoModule::*;
        let panels = super::editing::build(ui)?;
        let mut filter = Some(panels.filter);
        let mut script = Some(panels.script);
        let definitions = [
            (Script, 707.0, 320.0, "YAMS Script", ""),
            (Oscillator, 40.0, 85.0, "Oscillator", "Saw\nTune: 0 st"),
            (Filter, 240.0, 85.0, "Filter", ""),
            (Amplifier, 707.0, 85.0, "Amplifier", "Level: -6 dB"),
            (
                Envelope,
                40.0,
                384.0,
                "Envelope",
                "Attack: 20 ms\nDecay: 180 ms\nSustain: 70%\nRelease: 400 ms",
            ),
            (
                Output,
                935.0,
                85.0,
                "Output",
                "Stereo\n\nAudio disconnected",
            ),
        ];
        let nodes = definitions
            .into_iter()
            .map(|(id, x, y, title, description)| {
                Ok(Node {
                    id,
                    position: Point::new(x, y)?,
                    title,
                    description,
                    ports: match id {
                        Filter => ports::filter_ports()?,
                        Oscillator => vec![Port::AUDIO_OUT],
                        Amplifier => vec![Port::AUDIO_IN, Port::CONTROL_IN, Port::AUDIO_OUT],
                        Output => vec![Port::AUDIO_IN],
                        Envelope => vec![Port::CONTROL_OUT],
                        Script => Vec::new(),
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
                        node.title,
                        match node.id {
                            Filter => filter.take().ok_or(RuntimeError::Unmounted)?,
                            Script => script.take().ok_or(RuntimeError::Unmounted)?,
                            _ => Element::new("content", Label::new(node.description)),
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
        Ok(Self {
            _deliveries: panels.deliveries,
            children,
            nodes,
            selected: None,
            view: ViewTransform::IDENTITY,
            gesture: Gesture::Idle,
        })
    }

    fn transform(&self) -> ViewTransform {
        match self.gesture {
            Gesture::Pan { preview, .. } => preview,
            _ => self.view,
        }
    }

    fn rect(&self, node: &Node) -> Result<Rect, GeometryError> {
        let mut position = node.position;
        if let Gesture::Move { id, start, current } = self.gesture
            && id == node.id
        {
            position = Point::new(
                position.x() + current.x() - start.x(),
                position.y() + current.y() - start.y(),
            )?;
        }
        let (width, height) = match node.id {
            DemoModule::Script => (240.0, 278.0),
            DemoModule::Filter => (396.0, 296.0),
            DemoModule::Amplifier => (185.0, 220.0),
            DemoModule::Output => (150.0, 220.0),
            _ => (180.0, 220.0),
        };
        Rect::new(position.x(), position.y(), width, height)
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

    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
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
                self.selected = hit;
                cx.request_focus();
                if let Some(id) = hit.filter(|_| title_hit) {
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
                    Gesture::Move { id, .. } if button == PointerButton::Primary => {
                        if let Some(node) = self.nodes.iter().find(|node| node.id == id) {
                            let rect = self.rect(node)?;
                            let position = Point::new(rect.x(), rect.y())?;
                            if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
                                node.position = position;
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
        for (from, to) in CABLES {
            let Some(start) = self.endpoint_position(from)? else {
                continue;
            };
            let Some(end) = self.endpoint_position(to)? else {
                continue;
            };
            let modulation = from.port.domain == SignalDomain::Control;
            let color = painter.color(if modulation {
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
                    (if modulation { 1.0 } else { 2.5 }) * view.scale().get(),
                )?),
                color,
            )?;
        }
        Ok(())
    }

    fn paint_foreground(&self, painter: &mut Painter) -> Result<(), DrawError> {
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
