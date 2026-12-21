//! The Script editor: a root Script's source, checked as it is typed, and the
//! binding table that says which node each of its module references reads.
//!
//! Nothing is written until Apply. A reference with no binding is marked, and
//! a name match is offered as a proposal the user confirms.
mod completion;

use super::field::{self, Kind};
use crate::{
    document::Error,
    script::{self, Check},
    views::patch::PatchNames,
};
use pert_ui::{
    Button, Choice, ChoiceGroup, ColorRole, DescribeContext, Dynamic, EventContext, InlineSelect,
    Label, ReadSignal, RuntimeError, TextStyle, Tooltip, prelude::*,
};
use std::{collections::BTreeMap, rc::Rc};
use synth_project_v2::{
    authoring::{parameter_domains, parameter_fields::ParameterOwner, presentation},
    graph::{GraphDefinition, NodeDefinition},
    identity::NodeId,
    script_bindings::{ScriptBindingTarget, ScriptModuleSelector, ScriptParameterAddress},
    values::{ParameterKey, PortKey},
};

/// A draft's bindings, by the reference they bind.
pub(crate) type Bindings = BTreeMap<ScriptModuleSelector, ScriptBindingTarget>;

/// Writes a draft and its bindings.
pub(crate) type Apply = Rc<dyn Fn(&mut EventContext, String, Bindings) -> Result<(), RuntimeError>>;
/// Reads the Script from the document again.
pub(crate) type Revert = Rc<dyn Fn(&mut EventContext) -> Result<(), RuntimeError>>;

/// What the editor's buttons do.
pub(crate) struct Actions {
    pub apply: Apply,
    pub revert: Revert,
}

/// A target the binding menus offer, under its module's heading.
#[derive(Clone, PartialEq)]
struct Offer {
    group: String,
    leaf: String,
    target: ScriptBindingTarget,
}

/// The name match the editor proposes for a reference, only when the menus
/// offer the same target: an output or a dial field. A choice, switch or
/// reference field of the same name is not bindable.
fn offered(
    graph: &GraphDefinition,
    script: NodeId,
    selector: &ScriptModuleSelector,
    offers: &[Offer],
) -> Option<ScriptBindingTarget> {
    script::proposal(graph, script, selector)
        .filter(|target| offers.iter().any(|offer| offer.target == *target))
}

/// The outputs and dial fields of the Script's graph, by module. Other
/// Scripts are not offered: their parameters have no lexical module name.
fn offers(
    graph: &GraphDefinition,
    script: NodeId,
    names: &PatchNames,
) -> Result<Vec<Offer>, Error> {
    let mut offers = Vec::new();
    for node in graph.nodes.iter().filter(|n| n.id != script) {
        if matches!(node.definition, NodeDefinition::Script(_)) {
            continue;
        }
        let group = names.module(node.id)?.to_owned();
        let variant = ParameterOwner::Native(&node.definition).variant()?;
        for port in presentation::ports(&variant).iter().filter(|p| {
            p.direction == synth_project_v2::authoring::presentation::PortDirection::Output
        }) {
            offers.push(Offer {
                group: group.clone(),
                leaf: port.short_name.to_owned(),
                target: ScriptBindingTarget::Signal {
                    node: node.id,
                    port: PortKey::try_from(port.key.to_owned())?,
                },
            });
        }
        let module = presentation::module(&variant);
        for domain in parameter_domains::fields(&variant) {
            let key = domain.path.trim_start_matches('/');
            if key.contains('/') || !matches!(field::kind(domain)?, Kind::Dial(_)) {
                continue;
            }
            let leaf = module
                .and_then(|m| m.field(domain.path))
                .map_or_else(|| field::caption(key), |p| p.text.label.to_owned());
            offers.push(Offer {
                group: group.clone(),
                leaf,
                target: script::parameter(node.id, ParameterKey::try_from(key.to_owned())?),
            });
        }
    }
    Ok(offers)
}

