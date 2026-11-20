//! Bind the example project's addresses to retained pert-ui controls.
use crate::example_project::{EditValue, Error, ExampleProject};
use crate::filter_controls::Presentation;
use crate::filter_controls::{CONTROLS, Control};
use pert_ui::{
    ApplicationError, Capacity, Dynamic, InlineDecimal, Mailbox, parameter::*, prelude::*,
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    script_bindings::ScriptParameterAddress, scripts::ScriptParameterId, values::ParameterKey,
};

fn app_error(error: Error) -> RuntimeError {
    ApplicationError::from(error).into()
}

#[derive(Default)]
pub(super) struct Deliveries {
    numbers: Vec<Mailbox<RemoteCommit<f32>>>,
    choices: Vec<Mailbox<RemoteCommit<ChoiceId>>>,
}

struct Editor {
    project: Rc<RefCell<ExampleProject>>,
    status: Signal<String>,
    bound: Signal<Option<synth_project_v2::values::Frequency>>,
}

impl Editor {
    fn bind<T: ParameterValue>(
        &self,
        ui: &mut Runtime,
        address: ScriptParameterAddress,
        spec: ParameterSpec<T>,
        initial: T,
        convert: impl Fn(&T) -> Result<EditValue, Error> + 'static,
    ) -> Result<(Parameter<T>, Mailbox<RemoteCommit<T>>), RuntimeError> {
        let project = self.project.clone();
        let status = self.status.clone();
        let bound = self.bound.clone();
        let key = match &address {
            ScriptParameterAddress::Native { parameter, .. } => parameter.as_str().to_owned(),
            ScriptParameterAddress::Script { parameter, .. } => {
                format!("script-{}", parameter.as_u16())
            }
        };
        let (parameter, host) = ui.remote_parameter(
            ParameterId::new(1, u128::from(address.node().as_u64()), key)?,
            spec,
        )?;
        host.resynchronize(initial)?;
        let host = Rc::new(host);
        let responder = host.clone();
        let mailbox = ui.mailbox(Capacity::new(1)?, move |request: RemoteCommit<T>| {
            let mut project = project.borrow_mut();
            let write = convert(request.value()).and_then(|value| project.write(&address, value));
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
            bound.set(project.bound_cutoff().map_err(app_error)?)?;
            if disposition != ResponseDisposition::Applied {
                return Err(app_error("Project response lost its UI target".into()));
            }
            Ok(())
        })?;
        let sender = mailbox.sender();
        host.on_submit(move |request| {
            sender
                .send(request.clone())
                .map_err(|e| SinkError::new(SinkErrorKind::Other, format!("{e:?}")))
        })?;
        Ok((parameter, mailbox))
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
        project: project.clone(),
        status: status.clone(),
        bound: bound.clone(),
    };
    let mut deliveries = Deliveries::default();
    let mut choices = Vec::new();
    let mut dials = Vec::new();
    let native = |key: &str| -> Result<_, RuntimeError> {
        Ok(ScriptParameterAddress::Native {
            node: filter_node,
            parameter: ParameterKey::try_from(key.to_owned()).map_err(|e| app_error(e.into()))?,
        })
    };
    for descriptor in CONTROLS {
        match descriptor {
            Control::Number(number) => {
                let initial = (number.read)(&config);
                let key = number.key;
                let (control, delivery) = editor.bind(
                    ui,
                    native(key)?,
                    number.spec().map_err(app_error)?,
                    initial,
                    |v| (number.edit)(*v).map(EditValue::Filter),
                )?;
                deliveries.numbers.push(delivery);
                let field_key = if number.presentation == Presentation::Frequency {
                    "cutoff-field"
                } else {
                    key
                };
                let field = InlineDecimal::for_parameter(control.clone())
                    .style(pert_ui::TextStyle::Caption)
                    .unit(number.presentation.unit())
                    .format(number.presentation.format())
                    .step(number.presentation.step())?
                    .key(field_key);
                let caption = if key == "cutoff_mod" {
                    "Cutoff CV"
                } else {
                    number.label
                };
                let bipolar = (number.range.0 < 0.0 && number.range.1 == -number.range.0)
                    .then(|| control.clone());
                let dial = Knob::new(control).key(format!("{key}-knob"));
                dials.push(
                    super::knob_cell::KnobCell::new(
                        Label::new(caption)
                            .style(pert_ui::TextStyle::Caption)
                            .key("caption"),
                        dial,
                        field,
                        bipolar,
                    )
                    .key(format!("{key}-cell")),
                );
            }
            Control::Choice {
                key,
                label,
                options,
                current,
                default,
                edit,
            } => {
                let initial = ChoiceId::new(current(&config))?;
                let spec = ParameterSpec::choices(
                    *label,
                    options().map_err(app_error)?,
                    ChoiceId::new(*default)?,
                )?;
                let (control, delivery) = editor.bind(ui, native(key)?, spec, initial, |id| {
                    edit(id).map(EditValue::Filter)
                })?;
                deliveries.choices.push(delivery);
                choices.push(
                    pert_ui::InlineSelect::for_parameter(&*ui, control)
                        .label(*label)
                        .key(*key),
                );
            }
        }
    }
    let mut filter = vec![Row::new(choices).key("choices")];
    let mut dials = dials.into_iter();
    while dials.len() > 0 {
        filter.push(
            Row::new(dials.by_ref().take(4).collect::<Vec<_>>())
                .gap(0)
                .key(format!("filter-row-{}", filter.len())),
        );
    }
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
    let decimal = pert_ui::NumberFormat::localized_decimal(Default::default(), Some(2), "-0.00");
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
            ("drive", "2.25"),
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
            project: project.clone(),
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
