//! The one path between a control and the document. A control proposes a
//! value, the document accepts or refuses it, and every other control on the
//! same field follows.
use super::field::{Curve, Field, Kind, Travel};
use crate::{
    document::{Error, app_error},
    song::{self, Song},
};
use pert_ui::{Capacity, Mailbox, parameter::*, prelude::*};
use serde_json::Value;
use std::{any::Any, cell::RefCell, rc::Rc};
use synth_project_v2::{authoring::revision::ExpectedRevision, identity::NodeId};

/// Brings a control to a value the document already holds.
pub(crate) type FieldSync = Rc<Follow>;
pub(crate) type Follow = dyn Fn(&Value) -> Result<(), RuntimeError>;

/// Keeps a card's bindings alive with the canvas that shows them.
#[derive(Default)]
pub(crate) struct Live(Vec<Box<dyn Any>>);

impl Live {
    pub(crate) fn keep(&mut self, value: impl Any) {
        self.0.push(Box::new(value));
    }
}

/// The address a binding edits.
#[derive(Clone)]
pub(super) struct Target {
    pub owner: Rc<RefCell<Song>>,
    pub node: NodeId,
    pub path: String,
    pub status: Signal<String>,
}

impl Target {
    /// Whether the document's type for this field takes the token.
    pub fn accepts(&self, token: &str) -> bool {
        self.owner
            .borrow()
            .accepts_module_field(self.node, &self.path, token)
    }

    /// Commits a native token and brings the field's other controls with it.
    pub fn write(&self, expected: ExpectedRevision, token: &str) -> Result<(), Error> {
        let written = self
            .owner
            .borrow_mut()
            .write_module_field(expected, self.node, &self.path, token);
        match written {
            Ok(_) => Ok(self.status.set(String::new())?),
            Err(error) => {
                self.status.set(error.to_string())?;
                Err(error)
            }
        }
    }

    pub fn revision(&self) -> ExpectedRevision {
        self.owner.borrow().core.snapshot().revision().expected()
    }
}

/// How a control's value family appears in the document.
pub(super) trait Scalar: ParameterValue + PartialEq {
    fn token(&self) -> Result<String, Error>;
    fn decode(value: &Value) -> Result<Self, Error>;
    /// The specification extended to hold a value beyond its present ends.
    fn widen(spec: &ParameterSpec<Self>, value: &Self)
    -> Result<ParameterSpec<Self>, RuntimeError>;
}

impl Scalar for f32 {
    fn token(&self) -> Result<String, Error> {
        Ok(serde_json::to_string(self)?)
    }
    fn decode(value: &Value) -> Result<Self, Error> {
        Ok(serde_json::from_value(value.clone())?)
    }
    fn widen(spec: &ParameterSpec<f32>, value: &f32) -> Result<ParameterSpec<f32>, RuntimeError> {
        let low = spec.minimum().min(*value);
        let mapping = if low <= 0. && spec.mapping() == ParameterMapping::Logarithmic {
            ParameterMapping::Linear
        } else {
            spec.mapping()
        };
        Ok(ParameterSpec::new(
            spec.name(),
            low,
            spec.maximum().max(*value),
            spec.default_value(),
        )?
        .with_mapping(mapping)?)
    }
}
impl Scalar for i64 {
    fn token(&self) -> Result<String, Error> {
        Ok(self.to_string())
    }
    fn decode(value: &Value) -> Result<Self, Error> {
        value.as_i64().ok_or_else(|| "Expected an integer".into())
    }
    fn widen(spec: &ParameterSpec<i64>, value: &i64) -> Result<ParameterSpec<i64>, RuntimeError> {
        Ok(ParameterSpec::stepped(
            spec.name(),
            spec.minimum().min(*value),
            spec.maximum().max(*value),
            spec.default_value(),
        )?)
    }
}
impl Scalar for bool {
    fn token(&self) -> Result<String, Error> {
        Ok(self.to_string())
    }
    fn decode(value: &Value) -> Result<Self, Error> {
        value.as_bool().ok_or_else(|| "Expected a switch".into())
    }
    fn widen(spec: &ParameterSpec<bool>, _: &bool) -> Result<ParameterSpec<bool>, RuntimeError> {
        Ok(spec.clone())
    }
}
/// A choice is identified by its native JSON token.
impl Scalar for ChoiceId {
    fn token(&self) -> Result<String, Error> {
        Ok(self.as_str().to_owned())
    }
    fn decode(value: &Value) -> Result<Self, Error> {
        Ok(Self::new(value.to_string())?)
    }
    fn widen(
        spec: &ParameterSpec<ChoiceId>,
        value: &ChoiceId,
    ) -> Result<ParameterSpec<ChoiceId>, RuntimeError> {
        let mut options = spec.options().to_vec();
        options.push(ChoiceOption::new(value.clone(), value.as_str()));
        Ok(ParameterSpec::choices(
            spec.name(),
            options,
            spec.default_value(),
        )?)
    }
}

