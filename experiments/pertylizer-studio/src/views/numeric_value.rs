//! A numeric readout with a frameless text draft over the number itself.
use pert_ui::{
    DraftEditor, DraftEditorController, DraftSelection, IntoElement, KeyCode, KeyEvent,
    KeyTransition, KeyboardState, PointerButton, PointerEvent, PointerKind, SemanticRole,
    SemanticValue, Semantics, TextStyle,
    component::*,
    parameter::{EditOutcome, Parameter, Revision},
};

#[derive(Clone)]
pub(super) struct Travel {
    domain: Option<&'static synth_project_v2::authoring::parameter_domains::ParameterDomain>,
    host: std::rc::Rc<pert_ui::parameter::RemoteHost<f32>>,
    accepts: std::rc::Rc<dyn Fn(&str) -> bool>,
}
impl Travel {
    pub fn new(
        host: std::rc::Rc<pert_ui::parameter::RemoteHost<f32>>,
        definition: synth_project_v2::graph::NodeDefinition,
        set: crate::song::FieldSetter,
    ) -> Self {
        Self {
            host,
            domain: None,
            accepts: std::rc::Rc::new(move |v| set(&definition, v).is_ok()),
        }
    }
    pub fn registered(
        host: std::rc::Rc<pert_ui::parameter::RemoteHost<f32>>,
        definition: synth_project_v2::graph::NodeDefinition,
        domain: &'static synth_project_v2::authoring::parameter_domains::ParameterDomain,
    ) -> Self {
        Self {
            host,
            domain: Some(domain),
            accepts: std::rc::Rc::new(move |token| {
                synth_project_v2::authoring::parameter_fields::FieldChange::new(domain.path, token)
                    .and_then(|change| change.apply(&mut definition.clone()))
                    .is_ok()
            }),
        }
    }
    pub fn with_domain(
        mut self,
        domain: &'static synth_project_v2::authoring::parameter_domains::ParameterDomain,
    ) -> Self {
        self.domain = Some(domain);
        self
    }
    pub fn caption(&self, label: &str) -> Element {
        let caption = pert_ui::Label::new(label.to_owned()).key("caption");
        match self.domain {
            Some(domain) => pert_ui::Tooltip::new(caption, crate::filter_controls::help(domain))
                .key("field-help"),
            None => caption,
        }
    }
    fn display_text(&self, value: f32) -> String {
        self.domain
            .map_or_else(|| value.to_string(), |domain| domain.display_text(value))
    }
    fn native_text(&self, text: &str) -> Option<String> {
        let token = if let Some(domain) = self.domain {
            domain.display_token_to_native(text).ok()?
        } else {
            text.to_owned()
        };
        (self.accepts)(&token).then_some(token)
    }
}
pub(super) struct NumericValue {
    parameter: Parameter<f32>,
    travel: Option<Travel>,
    label: &'static str,
    unit: Option<&'static str>,
    draft: DraftEditorController,
    revision: Option<Revision>,
    editor: Option<WidgetId>,
    text: String,
    invalid: bool,
    domain: NumericDomain,
}

#[derive(Clone, Copy)]
pub(super) enum NumericDomain {
    Scalar,
    Seconds,
}

impl NumericDomain {
    fn parse(self, text: &str) -> Option<f32> {
        match self {
            Self::Scalar => text.parse::<f32>().ok().filter(|v| v.is_finite()),
            Self::Seconds => {
                serde_json::from_str::<synth_project_v2::native::AuthoredSeconds>(text)
                    .ok()
                    .map(|time| time.as_seconds().as_f32())
            }
        }
    }
    fn readout(self, value: f32) -> String {
        match self {
            Self::Seconds if value != 0.0 && !(0.001..1_000_000.0).contains(&value.abs()) => {
                format!("{value:e}")
            }
            _ => value.to_string(),
        }
    }
}
impl NumericValue {
    pub(super) fn new(parameter: Parameter<f32>, label: &'static str) -> Self {
        Self {
            parameter,
            travel: None,
            unit: None,
            label,
            draft: DraftEditorController::new(),
            editor: None,
            revision: None,
            text: String::new(),
            invalid: false,
            domain: NumericDomain::Scalar,
        }
    }

    pub(super) fn exact(
        parameter: Parameter<f32>,
        label: &'static str,
        domain: NumericDomain,
    ) -> Self {
        Self {
            domain,
            ..Self::new(parameter, label)
        }
    }

    pub(super) fn with_travel(
        parameter: Parameter<f32>,
        label: &'static str,
        travel: Travel,
    ) -> Self {
        Self {
            travel: Some(travel),
            ..Self::new(parameter, label)
        }
    }

    pub(super) fn with_unit(mut self, unit: &'static str) -> Self {
        self.unit = Some(unit);
        self
    }

    fn begin(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        let current = self.parameter.snapshot().get()?;
        if let Some(editor) = &self.editor {
            self.invalid = false;
            self.revision = Some(current.revision);
            self.draft.begin(
                cx,
                &self.travel.as_ref().map_or_else(
                    || self.domain.readout(current.base),
                    |travel| travel.display_text(current.base),
                ),
                None,
                DraftSelection::All,
            )?;
            cx.request_focus_for(editor)?;
            cx.invalidate(Invalidation::Layout);
        }
        Ok(())
    }
}