/// A target as a reader sees it: its module and its name there, as a closed
/// binding menu shows it, or its node and member.
fn describe(target: &ScriptBindingTarget, offers: &[Offer], names: &PatchNames) -> String {
    if let Some(offer) = offers.iter().find(|o| &o.target == target) {
        return format!("{} › {}", offer.group, offer.leaf);
    }
    let node = |id: NodeId| {
        names
            .module(id)
            .map_or_else(|_| format!("Node {}", id.as_u64()), str::to_owned)
    };
    match target {
        ScriptBindingTarget::Signal { node: id, port }
        | ScriptBindingTarget::AudioSignal { node: id, port, .. } => {
            format!("{} · {}", node(*id), port.as_str())
        }
        ScriptBindingTarget::Parameter { address, .. } => match address {
            ScriptParameterAddress::Native {
                node: id,
                parameter,
            } => {
                format!("{} · {}", node(*id), parameter.as_str())
            }
            ScriptParameterAddress::Script {
                node: id,
                parameter,
            } => {
                format!("{} · parameter {}", node(*id), parameter.as_u16())
            }
        },
        ScriptBindingTarget::Constant(value) => format!("Constant {}", value.as_f32()),
    }
}

/// Whether the draft reads a reference.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Read,
    /// Bound, but the compiled draft does not read it.
    Unread,
    /// The draft does not compile, so whether it reads the reference is unknown.
    Unknown,
}

#[derive(Clone, PartialEq)]
struct Reference {
    selector: ScriptModuleSelector,
    target: Option<ScriptBindingTarget>,
    used: Use,
}

/// The table's rows: the compiled draft's references, then bindings it does
/// not read. Until the draft compiles, the bindings it holds.
fn references(check: &Check, bindings: &Bindings) -> Vec<Reference> {
    let row = |selector: &ScriptModuleSelector, used| Reference {
        selector: selector.clone(),
        target: bindings.get(selector).cloned(),
        used,
    };
    if !check.compiled {
        return bindings.keys().map(|s| row(s, Use::Unknown)).collect();
    }
    check
        .references
        .iter()
        .map(|s| row(s, Use::Read))
        .chain(
            bindings
                .keys()
                .filter(|s| !check.references.contains(s))
                .map(|s| row(s, Use::Unread)),
        )
        .collect()
}

/// The draft's state in one line per finding.
fn summary(check: &Check, bindings: &Bindings) -> (String, ColorRole) {
    let placed =
        |p: &script::Problem| format!("Line {}, column {}: {}", p.line, p.column, p.message);
    if !check.compiled {
        let mut lines: Vec<String> = check.problems.iter().take(4).map(placed).collect();
        if lines.is_empty() {
            lines.push("The source does not compile.".to_owned());
        }
        if check.problems.len() > 4 {
            lines.push(format!("{} more", check.problems.len() - 4));
        }
        return (lines.join("\n"), ColorRole::Warning);
    }
    let count =
        |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let unbound = check
        .references
        .iter()
        .filter(|s| !bindings.contains_key(*s))
        .count();
    let mut line = format!(
        "Compiles · {} · {}",
        count(check.parameters.len(), "parameter", "parameters"),
        count(check.references.len(), "reference", "references"),
    );
    if unbound > 0 {
        line.push_str(&format!(" · {unbound} unbound"));
    }
    let mut lines = vec![line];
    lines.extend(check.problems.iter().take(4).map(placed));
    let role = if unbound > 0 || !check.problems.is_empty() {
        ColorRole::Warning
    } else {
        ColorRole::Muted
    };
    (lines.join("\n"), role)
}

