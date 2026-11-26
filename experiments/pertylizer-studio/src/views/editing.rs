//! Bind the example project's addresses to retained pert-ui controls.
use super::{knob_cell::KnobRow, outline::OutlineContent};
use crate::example_project::{EditValue, Error, ExampleProject};
use pert_ui::{
    ApplicationError, Capacity, Dynamic, InlineDecimal, Mailbox, parameter::*, prelude::*,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::authoring::presentation::{WidgetHint, filter};
use synth_project_v2::{
    script_bindings::ScriptParameterAddress, scripts::ScriptParameterId, values::ParameterKey,
};

fn choice_option(
    choice: synth_project_v2::authoring::presentation::EditorChoice,
) -> Result<ChoiceOption, ParameterError> {
    let option = ChoiceOption::new(ChoiceId::new(choice.encoded)?, choice.label);
    Ok(match choice.help {
        Some(description) => option.with_description(description),
        None => option,
    })
}

fn app_error(error: Error) -> RuntimeError {
    ApplicationError::from(error).into()
}

#[derive(Default)]
pub(super) struct Deliveries {
    counts: Vec<EditMailbox<i64>>,
    numbers: Vec<EditMailbox<f32>>,
    switches: Vec<EditMailbox<bool>>,
    choices: Vec<EditMailbox<ChoiceId>>,
}

#[derive(Clone)]
enum Owner {
    Lab(Rc<RefCell<ExampleProject>>),
    Song(Rc<RefCell<crate::song::Song>>),
}
struct Editor {
    project: Owner,
    status: Signal<String>,
    bound: Signal<Option<synth_project_v2::values::Frequency>>,
}

type ProposedEdit<T> = (
    RemoteCommit<T>,
    Option<synth_project_v2::authoring::revision::ExpectedRevision>,
);
type EditMailbox<T> = Mailbox<ProposedEdit<T>>;
type RemoteBinding<T> = (Parameter<T>, EditMailbox<T>, Rc<RemoteHost<T>>);

impl Editor {
    fn bind<T: ParameterValue>(
        &self,
        ui: &mut Runtime,
        address: ScriptParameterAddress,
        spec: ParameterSpec<T>,
        initial: T,
        convert: impl Fn(&T) -> Result<EditValue, Error> + 'static,
    ) -> Result<(Parameter<T>, EditMailbox<T>), RuntimeError> {
        let (parameter, delivery, _) = self.bind_with_host(ui, address, spec, initial, convert)?;
        Ok((parameter, delivery))
    }
    fn bind_with_host<T: ParameterValue>(
        &self,
        ui: &mut Runtime,
        address: ScriptParameterAddress,
        spec: ParameterSpec<T>,
        initial: T,
        convert: impl Fn(&T) -> Result<EditValue, Error> + 'static,
    ) -> Result<RemoteBinding<T>, RuntimeError> {
        let project = self.project.clone();
        let status = self.status.clone();
        let bound = self.bound.clone();
        let key = match &address {
            ScriptParameterAddress::Native { parameter, .. } => parameter.as_str().to_owned(),
            ScriptParameterAddress::Script { parameter, .. } => {
                format!("script-{}", parameter.as_u16())
            }
        };
        let object = u128::from(address.node().as_u64());
        let id = match &project {
            Owner::Song(song) => {
                let song = song.borrow();
                let instance = song.core.snapshot().revision().instance();
                let session = u128::from_be_bytes(instance.as_bytes());
                song.binding(ParameterId::new(session, object, key)?)?
            }
            Owner::Lab(_) => ParameterId::new(1, object, key)?,
        };
        let (parameter, host) = ui.remote_parameter(id, spec)?;
        host.resynchronize(initial)?;
        let host = Rc::new(host);
        let responder = host.clone();
        let submitting_owner = project.clone();
        let mailbox = ui.mailbox(
            Capacity::new(1)?,
            move |(request, expected): ProposedEdit<T>| {
                let write = convert(request.value()).and_then(|value| match &project {
                    Owner::Lab(lab) => lab.borrow_mut().write(&address, value),
                    Owner::Song(song) => song.borrow_mut().write_at(
                        expected.ok_or("Missing edit revision")?,
                        &address,
                        value,
                    ),
                });
                let decision = match write {
                    Ok(()) => {
                        status.set(String::new())?;
                        AuthorityResponse::Accepted(request.value().clone())
                    }
                    Err(error) => {
                        status.set(error.to_string())?;
                        AuthorityResponse::Rejected
                    }
                };
                let disposition = responder.respond(&request, decision)?;
                if let Owner::Lab(lab) = &project {
                    bound.set(lab.borrow().bound_cutoff().map_err(app_error)?)?;
                }
                if disposition != ResponseDisposition::Applied {
                    return Err(app_error("Project response lost its UI target".into()));
                }
                Ok(())
            },
        )?;
        let sender = mailbox.sender();
        host.on_submit(move |request| {
            let revision = match &submitting_owner {
                Owner::Song(song) => Some(song.borrow().core.snapshot().revision().expected()),
                Owner::Lab(_) => None,
            };
            sender
                .send((request.clone(), revision))
                .map_err(|e| SinkError::new(SinkErrorKind::Other, format!("{e:?}")))
        })?;
        Ok((parameter, mailbox, host))
    }
}

fn script_order(project: &ExampleProject) -> Result<Vec<ScriptParameterId>, Error> {
    let definition = project.script_definition()?;
    project
        .program()?
        .params
        .iter()
        .map(|p| {
            let key = ParameterKey::try_from(p.name_str.to_owned())?;
            definition
                .parameters()
                .get(&key)
                .ok_or_else(|| "missing Script reservation".into())
        })
        .collect()
}

pub(super) struct Panels {
    pub filter: Element,
    pub script: Element,
    pub deliveries: Deliveries,
    pub filter_parameters: Vec<(String, OutlineContent)>,
    pub script_parameters: Vec<(String, OutlineContent)>,
}

pub(super) fn build(ui: &mut Runtime) -> Result<Panels, RuntimeError> {
    let project = ExampleProject::new().map_err(app_error)?;
    build_for(ui, Rc::new(RefCell::new(project)))
}

fn build_for(ui: &mut Runtime, owner: Rc<RefCell<ExampleProject>>) -> Result<Panels, RuntimeError> {
    let project = owner.borrow();
    let config = project.filter_definition().map_err(app_error)?;
    let filter_node = project.filter;
    let program = project.program().map_err(app_error)?;
    let definition = project.script_definition().map_err(app_error)?;
    let bound = ui.signal(project.bound_cutoff().map_err(app_error)?);
    let script_node = project.script;
    let order = ui.signal(script_order(&project).map_err(app_error)?);
    drop(project);
    let project = owner;
    let status = ui.signal(String::new());
    let editor = Editor {
        project: Owner::Lab(project.clone()),
        status: status.clone(),
        bound: bound.clone(),
    };
    let mut deliveries = Deliveries::default();
    let mut filter_parameters = Vec::new();
    let mut script_parameters = Vec::new();
    let mut filter = filter_widgets(
        ui,
        &editor,
        filter_node,
        &config,
        &mut deliveries,
        &mut filter_parameters,
        None,
    )?;
    let mut controls = BTreeMap::new();
    for decl in program.params {
        let key =
            ParameterKey::try_from(decl.name_str.to_owned()).map_err(|e| app_error(e.into()))?;
        let id = definition
            .parameters()
            .get(&key)
            .ok_or_else(|| app_error("unreserved declaration".into()))?;
        let address = ScriptParameterAddress::Script {
            node: script_node,
            parameter: id,
        };
        let automated = project.borrow().targeted(&address);
        let name = decl.label.unwrap_or_else(|| key.as_str().into());
        let spec = ParameterSpec::new(&name, decl.min, decl.max, decl.default)?;
        let initial = definition
            .parameter_state()
            .value(id)
            .map_or(decl.default, |value| value.as_f32());
        let (control, delivery) = editor.bind(ui, address, spec, initial, |value| {
            Ok(EditValue::Script(
                synth_project_v2::script_parameters::ScriptKnobValue::try_from(*value)?,
            ))
        })?;
        deliveries.numbers.push(delivery);
        let tree_control = control.clone();
        let tree_label = name.clone();
        script_parameters.push((
            format!("param-{}", id.as_u16()),
            OutlineContent::Custom(Rc::new(move || {
                InlineDecimal::for_parameter(tree_control.clone())
                    .label(tree_label.clone())
                    .key("value")
            })),
        ));
        controls.insert(
            id,
            (
                control,
                if automated {
                    format!("{name} · automation")
                } else {
                    name
                },
            ),
        );
    }
    let decimal = pert_ui::NumberFormat::localized_decimal(Default::default(), None, "-0.0000");
    let rows = Dynamic::new(order.read_only(), move |_, order| {
        let rows = order.iter().map(|id| {
            let key = format!("knob-{}", id.as_u16());
            match controls.get(id) {
                Some((control, name)) => InlineDecimal::for_parameter(control.clone())
                    .format(decimal.clone())
                    .label(name.clone())
                    .key(key),
                None => Label::new("Missing Script control").key(key),
            }
        });
        Column::new(rows.collect::<Vec<_>>()).key("rows")
    });
    let source_status = ui.signal(String::new());
    let diagnostic = source_status.clone();
    let source_value = bound.clone();
    let reorder = Button::new("Swap declarations", move |_| {
        let mut project = project.borrow_mut();
        let change = (|| -> Result<_, Error> {
            let reversed = project
                .script_definition()?
                .source()
                .as_str()
                .starts_with("param depth ");
            project.reorder(reversed)?;
            Ok((script_order(&project)?, project.bound_cutoff()?))
        })();
        match change {
            Ok((ids, value)) => {
                order.set(ids)?;
                source_value.set(value)?;
                diagnostic.set(String::new())
            }
            Err(error) => diagnostic.set(format!("Script: {error}")),
        }
    });
    let mut script = vec![rows.key("declarations"), reorder.key("swap")];
    filter.push(
        Label::new(bound.map(|v| {
            if v.is_some() {
                "YAMS Script reads cutoff".to_owned()
            } else {
                String::new()
            }
        })?)
        .key("reader"),
    );
    script.push(
        Label::new(bound.map(|v| {
            v.map_or_else(String::new, |f| {
                format!("Filter cutoff: {:.0} Hz", f.as_hertz().as_f32())
            })
        })?)
        .key("source"),
    );
    script.push(Label::new(source_status.read_only()).key("source-diagnostic"));
    script.push(Label::new(status.read_only()).key("diagnostic"));
    Ok(Panels {
        filter: Column::new(filter).gap(3).key("content"),
        script: Column::new(script).key("content"),
        deliveries,
        filter_parameters,
        script_parameters,
    })
}

pub(super) fn song_filter(
    ui: &mut Runtime,
    owner: Rc<RefCell<crate::song::Song>>,
    node: synth_project_v2::identity::NodeId,
    config: &synth_project_v2::native::FilterDefinition,
    deliveries: &mut Deliveries,
    fields: &mut Vec<(String, OutlineContent)>,
    links: Option<super::outline::CutoffLinks>,
) -> Result<Element, RuntimeError> {
    let status = ui.signal(String::new());
    let editor = Editor {
        project: Owner::Song(owner),
        status: status.clone(),
        bound: ui.signal(None),
    };
    let mut widgets = filter_widgets(ui, &editor, node, config, deliveries, fields, links)?;
    widgets.push(Label::new(status.read_only()).key("diagnostic"));
    Ok(Column::new(widgets).gap(3).key("content"))
}
fn filter_widgets(
    ui: &mut Runtime,
    editor: &Editor,
    filter_node: synth_project_v2::identity::NodeId,
    config: &synth_project_v2::native::FilterDefinition,
    deliveries: &mut Deliveries,
    filter_parameters: &mut Vec<(String, OutlineContent)>,
    links: Option<super::outline::CutoffLinks>,
) -> Result<Vec<Element>, RuntimeError> {
    let mut choices = Vec::new();
    let mut dials = Vec::new();
    let native = |key: &str| -> Result<_, RuntimeError> {
        Ok(ScriptParameterAddress::Native {
            node: filter_node,
            parameter: ParameterKey::try_from(key.to_owned()).map_err(|e| app_error(e.into()))?,
        })
    };
    let preset = filter::creation_preset().map_err(|e| app_error(e.into()))?;
    let defaults = filter::parameters(&preset).map_err(|e| app_error(e.into()))?;
    for (field, default) in filter::parameters(config)
        .map_err(|e| app_error(e.into()))?
        .into_iter()
        .zip(defaults)
    {
        let key = field.key;
        let label = field.label;
        let domain = native_domain("filter", &format!("/{key}")).map_err(app_error)?;
        let help = format!(
            "{label} — {}\n{}",
            field.description,
            crate::filter_controls::help(domain)
        );
        let resolve =
            move |encoded| EditValue::NativeField(crate::song::FieldEdit { key, encoded });
        match field.hint {
            WidgetHint::Dial => {
                let number =
                    |value| serde_json::from_value::<f32>(value).map_err(|e| app_error(e.into()));
                let initial = number(field.value)?;
                let reset = number(default.value)?;
                let spec = numeric_spec(domain, label, initial, reset)?;
                let bipolar = spec.minimum() < 0.0 && spec.maximum() == -spec.minimum();
                let (control, delivery, host) =
                    editor.bind_with_host(ui, native(key)?, spec, initial, move |value| {
                        Ok(resolve(serde_json::to_string(value)?))
                    })?;
                let travel = super::numeric_value::Travel::new(
                    host,
                    synth_project_v2::graph::NodeDefinition::Filter(config.clone()),
                    field.set,
                )
                .with_domain(domain);
                let content = OutlineContent::Expandable {
                    travel: travel.clone(),
                    control: control.clone(),
                    label,
                    unit: domain.display_unit,
                    key: if key == "cutoff" {
                        "tree-cutoff-field"
                    } else {
                        key
                    },
                    links: if key == "cutoff" { links.clone() } else { None },
                };
                filter_parameters.push((
                    key.to_owned(),
                    OutlineContent::Described(help.clone(), Box::new(content)),
                ));
                deliveries.numbers.push(delivery);
                let field_key = if key == "cutoff" { "cutoff-field" } else { key };
                let caption = field.short_label;
                let field = Element::new(
                    field_key,
                    super::numeric_value::NumericValue::with_travel(control.clone(), label, travel)
                        .with_unit(domain.display_unit),
                );
                dials.push(
                    pert_ui::Tooltip::new(
                        super::knob_cell::KnobCell::new(
                            Label::new(caption)
                                .style(pert_ui::TextStyle::Caption)
                                .key("caption"),
                            control,
                            &format!("{key}-knob"),
                            field,
                            bipolar,
                            move |v| format!("{} {}", domain.display_text(v), domain.display_unit),
                        )
                        .with_links(links.as_ref().filter(|_| key == "cutoff"))
                        .key(format!("{key}-cell")),
                        help,
                    )
                    .key(format!("{key}-help")),
                );
            }
            WidgetHint::Choice(items) => {
                let initial = ChoiceId::new(field.value.to_string())?;
                let options = items
                    .into_iter()
                    .map(choice_option)
                    .collect::<Result<Vec<_>, _>>()?;
                let spec = ParameterSpec::choices(
                    label,
                    options,
                    ChoiceId::new(default.value.to_string())?,
                )?;
                let (control, delivery) =
                    editor.bind(ui, native(key)?, spec, initial, move |id| {
                        Ok(resolve(id.as_str().to_owned()))
                    })?;
                filter_parameters.push((
                    key.to_owned(),
                    OutlineContent::Described(
                        help.clone(),
                        Box::new(OutlineContent::Choice(label, control.clone())),
                    ),
                ));
                deliveries.choices.push(delivery);
                choices.push(
                    pert_ui::Tooltip::new(
                        pert_ui::InlineSelect::for_parameter(&*ui, control)
                            .label(field.short_label)
                            .key(key),
                        help,
                    )
                    .key(format!("{key}-help")),
                );
            }
            _ => return Err(app_error("Unsupported Filter widget".into())),
        }
    }
    let mut filter = vec![Row::new(choices).key("choices")];
    let mut dials = dials.into_iter();
    while dials.len() > 0 {
        filter.push(
            KnobRow::<4>::new(dials.by_ref().take(4)).key(format!("filter-row-{}", filter.len())),
        );
    }
    Ok(filter)
}
use synth_project_v2::authoring::parameter_domains::{self, ParameterDomain};

use crate::filter_controls::{native_domain, numeric_spec};
mod mix_controls;
pub(crate) mod native_controls;
pub(super) use mix_controls::mix_panel;
pub(super) use native_controls::complete_panel;

pub(super) struct ModulePanel {
    pub content: Element,
    pub title: pert_ui::TextSource,
    pub fields: Vec<(String, OutlineContent)>,
}

pub(super) fn song_oscillator(
    ui: &mut Runtime,
    owner: Rc<RefCell<crate::song::Song>>,
    node: synth_project_v2::identity::NodeId,
    name: &str,
    osc: &synth_project_v2::graph::OscillatorDefinition,
    deliveries: &mut Deliveries,
) -> Result<ModulePanel, Error> {
    use synth_core::params::Waveform;
    let status = ui.signal(String::new());
    let editor = Editor {
        project: Owner::Song(owner),
        status: status.clone(),
        bound: ui.signal(None),
    };
    let address = |key: &str| -> Result<_, Error> {
        Ok(ScriptParameterAddress::Native {
            node,
            parameter: ParameterKey::try_from(key.to_owned())?,
        })
    };
    let options = Waveform::ALL
        .into_iter()
        .map(|w| {
            Ok(ChoiceOption::new(ChoiceId::new(w.id())?, w.name())
                .with_description(w.description()))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let (wave, mailbox) = editor.bind(
        ui,
        address("waveform")?,
        ParameterSpec::choices("Waveform", options, ChoiceId::new(Waveform::Sine.id())?)?,
        ChoiceId::new(osc.waveform.id())?,
        |choice| {
            Ok(EditValue::Waveform(
                Waveform::from_id(choice.as_str()).ok_or("Unknown oscillator waveform")?,
            ))
        },
    )?;
    deliveries.choices.push(mailbox);
    let name = name.to_owned();
    let title = wave.snapshot().map(move |s| {
        format!(
            "{name} · {}",
            Waveform::from_id(s.base.as_str()).map_or(s.base.as_str(), |wave| wave.name())
        )
    })?;
    let mut controls = Vec::new();
    let mut fields = vec![("waveform", OutlineContent::Choice("Waveform", wave))];
    for (key, field_key, label, initial, reset) in [
        (
            "frequency",
            "frequency-field",
            "Frequency",
            osc.frequency.as_hertz().as_f32(),
            440.0,
        ),
        (
            "pulse_width",
            "pulse-width-field",
            "Pulse width",
            osc.pulse_width.as_normalized().as_f32(),
            0.5,
        ),
    ] {
        let domain = native_domain("oscillator", &format!("/{key}"))?;
        let (control, mailbox, host) = editor.bind_with_host(
            ui,
            address(key)?,
            numeric_spec(domain, label, initial, reset)?,
            initial,
            move |v| {
                Ok(EditValue::RegisteredField {
                    path: domain.path.to_owned(),
                    encoded: serde_json::to_string(v)?,
                })
            },
        )?;
        deliveries.numbers.push(mailbox);
        let travel = super::numeric_value::Travel::registered(
            host,
            synth_project_v2::graph::NodeDefinition::Oscillator(osc.clone()),
            domain,
        );
        fields.push((
            key,
            OutlineContent::Expandable {
                control: control.clone(),
                label,
                unit: domain.display_unit,
                key: field_key,
                links: None,
                travel: travel.clone(),
            },
        ));
        controls.push(
            crate::views::knob_cell::KnobCell::new(
                travel.caption(label),
                control.clone(),
                "knob",
                Element::new(
                    field_key,
                    super::numeric_value::NumericValue::with_travel(control, label, travel)
                        .with_unit(domain.display_unit),
                ),
                false,
                move |v| format!("{} {}", domain.display_text(v), domain.display_unit),
            )
            .key(key),
        );
    }
    let mut rows = vec![
        fields[0].1.element(),
        KnobRow::<2>::new(controls).key("dials"),
    ];
    rows.push(Label::new(status.read_only()).key("diagnostic"));
    Ok(ModulePanel {
        content: Column::new(rows).key("content"),
        title: title.into(),
        fields: fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::testing::*;

    #[test]
    fn filter_panel_writes_all_nine_authored_fields() -> Result<(), Box<dyn std::error::Error>> {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(720.0, 480.0, 1.0)?)?;
        let project = Rc::new(RefCell::new(ExampleProject::new().map_err(app_error)?));
        let panels = build_for(&mut ui, project.clone())?;
        let root = ui.mount_tree(panels.filter)?;
        Driver::new(&mut ui).settle()?;
        for key in ["model", "mode"] {
            let field = ui.find_descendant(&root, key)?.ok_or("missing choice")?;
            let select = ui
                .find_descendant(&field, "select")?
                .ok_or("missing dropdown")?;
            ui.focus(&select)?;
            let mut driver = Driver::new(&mut ui);
            driver.key(KeyCode::ArrowDown)?;
            driver.key(KeyCode::ArrowDown)?;
            driver.key(KeyCode::Enter)?;
        }
        for (key, text) in [
            ("cutoff-field", "1950"),
            ("drive", "225"),
            ("morph", "45"),
            ("resonance", "67"),
            ("key_tracking", "31"),
            ("envelope_amount", "-42"),
            ("cutoff_mod", "-85"),
        ] {
            let field = ui
                .find_descendant(&root, key)?
                .ok_or("missing numeric field")?;
            assert_eq!(
                ui.text_command(&field, pert_ui::TextCommand::BeginEdit)?,
                pert_ui::TextCommandOutcome::Handled
            );
            let mut driver = Driver::new(&mut ui);
            driver.settle()?;
            driver.type_text(text)?;
            driver.key(KeyCode::Enter)?;
        }
        let f = project.borrow().filter_definition().map_err(app_error)?;
        assert_eq!(f.model, synth_core::params::FilterModel::Fluid);
        assert_eq!(f.mode, synth_core::params::FilterMode::Highpass);
        assert_eq!(f.cutoff.as_hertz().as_f32(), 1950.0);
        assert_eq!(f.drive.as_gain().as_f32(), 2.25);
        assert_eq!(f.morph.as_normalized().as_f32(), 0.45);
        assert_eq!(f.resonance.as_normalized().as_f32(), 0.67);
        assert_eq!(f.key_tracking.as_normalized().as_f32(), 0.31);
        assert_eq!(f.envelope_amount.as_bipolar().as_f32(), -0.42);
        assert_eq!(f.cutoff_mod.as_bipolar().as_f32(), -0.85);

        let knob = ui
            .find_descendant(&root, "cutoff-knob")?
            .ok_or("cutoff knob")?;
        ui.focus(&knob)?;
        Driver::new(&mut ui).key(KeyCode::Backspace)?;
        let expected = filter::creation_preset()?.cutoff;
        assert_eq!(project.borrow().cutoff().map_err(app_error)?, expected);
        Ok(())
    }

    #[test]
    fn project_refusal_preserves_base_and_later_success_clears_diagnostic() -> Result<(), Error> {
        let mut ui = Runtime::new();
        let project = Rc::new(RefCell::new(ExampleProject::new()?));
        let address = project.borrow().cutoff_address()?;
        let status = ui.signal(String::new());
        let bound = ui.signal(project.borrow().bound_cutoff()?);
        // A deliberately wider control domain exercises refusal at the typed value boundary.
        let spec = ParameterSpec::new("Cutoff", -10.0, 20000.0, 1000.0)?;
        let editor = Editor {
            project: Owner::Lab(project.clone()),
            status: status.clone(),
            bound,
        };
        let convert_address = address.clone();
        let (control, _delivery) = editor.bind(&mut ui, address, spec, 2400.0, move |v| {
            EditValue::from_control(&convert_address, *v)
        })?;
        assert_eq!(control.snapshot().get()?.base, 2400.0);
        let field = ui.mount_tree(InlineDecimal::for_parameter(control.clone()).key("value"))?;
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        for (proposal, expected, refused) in [(-1.0, 2400.0, true), (505.0, 505.0, false)] {
            let revision = control.snapshot().get()?.revision;
            let edit = ui.try_event(&field, |cx| control.begin_edit(cx, revision))??;
            let _submission = edit.commit(proposal)?;
            drop(edit);
            Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
            assert_eq!(control.snapshot().get()?.base, expected);
            assert_eq!(project.borrow().cutoff()?.as_hertz().as_f32(), expected);
            assert_eq!(!status.get()?.is_empty(), refused);
        }
        Ok(())
    }
}