impl Component for NumericValue {
    fn take_children(&mut self) -> Vec<Element> {
        vec![Element::new(
            "editor",
            DraftEditor::new(self.draft.clone()).style(TextStyle::Body),
        )]
    }
    fn retain_initial_children(&self) -> bool {
        true
    }
    fn child_visible(&self, _: &str) -> bool {
        self.draft.is_active()
    }
    fn focusable(&self) -> bool {
        !self.draft.is_active()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let snapshot = match self.domain {
            NumericDomain::Seconds => cx.read(&self.parameter.snapshot())?,
            NumericDomain::Scalar => cx.read_paint(&self.parameter.snapshot())?,
        };
        let value = snapshot.preview.unwrap_or(snapshot.base);
        self.text = self.travel.as_ref().map_or_else(
            || self.domain.readout(value),
            |travel| travel.display_text(value),
        );
        if self.draft.is_active() && self.revision.is_some_and(|rev| rev != snapshot.revision) {
            self.draft.end();
        }
        self.editor = cx.children().first().map(|child| child.id().clone());
        Ok(())
    }
    fn measure(&self, cx: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        let minimum = cx.text("00000", None, TextStyle::Body)?.size();
        if matches!(self.domain, NumericDomain::Seconds) {
            let text = cx.text(&self.text, None, TextStyle::Body)?.size();
            return Ok(Size::new(
                minimum.width().max(text.width()),
                minimum.height(),
            )?);
        }
        Ok(minimum)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        if self.draft.is_active() {
            cx.place(0, Rect::from_size(size))?;
        }
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        if !self.draft.is_active() {
            let with_unit;
            let text = if let Some(unit) = self.unit {
                with_unit = format!("{} {unit}", self.text);
                &with_unit
            } else {
                &self.text
            };
            let layout = p.text(text, None, TextStyle::Body)?;
            layout.paint(
                p,
                Point::new(0.0, (p.size().height() - layout.size().height()) / 2.0)?,
                p.color(ColorRole::OnSurface),
            )?;
        } else if self.invalid {
            p.fill_rect(
                Rect::new(0.0, p.size().height() - 1.0, p.size().width(), 1.0)?,
                p.color(ColorRole::Error),
            );
        }
        Ok(())
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        if !self.draft.is_active() && event.kind() == PointerKind::Press(PointerButton::Primary) {
            self.begin(cx)?;
            return Ok(InputOutcome::Handled);
        }
        Ok(InputOutcome::Ignored)
    }
    fn text_command(
        &mut self,
        cx: &mut EventContext,
        command: pert_ui::TextCommand,
    ) -> Result<pert_ui::TextCommandOutcome, RuntimeError> {
        if matches!(command, pert_ui::TextCommand::BeginEdit) {
            self.begin(cx)?;
            Ok(pert_ui::TextCommandOutcome::Handled)
        } else {
            Ok(pert_ui::TextCommandOutcome::NotAnEditor)
        }
    }
    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        _: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.transition != KeyTransition::Pressed {
            return Ok(InputOutcome::Ignored);
        }
        match (self.revision.filter(|_| self.draft.is_active()), event.code) {
            (None, KeyCode::Enter | KeyCode::F2) => self.begin(cx)?,
            (Some(revision), KeyCode::Enter) => {
                let spec = self.parameter.spec()?;
                let draft = self.draft.text();
                let text = draft.trim();
                let token = self
                    .travel
                    .as_ref()
                    .map_or_else(|| Some(text.to_owned()), |t| t.native_text(text));
                let value = token.as_deref().and_then(|t| self.domain.parse(t));
                let mut revision = revision;
                if let (Some(travel), Some(value)) = (&self.travel, value)
                    && spec.validate(&value).is_err()
                    && self.parameter.snapshot().get()?.revision == revision
                {
                    let low = spec.minimum().min(value);
                    let mapping =
                        if low <= 0. && spec.mapping() == pert_ui::ParameterMapping::Logarithmic {
                            pert_ui::ParameterMapping::Linear
                        } else {
                            spec.mapping()
                        };
                    let expanded = pert_ui::ParameterSpec::new(
                        spec.name(),
                        low,
                        spec.maximum().max(value),
                        spec.default_value(),
                    )?
                    .with_mapping(mapping)?;
                    travel.host.local_host().replace_spec(expanded)?;
                    revision = self.parameter.snapshot().get()?.revision;
                }
                let accepted = if let Some(value) = value
                    && self.parameter.spec()?.validate(&value).is_ok()
                {
                    matches!(
                        self.parameter.begin_edit(cx, revision)?.commit(value)?,
                        EditOutcome::Submitted { .. } | EditOutcome::Committed { .. }
                    )
                } else {
                    false
                };
                self.invalid = !accepted;
                if accepted {
                    self.draft.end();
                    cx.request_focus();
                }
            }
            (Some(_), KeyCode::Escape) => {
                self.draft.end();
                cx.request_focus();
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Layout);
        Ok(InputOutcome::Handled)
    }
    fn focus_within_changed(
        &mut self,
        cx: &mut EventContext,
        within: bool,
    ) -> Result<(), RuntimeError> {
        if !within && self.draft.is_active() {
            self.draft.end();
            cx.invalidate(Invalidation::Layout);
        }
        Ok(())
    }
    fn inspect(&self) -> ComponentDetails {
        ComponentDetails {
            semantics: Some(
                Semantics::new(SemanticRole::TextInput)
                    .name(self.label)
                    .value(SemanticValue::Text(self.text.clone()))
                    .invalid(self.draft.is_active() && self.invalid),
            ),
            ..Default::default()
        }
    }
}
