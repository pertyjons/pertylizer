//! A separate drag surface keeps a press from changing the current selection.
use super::*;
use synth_project_v2::identity::InstrumentId;

#[derive(Clone, Copy)]
pub(in crate::app) enum Item {
    Pattern(PatternId),
    Instrument(InstrumentId),
}

#[derive(Clone, Copy)]
pub(in crate::app) struct Transfer {
    pub item: Item,
    pub revision: ProjectRevision,
}

pub(super) struct BrowserRow {
    pub transfer: Transfer,
    pub name: String,
    pub help: String,
    pub usage: Option<String>,
    pub emphasis: Option<pert_ui::Shadow>,
}

impl BrowserRow {
    pub fn build(
        self,
        draggable: bool,
        key: String,
        activate: impl Fn() -> Result<(), RuntimeError> + 'static,
    ) -> Element {
        let selected = self.emphasis.is_some();
        let mut title = Label::new(self.name.clone()).overflow(pert_ui::TextOverflow::Ellipsis);
        if let Some(outline) = self.emphasis {
            title = title
                .color_role(ColorRole::OnSelection)
                .shadow_role(outline, ColorRole::OnSelection);
        }
        let mut labels = vec![title.key("name")];
        if let Some(usage) = self.usage {
            labels.push(
                Label::new(usage)
                    .style(TextStyle::Caption)
                    .color_role(if selected {
                        ColorRole::OnSelection
                    } else {
                        ColorRole::Muted
                    })
                    .overflow(pert_ui::TextOverflow::Ellipsis)
                    .key("usage"),
            );
        }
        let mut parts = Vec::new();
        if draggable {
            parts.push(grip(self.transfer, self.name, selected));
        }
        let select = Element::new(
            "select",
            Select {
                labels,
                selected,
                name: self.help.clone(),
                activate: Box::new(activate),
                input: pert_ui::ActivationState::new(),
            },
        );
        parts.push(
            pert_ui::Tooltip::new(select, self.help)
                .key("help")
                .with_grow(1),
        );
        let row = Row::new(parts)
            .gap(0)
            .align(pert_ui::Align::Stretch)
            .key("line");
        let mut panel = Container::new(row);
        if selected {
            panel = panel.background_role(ColorRole::Selection);
        }
        panel.key(key)
    }
}

struct Select {
    labels: Vec<Element>,
    selected: bool,
    name: String,
    activate: Box<dyn Fn() -> Result<(), RuntimeError>>,
    input: pert_ui::ActivationState,
}

impl Component for Select {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.labels)
    }
    fn reconcile(&mut self, next: Self) -> Option<Invalidation> {
        self.selected = next.selected;
        self.name = next.name;
        self.activate = next.activate;
        Some(Invalidation::Layout)
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.input.set_focused(cx.focused());
        Ok(())
    }
    fn measure(&self, cx: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(
            space.width().unwrap_or_default(),
            cx.metric(pert_ui::MetricRole::ControlHeight),
        )?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let inset = 4_f32.min(size.width() / 2.);
        let available = size.width() - 2. * inset;
        let mut width = available;
        if cx.len() == 2 {
            let usage = cx.measure(1, Constraints::new(None, None)?)?;
            // Leave room for the name when the browser is narrowed.
            let w = if usage.width() + 64. <= available {
                usage.width()
            } else {
                0.
            };
            cx.place(
                1,
                Rect::new(
                    inset + available - w,
                    (size.height() - usage.height()) / 2.,
                    w,
                    usage.height(),
                )?,
            )?;
            if w > 0. {
                width -= w + 4.;
            }
        }
        let title = cx.measure(0, Constraints::new(Some(width), None)?)?;
        cx.place(
            0,
            Rect::new(
                inset,
                (size.height() - title.height()) / 2.,
                width,
                title.height(),
            )?,
        )
    }
    fn hit_test_foreground(&self, _: Point) -> bool {
        true
    }
    fn focusable(&self) -> bool {
        true
    }
    fn hover_changed(&mut self, cx: &mut EventContext, hovered: bool) {
        self.input.set_hovered(hovered);
        cx.invalidate(Invalidation::Paint);
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        if self.input.pointer(cx, event)? {
            (self.activate)()?;
        }
        Ok(pert_ui::ActivationState::pointer_outcome(event.kind()))
    }
    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        keys: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        let control = keys.control_key(event);
        let outcome = self.input.key_outcome(control, cx.modifiers());
        if self.input.keyboard(cx, event, control) {
            (self.activate)()?;
        }
        Ok(outcome)
    }
    fn input_reset(&mut self) {
        self.input.reset();
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let rect = Rect::from_size(p.size());
        if self.input.hovered() || self.input.pressed() {
            p.fill_rect(
                rect,
                p.color(if self.selected {
                    ColorRole::SelectionFocused
                } else {
                    ColorRole::SurfaceHover
                }),
            );
        }
        if self.input.focused() {
            p.focus_ring(rect, Shape::RECTANGLE)?;
        }
        Ok(())
    }
    fn inspect(&self) -> ComponentDetails {
        use pert_ui::{SemanticAction, SemanticRole, Semantics};
        let mut details = ComponentDetails::default();
        details.validation.interactive = true;
        let mut semantics = Semantics::new(SemanticRole::Button)
            .name(self.name.clone())
            .enabled_actions([SemanticAction::Activate]);
        if self.selected {
            semantics = semantics.description("Selected");
        }
        details.semantics = Some(semantics);
        details
    }
}