/// A bound control value and the host that decides what it may become.
pub(super) struct Bound<T: ParameterValue> {
    pub parameter: Parameter<T>,
    pub host: Rc<RemoteHost<T>>,
    /// The specification the control was built with. Widening starts from it,
    /// so values the field has left do not accumulate.
    base: Rc<ParameterSpec<T>>,
    inline_revision: Rc<std::cell::Cell<Option<Revision>>>,
}
impl<T: ParameterValue> Clone for Bound<T> {
    fn clone(&self) -> Self {
        Self {
            parameter: self.parameter.clone(),
            host: self.host.clone(),
            base: self.base.clone(),
            inline_revision: self.inline_revision.clone(),
        }
    }
}
impl<T: Scalar> Bound<T> {
    /// Inline fields require the replacement to include the entire current
    /// range. Check native validity before touching the shared specification.
    pub fn request_range(&self, target: &Target, value: T) -> Result<(), RuntimeError> {
        if target.accepts(&value.token().map_err(app_error)?) {
            let spec = T::widen(&self.parameter.spec()?, &value)?;
            self.host.local_host().replace_spec(spec)?;
            self.inline_revision
                .set(Some(self.parameter.snapshot().get()?.revision));
        }
        Ok(())
    }

    // Only the inline editor needs the union of old and proposed bounds.
    // Once its request settles, retain the original range and the actual value.
    fn finish_range(&self, revision: Revision) -> Result<(), RuntimeError> {
        if self.inline_revision.take() == Some(revision) {
            let value = self.parameter.snapshot().get()?.base;
            let spec = if self.base.validate(&value).is_ok() {
                (*self.base).clone()
            } else {
                T::widen(&self.base, &value)?
            };
            if spec != self.parameter.spec()? {
                self.host.local_host().replace_spec(spec)?;
            }
        }
        Ok(())
    }

    /// Lets the control hold `value` when its present specification refuses it.
    /// The result holds the original specification, the shown value and
    /// `value`, so at most one value the field has left lingers. Narrowing
    /// later would cancel an edit in progress.
    pub fn admit(&self, value: &T) -> Result<(), RuntimeError> {
        let present = self.parameter.spec()?;
        if present.validate(value).is_ok() {
            return Ok(());
        }
        let shown = self.parameter.snapshot().get()?.base;
        let mut spec = (*self.base).clone();
        for value in [&shown, value] {
            if spec.validate(value).is_err() {
                spec = T::widen(&spec, value)?;
            }
        }
        self.host.local_host().replace_spec(spec)
    }
}

type Proposal<T> = (RemoteCommit<T>, Option<ExpectedRevision>);

struct Gesture<T> {
    token: EditToken,
    base: T,
    checked: Option<ExpectedRevision>,
    superseded: bool,
}

impl<T: Scalar> Gesture<T> {
    // Revalidate this field once per revision. An unrelated project edit
    // must not freeze the dial or cause the final submission to be rejected.
    fn expected(&mut self, target: &Target) -> Option<ExpectedRevision> {
        if self.superseded {
            return None;
        }
        let current = target.revision();
        if self.checked != Some(current) {
            let value = target
                .owner
                .borrow()
                .module_values(target.node)
                .and_then(|values| T::decode(values.get(&target.path).ok_or("Unknown field")?));
            if !value.is_ok_and(|value| value == self.base) {
                self.superseded = true;
                return None;
            }
            self.checked = Some(current);
        }
        self.checked
    }
}

/// `suffix` tells apart two controls that edit one field.
pub(super) fn bind<T: Scalar>(
    ui: &mut Runtime,
    target: &Target,
    suffix: &str,
    spec: ParameterSpec<T>,
    initial: T,
    live: &mut Live,
) -> Result<Bound<T>, Error> {
    bind_with_preview(ui, target, suffix, spec, initial, live, None)
}

struct Preview<T> {
    sink: song::DialPreview,
    target: synth_native_render::owned_patch::jobs::LiveParameterTarget,
    convert: fn(&T) -> song::LiveGesture,
}