/// The editor for one root Script of a graph.
pub(crate) fn editor(
    cx: &DescribeContext<'_>,
    graph: &GraphDefinition,
    node: NodeId,
    names: &PatchNames,
    actions: Actions,
) -> Result<Element, Error> {
    let NodeDefinition::Script(definition) = &graph
        .nodes
        .iter()
        .find(|n| n.id == node)
        .ok_or("The Script was removed")?
        .definition
    else {
        return Err("The module is not a Script".into());
    };
    let domain = definition.domain();
    let offers = Rc::new(offers(graph, node, names)?);
    let completion::Source {
        heading,
        field,
        draft,
    } = completion::source(cx, definition, graph, &offers, names.module(node)?)?;
    let bindings = cx.signal(script::bound(definition));
    let checked = draft.map(move |text| script::check(domain, text))?;
    let state = ReadSignal::combine((&checked, &bindings), |(check, bound)| {
        (summary(check, bound), references(check, bound))
    })?;
    let status = state.map(|(status, _)| status.clone())?;
    let rows = state.map(|(_, rows)| rows.clone())?;
    let names = Rc::new(names.clone());
    let graph = Rc::new(graph.clone());
    let table = {
        let (bindings, offers, names) = (bindings.clone(), offers.clone(), names.clone());
        Dynamic::new(rows, move |cx, rows| {
            let built: Result<Vec<Element>, Error> = rows
                .iter()
                .enumerate()
                .map(|(index, reference)| {
                    let proposal = offered(&graph, node, &reference.selector, &offers);
                    row(cx, reference, proposal, &bindings, &offers, &names)
                        .map(|row| pert_ui::Container::new(row).key(format!("reference-{index}")))
                })
                .collect();
            match built {
                Ok(rows) if rows.is_empty() => Label::new("The source reads no module.")
                    .style(TextStyle::Caption)
                    .key("empty"),
                Ok(rows) => Column::new(rows).gap(4).key("rows"),
                Err(error) => Label::new(error.to_string()).key("error"),
            }
        })
    };
    let status = Dynamic::new(status, |_, (text, role)| {
        Label::new(text.clone())
            .style(TextStyle::Caption)
            .color_role(*role)
            .key("text")
    });
    let apply = {
        let (draft, bindings, apply) = (draft.clone(), bindings.clone(), actions.apply.clone());
        Button::new("Apply", move |cx| apply(cx, draft.get()?, bindings.get()?)).key("apply")
    };
    let revert = {
        let revert = actions.revert.clone();
        Button::new("Revert", move |cx| revert(cx)).key("revert")
    };
    Ok(Column::new([
        Label::new(heading).style(TextStyle::Caption).key("heading"),
        field,
        status.key("status"),
        Tooltip::new(
            Label::new("Bindings").style(TextStyle::Caption).key("text"),
            "Each module reference in the source, such as flt-1.cutoff, reads the \
             node its binding names. A reference without one stops the Script \
             from running.",
        )
        .key("bindings-heading"),
        table.key("bindings"),
        Row::new([revert, apply]).gap(8).key("actions"),
    ])
    .gap(8)
    .key("editor"))
}