fn grip(payload: Transfer, name: String, selected: bool) -> Element {
    let item = payload.item;
    let target = match item {
        Item::Pattern(_) => "Drag onto an empty bar in Arrangement",
        Item::Instrument(_) => "Drag onto a track header in Arrangement",
    };
    let content = Element::new(
        "grip",
        Grip {
            payload,
            name,
            armed: None,
            label: Some(
                Container::new(
                    Label::new("≡")
                        .color_role(if selected {
                            ColorRole::OnSelection
                        } else {
                            ColorRole::OnSurface
                        })
                        .key("handle"),
                )
                .padding(5)
                .key("details"),
            ),
        },
    )
    .with_label(target);
    pert_ui::Tooltip::new(content, target).key("drag-help")
}

struct Grip {
    payload: Transfer,
    name: String,
    armed: Option<(Point, Transfer)>,
    label: Option<Element>,
}

impl Component for Grip {
    fn reconcile(&mut self, next: Self) -> Option<Invalidation> {
        // Keep the revision captured on press until that gesture ends.
        self.payload = next.payload;
        self.name = next.name;
        None
    }
    fn take_children(&mut self) -> Vec<Element> {
        self.label.take().into_iter().collect()
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn cursor(&self, _: Point) -> Option<CursorIcon> {
        Some(CursorIcon::Move)
    }
    fn hit_test_foreground(&self, _: Point) -> bool {
        true
    }
    fn input_reset(&mut self) {
        self.armed = None;
    }
    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.input_reset();
        cx.release_pointer();
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        match event.kind() {
            PointerKind::Press(PointerButton::Primary) => {
                cx.capture_pointer()?;
                self.armed = Some((event.position(), self.payload));
            }
            PointerKind::Move => {
                let Some((start, payload)) = self.armed else {
                    return Ok(InputOutcome::Ignored);
                };
                if event.position().distance(start) < DRAG_THRESHOLD {
                    return Ok(InputOutcome::Handled);
                }
                self.armed = None;
                let operations = match payload.item {
                    Item::Pattern(_) => DropOperations::LINK | DropOperations::COPY,
                    Item::Instrument(_) => DropOperations::LINK,
                };
                cx.start_drag(
                    DragPayload::new(payload),
                    operations,
                    DragPreview::element(
                        Container::new(Label::new(self.name.clone()).key("name"))
                            .padding(6)
                            .background_role(ColorRole::SurfaceContainer)
                            .key("preview"),
                    )
                    .hot_spot(Point::new(8., 8.)?),
                )?;
            }
            PointerKind::Release(PointerButton::Primary) if self.armed.take().is_some() => {
                cx.release_pointer()
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        Ok(InputOutcome::Handled)
    }
}