fn bind_with_preview<T: Scalar>(
    ui: &mut Runtime,
    target: &Target,
    suffix: &str,
    spec: ParameterSpec<T>,
    initial: T,
    live: &mut Live,
    preview: Option<Preview<T>>,
) -> Result<Bound<T>, Error> {
    let key = target.path.trim_start_matches('/').replace('/', ".") + suffix;
    let id = {
        let song = target.owner.borrow();
        let session = u128::from_be_bytes(song.core.snapshot().revision().instance().as_bytes());
        song.binding(ParameterId::new(
            session,
            u128::from(target.node.as_u64()),
            key,
        )?)?
    };
    let base = Rc::new(spec.clone());
    let (parameter, host) = ui.remote_parameter(id, spec)?;
    host.resynchronize(initial)?;
    let host = Rc::new(host);
    let bound = Bound {
        parameter,
        host: host.clone(),
        base,
        inline_revision: Rc::default(),
    };
    let responder = bound.clone();
    let at = target.clone();
    let mailbox: Mailbox<Proposal<T>> = ui.mailbox(
        Capacity::new(1)?,
        move |_: &mut Runtime, (request, expected): Proposal<T>| {
            let accepted = if let Some(expected) = expected {
                request
                    .value()
                    .token()
                    .and_then(|token| at.write(expected, &token))
                    .is_ok()
            } else {
                at.status.set("Field changed during the gesture".into())?;
                false
            };
            let disposition = responder.host.respond(
                &request,
                if accepted {
                    AuthorityResponse::Accepted(request.value().clone())
                } else {
                    AuthorityResponse::Rejected
                },
            )?;
            if disposition != ResponseDisposition::Applied {
                return Err(app_error("Project response lost its UI target".into()));
            }
            responder.finish_range(request.expected_revision())?;
            if accepted {
                song::follow_field(&at.owner, at.node, &at.path).map_err(app_error)?;
            }
            Ok(())
        },
    )?;
    // Preview delivery can also end on Escape, capture loss or host replacement.
    let gesture = Rc::new(RefCell::new(None::<Gesture<T>>));
    if let Some(preview) = preview {
        let active = gesture.clone();
        let finish = preview.sink.clone();
        let finish_target = preview.target.clone();
        let monitor = host.local_host().on_outcome(move |event| {
            if active
                .borrow()
                .as_ref()
                .is_some_and(|edit| edit.token == event.token)
            {
                active.take();
                finish(&finish_target, &event.token, song::LiveGesture::End);
            }
            Ok(())
        })?;
        live.keep(monitor);
        let active = gesture.clone();
        let at = target.clone();
        let preview_target = preview.target;
        host.local_host().on_preview(move |event| {
            let mut active = active.borrow_mut();
            let edit = active.get_or_insert_with(|| Gesture {
                token: event.token.clone(),
                base: event.begin_value.clone(),
                checked: None,
                superseded: false,
            });
            if edit.token == event.token && edit.expected(&at).is_some() {
                (preview.sink)(
                    &preview_target,
                    &event.token,
                    (preview.convert)(&event.value),
                );
            }
            Ok(())
        })?;
    }
    let sender = mailbox.sender();
    let at = target.clone();
    host.on_submit(move |request| {
        let expected = gesture
            .borrow_mut()
            .as_mut()
            .filter(|edit| &edit.token == request.token())
            .map_or_else(|| Some(at.revision()), |edit| edit.expected(&at));
        sender
            .send((request.clone(), expected))
            .map_err(|e| SinkError::new(SinkErrorKind::Other, format!("{e:?}")))
    })?;
    let follower = bound.clone();
    let sync: FieldSync = Rc::new(move |value| {
        let value = T::decode(value).map_err(app_error)?;
        if follower.parameter.snapshot().get()?.base == value {
            return Ok(());
        }
        follower.admit(&value)?;
        follower.host.resynchronize(value)
    });
    target
        .owner
        .borrow()
        .watch_field(target.node, &target.path, &sync);
    live.0.push(Box::new(mailbox));
    live.0.push(Box::new(sync));
    Ok(bound)
}

/// Keeps a follower without a parameter family alive.
pub(super) fn follow(target: &Target, sync: FieldSync, live: &mut Live) {
    target
        .owner
        .borrow()
        .watch_field(target.node, &target.path, &sync);
    live.0.push(Box::new(sync));
}

pub(super) fn dial_spec(
    label: &str,
    travel: &Travel,
    initial: f32,
    reset: f32,
) -> Result<ParameterSpec<f32>, Error> {
    let minimum = travel.minimum.min(initial).min(reset);
    // A progressive dial keeps its scale and holds a typed value beyond it,
    // so the field holds every finite value above its minimum.
    if travel.scale.is_some() {
        return Ok(ParameterSpec::new(label, minimum, f32::MAX, reset)?);
    }
    let maximum = travel.maximum.max(initial).max(reset);
    let mapping = match travel.curve {
        Curve::Logarithmic if minimum > 0. => ParameterMapping::Logarithmic,
        Curve::Quadratic => ParameterMapping::Power(pert_ui::PowerExponent::new(2.)?),
        _ => ParameterMapping::Linear,
    };
    Ok(ParameterSpec::new(label, minimum, maximum, reset)?.with_mapping(mapping)?)
}