/// One reference: its spelling and the menu that binds it, with its state
/// beneath.
fn row(
    cx: &DescribeContext<'_>,
    reference: &Reference,
    proposal: Option<ScriptBindingTarget>,
    bindings: &pert_ui::Signal<Bindings>,
    offers: &[Offer],
    names: &PatchNames,
) -> Result<Element, Error> {
    let bind = |target: Option<ScriptBindingTarget>| {
        let (bindings, selector) = (bindings.clone(), reference.selector.clone());
        move |_: &mut EventContext| {
            bindings.update(|map| match &target {
                Some(target) => {
                    map.insert(selector.clone(), target.clone());
                }
                None => {
                    map.remove(&selector);
                }
            })
        }
    };
    // The menu's choices: Unbound, every offer under its module's heading in
    // graph order, and last a target the graph does not offer, kept as bound.
    let kept = reference
        .target
        .clone()
        .filter(|target| !offers.iter().any(|o| &o.target == target));
    let mut choices = vec![Choice::new(0, "Unbound")];
    let mut groups: Vec<(String, Vec<Choice<usize>>)> = Vec::new();
    for (index, offer) in offers.iter().enumerate() {
        let choice = Choice::new(index + 1, offer.leaf.clone());
        match groups.iter_mut().find(|(group, _)| *group == offer.group) {
            Some((_, choices)) => choices.push(choice),
            None => groups.push((offer.group.clone(), vec![choice])),
        }
    }
    choices.extend(
        groups
            .into_iter()
            .flat_map(|(group, choices)| ChoiceGroup::new(group, choices)),
    );
    if let Some(target) = &kept {
        choices.push(Choice::new(
            offers.len() + 1,
            describe(target, offers, names),
        ));
    }
    let current = match &reference.target {
        None => 0,
        Some(target) => offers
            .iter()
            .position(|o| &o.target == target)
            .map_or(offers.len() + 1, |index| index + 1),
    };
    let chosen = {
        let (bindings, selector) = (bindings.clone(), reference.selector.clone());
        let targets: Vec<ScriptBindingTarget> = offers.iter().map(|o| o.target.clone()).collect();
        move |_: &mut EventContext, index: &usize| {
            let target = match index.checked_sub(1) {
                None => None,
                Some(index) => targets.get(index).cloned().or_else(|| kept.clone()),
            };
            bindings.update(|map| match target {
                Some(target) => {
                    map.insert(selector.clone(), target);
                }
                None => {
                    map.remove(&selector);
                }
            })
        }
    };
    let menu = InlineSelect::new(cx, cx.signal(current), choices)?
        .on_change(chosen)
        .key("target");
    let state = match (&reference.target, reference.used, proposal) {
        (None, _, Some(proposal)) => {
            let label = describe(&proposal, offers, names);
            Row::new([
                Label::new("Unbound")
                    .style(TextStyle::Caption)
                    .color_role(ColorRole::Warning)
                    .key("text"),
                Tooltip::new(
                    Button::new(format!("Use {label}"), bind(Some(proposal)))
                        .frameless()
                        .key("button"),
                    "The module of this name and number in the graph.",
                )
                .key("suggest"),
            ])
            .gap(4)
            .key("proposal")
        }
        (None, _, None) => Tooltip::new(
            Label::new("Unbound")
                .style(TextStyle::Caption)
                .color_role(ColorRole::Warning)
                .key("text"),
            "No module of this name and number is in the graph. Choose a target.",
        )
        .key("unbound"),
        (Some(_), Use::Unread, _) => Tooltip::new(
            Label::new("Not in the source")
                .style(TextStyle::Caption)
                .color_role(ColorRole::Muted)
                .key("text"),
            "The binding is kept. Choose Unbound to remove it.",
        )
        .key("unread"),
        (Some(_), Use::Read | Use::Unknown, _) => Label::new("").key("bound"),
    };
    // Each state is its own child, so a row can change state in place.
    let state = pert_ui::Container::new(state).key("state");
    // The state goes beneath the reference and its menu, whose width is that
    // of its longest choice.
    Ok(Column::new([
        Row::new([
            Label::new(script::spelling(&reference.selector))
                .style(TextStyle::Monospace)
                .key("reference"),
            menu,
        ])
        .gap(8)
        .key("line"),
        state,
    ])
    .gap(2)
    .key("row"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_project_v2::values::ParameterKey;

    /// A reference to an LFO's output or rate is proposed; one to its
    /// waveform choice or retrigger switch is not.
    #[test]
    fn only_bindable_targets_are_proposed() -> Result<(), Error> {
        let mut project = crate::song::Song::fixture()?;
        let graph = &mut project["instruments"][0]["patch"]["graph"];
        let lfo = synth_project_v2::authoring::presentation::lfo::creation_preset()
            .map_err(|e| format!("LFO preset: {e:?}"))?;
        graph["nodes"]
            .as_array_mut()
            .ok_or("nodes")?
            .push(serde_json::json!({"id": "60", "description": "", "definition": {"lfo": lfo}}));
        let graph: GraphDefinition = serde_json::from_value(graph.clone())?;
        let names = PatchNames::new(&graph.nodes)?;
        let script: NodeId = serde_json::from_value(serde_json::json!("99"))?;
        let offers = offers(&graph, script, &names)?;
        let proposed = |member: &str| -> Result<bool, Error> {
            let selector = ScriptModuleSelector::new(
                ParameterKey::try_from("lfo".to_owned())?,
                synth_project_v2::script_bindings::ScriptModuleInstance::new(1),
                ParameterKey::try_from(member.to_owned())?,
            )?;
            Ok(offered(&graph, script, &selector, &offers).is_some())
        };
        assert!(proposed("out")?);
        assert!(proposed("rate")?);
        assert!(!proposed("waveform")?);
        assert!(!proposed("retrigger")?);
        let addresses = completion::addresses(&graph, &offers)?;
        use synth_script_v2::completion::{Cursor, Dialect, complete};
        let source = "src v = lfo-1.";
        let members = complete(
            Cursor::new(source, source.len())?,
            Dialect::Control,
            &addresses,
        )
        .items;
        assert!(members.iter().any(|item| item.text == "rate"));
        assert!(members.iter().any(|item| item.text == "out"));
        for member in members {
            assert!(proposed(&member.text)?, "{}", member.text);
        }
        Ok(())
    }
}

#[cfg(test)]
mod editor_tests {
    use super::*;
    use crate::script_tests::{DEPTH, Project};
    use pert_ui::{KeyChord, KeyCode, Runtime, Viewport, testing::Driver};
    use std::cell::RefCell;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn completion_edits_only_the_draft_and_revert_reopens_the_original() -> TestResult {
        exercise_editor(format!("{DEPTH}\nout = depth"), true)
    }

    #[test]
    fn applying_unchanged_plain_text_preserves_crlf() -> TestResult {
        exercise_editor(format!("{DEPTH}\r\nout = depth"), false)
    }

    fn exercise_editor(original: String, edit: bool) -> TestResult {
        let project = Project::with(original.clone()).map_err(|e| e.to_string())?;
        let snapshot = project.song.core.snapshot();
        let graph = snapshot.document().data().master.effects.clone();
        let names = PatchNames::new(&graph.nodes).map_err(|e| e.to_string())?;
        let node = project.script;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(420., 760., 1.)?)?;
        let generation = ui.signal(0);
        let saved = Rc::new(RefCell::new(Vec::new()));
        let received = saved.clone();
        let session = Dynamic::new(generation.read_only(), move |cx, _| {
            let received = received.clone();
            let generation = generation.clone();
            let actions = Actions {
                apply: Rc::new(move |_, draft, bindings| {
                    received.borrow_mut().push((draft, bindings));
                    Ok(())
                }),
                revert: Rc::new(move |_| generation.update(|value| *value += 1)),
            };
            editor(cx, &graph, node, &names, actions).unwrap()
        });
        let root = ui.mount_tree(session.key("session"))?;
        Driver::new(&mut ui).settle()?;
        let find = |ui: &Runtime, key| ui.find_descendant(&root, key).unwrap().unwrap();
        let source = find(&ui, "source");
        let apply = find(&ui, "apply");
        let revert = find(&ui, "revert");
        if !edit {
            Driver::new(&mut ui).click(&apply)?;
            assert_eq!(saved.borrow()[0].0, original);
            return Ok(());
        }
        ui.focus(&source)?;
        let mut driver = Driver::new(&mut ui);
        driver.chord(KeyChord::primary('a'), KeyCode::KeyA)?;
        driver.type_text("src cut = flt-1.cuto")?;
        driver.key(KeyCode::Enter)?;
        driver.type_text("\nparam intensity = 0.5\nout = cut * inten")?;
        driver.key(KeyCode::Enter)?;
        driver.chord(KeyChord::primary('z'), KeyCode::KeyZ)?;
        driver.chord(KeyChord::primary('z').shifted(), KeyCode::KeyZ)?;
        driver.settle()?;
        assert!(saved.borrow().is_empty());
        driver.click(&apply)?;
        let expected = "src cut = flt-1.cutoff\nparam intensity = 0.5\nout = cut * intensity";
        assert_eq!(saved.borrow()[0].0, expected);
        assert_eq!(
            saved.borrow()[0].1,
            script::bound(&project.script(node).map_err(|e| e.to_string())?)
        );
        driver.click(&revert)?;
        driver.settle()?;
        let apply = find(&ui, "apply");
        Driver::new(&mut ui).click(&apply)?;
        assert_eq!(saved.borrow()[1].0, original);
        Ok(())
    }
}