/// A field's controls, ready to be shown on a card and in a tree.
#[derive(Clone)]
pub(super) enum Control {
    Dial(Bound<f32>),
    Step(Bound<i64>),
    Switch(Bound<bool>),
    Choice {
        choice: Bound<ChoiceId>,
        exact: Option<Bound<f32>>,
    },
    Reference(
        Signal<String>,
        synth_project_v2::authoring::parameter_domains::grid::Exact,
    ),
}

pub(super) fn control(
    ui: &mut Runtime,
    target: &Target,
    field: &Field,
    live: &mut Live,
) -> Result<Control, Error> {
    let label = &field.label;
    let dial = |ui: &mut Runtime, suffix: &str, travel: &Travel, live: &mut Live| {
        let initial = f32::decode(&field.value)?;
        let spec = dial_spec(label, travel, initial, f32::decode(&field.reset)?)?;
        let preview = if suffix.is_empty() {
            let live_target =
                synth_native_render::owned_patch::jobs::LiveParameterTarget::NodeField {
                    node: target.node,
                    path: target.path.clone(),
                };
            let convert: fn(&f32) -> song::LiveGesture = if target.path == "/cutoff" {
                |value| {
                    synth_core_v2::Hertz::new(*value)
                        .ok()
                        .and_then(|hz| synth_project_v2::values::Frequency::try_from(hz).ok())
                        .and_then(|freq| {
                            synth_native_render::owned_patch::jobs::ParameterValue::new(
                                freq.as_hertz().as_f32(),
                            )
                            .ok()
                        })
                        .map_or(song::LiveGesture::Invalid, song::LiveGesture::Preview)
                }
            } else {
                |value| {
                    synth_native_render::owned_patch::jobs::ParameterValue::new(*value)
                        .map_or(song::LiveGesture::Invalid, song::LiveGesture::Preview)
                }
            };
            target
                .owner
                .borrow()
                .patch_preview(target.node)
                .map(|sink| Preview {
                    sink,
                    target: live_target,
                    convert,
                })
        } else {
            None
        };
        bind_with_preview(ui, target, suffix, spec, initial, live, preview)
    };
    Ok(match &field.kind {
        Kind::Dial(travel) => Control::Dial(dial(ui, "", travel, live)?),
        Kind::Step { minimum, maximum } => {
            let initial = i64::decode(&field.value)?;
            let reset = i64::decode(&field.reset)?;
            let spec = ParameterSpec::stepped(
                label,
                (*minimum).min(initial).min(reset),
                (*maximum).max(initial).max(reset),
                reset,
            )?;
            Control::Step(bind(ui, target, "", spec, initial, live)?)
        }
        Kind::Switch => {
            let spec = ParameterSpec::boolean(label, bool::decode(&field.reset)?)?;
            let initial = bool::decode(&field.value)?;
            let preview = target
                .owner
                .borrow()
                .patch_preview(target.node)
                .map(|sink| Preview {
                    sink,
                    target:
                        synth_native_render::owned_patch::jobs::LiveParameterTarget::NodeField {
                            node: target.node,
                            path: target.path.clone(),
                        },
                    convert: |value: &bool| {
                        let gate = if *value { 1.0 } else { 0.0 };
                        synth_native_render::owned_patch::jobs::ParameterValue::new(gate)
                            .map_or(song::LiveGesture::Invalid, song::LiveGesture::Preview)
                    },
                });
            Control::Switch(bind_with_preview(
                ui, target, "", spec, initial, live, preview,
            )?)
        }
        Kind::Choice {
            options,
            exact,
            groups,
        } => {
            let initial = ChoiceId::decode(&field.value)?;
            let reset = ChoiceId::decode(&field.reset)?;
            let mut items = Vec::new();
            for option in options {
                let item = ChoiceOption::new(ChoiceId::decode(&option.value)?, &option.label);
                let item = match option.help {
                    Some(help) => item.with_description(help),
                    None => item,
                };
                match groups.get(&option.value.to_string()) {
                    Some(group) => items.extend(ChoiceOptionGroup::new(group, [item])),
                    None => items.push(item),
                }
            }
            for value in [&initial, &reset] {
                if !items.iter().any(|item| item.id() == value) {
                    items.push(ChoiceOption::new(value.clone(), value.as_str()));
                }
            }
            let spec = ParameterSpec::choices(label, items, reset)?;
            Control::Choice {
                choice: bind(ui, target, "", spec, initial, live)?,
                exact: exact
                    .as_ref()
                    .map(|travel| dial(ui, ".exact", travel, live))
                    .transpose()?,
            }
        }
        Kind::Reference(kind) => {
            let token = ui.signal(field.value.to_string());
            let shown = token.clone();
            let sync: FieldSync = Rc::new(move |value| shown.set(value.to_string()));
            follow(target, sync, live);
            Control::Reference(token, *kind)
        }
    })
}
