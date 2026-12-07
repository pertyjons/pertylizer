//! A Script's source as its editor checks it, the references it makes, the
//! bindings Studio proposes for them and the edit that applies a draft.
//!
//! A reference such as `flt-1.cutoff` names a module lexically. Only the
//! Script's binding table says which node it reads: a name match is offered as
//! a proposal and never written without the user choosing it.
use crate::document::Error;
use std::collections::{BTreeMap, BTreeSet};
use synth_project_v2::{
    authoring::{
        operations::{GraphTarget, NodeTarget, ProjectOperation},
        parameter_domains,
        parameter_fields::ParameterOwner,
        presentation,
    },
    graph::{GraphDefinition, NodeDefinition},
    identity::NodeId,
    mod_matrix::ModulationParameterLayer,
    script_bindings::{
        ScriptBinding, ScriptBindingTable, ScriptBindingTarget, ScriptModuleInstance,
        ScriptModuleSelector, ScriptParameterAddress, ScriptParameterRepresentation,
    },
    scripts::{ScriptDefinition, ScriptDomain},
    values::{ParameterKey, PortKey},
};

/// The source of a new control Script.
pub(crate) const STARTER: &str = "\
# A control Script. Read a module as name-number.member, such as lfo-1.out,
# and bind each such reference in the Script editor.
param depth = 0.5 [0, 1] \"Depth\"
out1 = depth
";

/// One diagnostic, placed in the source by line and column, both from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Problem {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

/// What compiling a draft found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Check {
    /// Errors and warnings, in source order. A draft with an error has no
    /// parameters or references.
    pub problems: Vec<Problem>,
    pub compiled: bool,
    /// The names its `param` lines declare, in source order.
    pub parameters: Vec<ParameterKey>,
    /// The module references it reads, each once, in selector order.
    pub references: Vec<ScriptModuleSelector>,
}

/// Compiles a draft as the document's declaration reader does for the domain.
pub(crate) fn check(domain: ScriptDomain, text: &str) -> Check {
    let control = domain == ScriptDomain::Control;
    let (program, diagnostics) = synth_script::compile(
        text,
        &synth_script::CompileOptions {
            control_ports: control,
            audio_rate: !control,
            ..Default::default()
        },
    );
    let problems: Vec<Problem> = diagnostics
        .iter()
        .map(|diagnostic| {
            let (line, column) = place(text, diagnostic.span.start);
            Problem {
                line,
                column,
                message: diagnostic.message.clone(),
            }
        })
        .collect();
    let Some(program) = program else {
        return Check {
            problems,
            ..Check::default()
        };
    };
    // A name the document does not take is reported, never skipped: the
    // Script would not run with it.
    let mut problems: Vec<Problem> = problems;
    let reported = problems.len();
    let mut refuse = |spelled: &str, why: String| {
        let (line, column) = text
            .find(spelled)
            .and_then(|at| u32::try_from(at).ok())
            .map_or((1, 1), |at| place(text, at));
        problems.push(Problem {
            line,
            column,
            message: format!("`{spelled}` cannot be stored: {why}"),
        });
    };
    let mut parameters = Vec::new();
    for param in &program.params {
        // The document's declaration reader refuses these, so the card
        // could not read the Script's parameters after Apply.
        if !param.min.is_finite()
            || !param.max.is_finite()
            || !param.default.is_finite()
            || !(param.min..=param.max).contains(&param.default)
        {
            refuse(
                param.name_str,
                "its range must be finite and hold its default".to_owned(),
            );
            continue;
        }
        match ParameterKey::try_from(param.name_str.to_owned()) {
            Ok(key) => parameters.push(key),
            Err(error) => refuse(param.name_str, error.to_string()),
        }
    }
    let mut references = BTreeSet::new();
    for input in &program.inputs {
        let synth_script::compile::SourceInput::Module {
            module,
            instance,
            member,
        } = input
        else {
            continue;
        };
        let spelled = format!("{module}-{instance}.{member}");
        let selector = ParameterKey::try_from(module.clone())
            .and_then(|module| Ok((module, ParameterKey::try_from(member.clone())?)))
            .map_err(|error| error.to_string())
            .and_then(|(module, member)| {
                ScriptModuleSelector::new(module, ScriptModuleInstance::new(*instance), member)
                    .map_err(|error| error.to_string())
            });
        match selector {
            Ok(selector) => {
                references.insert(selector);
            }
            Err(why) => refuse(&spelled, why),
        }
    }
    let refused = problems.len() > reported;
    Check {
        problems,
        compiled: !refused,
        parameters: if refused { Vec::new() } else { parameters },
        references: if refused {
            Vec::new()
        } else {
            references.into_iter().collect()
        },
    }
}

/// The line and column, from 1, of a byte offset; an offset past the end
/// places at the end.
fn place(text: &str, offset: u32) -> (usize, usize) {
    let offset = usize::try_from(offset)
        .unwrap_or(usize::MAX)
        .min(text.len());
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before
        .rsplit('\n')
        .next()
        .map_or(0, |last| last.chars().count())
        + 1;
    (line, column)
}

/// A reference as the source spells it, `flt-1.cutoff`.
pub(crate) fn spelling(selector: &ScriptModuleSelector) -> String {
    format!(
        "{}-{}.{}",
        selector.module().as_str(),
        selector.instance().as_u32(),
        selector.member().as_str()
    )
}

/// The lexical module name a node's type answers to in a Script, `flt`.
pub(crate) fn module_name(definition: &NodeDefinition) -> Option<&'static str> {
    module_name_of(&ParameterOwner::Native(definition).variant().ok()?)
}

/// The lexical module name of a native type name. The native wavetable
/// oscillator is the one type whose name differs from the module type's.
fn module_name_of(variant: &str) -> Option<&'static str> {
    let module = match variant {
        "wavetable_oscillator" => "wavetable_osc",
        other => other,
    };
    serde_json::from_value::<synth_core::ModuleType>(serde_json::Value::String(module.to_owned()))
        .ok()
        .map(|kind| kind.prefix())
}

/// The target a reference reads when its module name and instance are taken
/// to count nodes of that type in graph order, as V1 numbered them: an output
/// of that name, or else a field. None when nothing matches.
pub(crate) fn proposal(
    graph: &GraphDefinition,
    script: NodeId,
    selector: &ScriptModuleSelector,
) -> Option<ScriptBindingTarget> {
    let instance = usize::try_from(selector.instance().as_u32()).ok()?;
    let node = graph
        .nodes
        .iter()
        .filter(|n| n.id != script)
        .filter(|n| module_name(&n.definition) == Some(selector.module().as_str()))
        .nth(instance.checked_sub(1)?)?;
    let variant = ParameterOwner::Native(&node.definition).variant().ok()?;
    let member = selector.member().as_str();
    let output = presentation::ports(&variant)
        .iter()
        .any(|p| p.direction == synth_core::PortDirection::Output && p.key == member);
    if output {
        return Some(ScriptBindingTarget::Signal {
            node: node.id,
            port: PortKey::try_from(member.to_owned()).ok()?,
        });
    }
    parameter_domains::fields(&variant)
        .any(|domain| domain.path.trim_start_matches('/') == member)
        .then(|| parameter(node.id, selector.member().clone()))
}

/// A native field as a binding reads it, normalized as conversion binds V1
/// references.
pub(crate) fn parameter(node: NodeId, key: ParameterKey) -> ScriptBindingTarget {
    ScriptBindingTarget::Parameter {
        address: ScriptParameterAddress::Native {
            node,
            parameter: key,
        },
        layer: ModulationParameterLayer::Base,
        representation: ScriptParameterRepresentation::NormalizedDescriptor,
    }
}

/// The operations that make a Script hold a draft and its bindings: the
/// source, reserving the declared names it has not used before, and the
/// binding table when it changed. A binding the draft no longer uses is kept,
/// as the table holds authored rows.
pub(crate) fn operations(
    graph: &GraphDefinition,
    node: NodeId,
    definition: &ScriptDefinition,
    draft: &str,
    bindings: &BTreeMap<ScriptModuleSelector, ScriptBindingTarget>,
) -> Result<Vec<ProjectOperation>, Error> {
    let check = check(definition.domain(), draft);
    let mut operations = Vec::new();
    if draft != definition.source().as_str() {
        let reserve_names = check
            .parameters
            .into_iter()
            .filter(|name| definition.parameters().get(name).is_none())
            .collect();
        operations.push(ProjectOperation::SetScriptSource {
            graph: GraphTarget::Existing(graph.id),
            node: NodeTarget::Existing(node),
            source: draft.to_owned().into(),
            reserve_names,
        });
    }
    let table = ScriptBindingTable::new(
        bindings
            .iter()
            .map(|(selector, target)| ScriptBinding {
                selector: selector.clone(),
                target: target.clone(),
            })
            .collect(),
    )?;
    if &table != definition.bindings() {
        operations.push(ProjectOperation::SetScriptBindings {
            graph: GraphTarget::Existing(graph.id),
            node: NodeTarget::Existing(node),
            bindings: table,
        });
    }
    Ok(operations)
}

/// A Script's bindings by reference.
pub(crate) fn bound(
    definition: &ScriptDefinition,
) -> BTreeMap<ScriptModuleSelector, ScriptBindingTarget> {
    definition
        .bindings()
        .rows()
        .iter()
        .map(|row| (row.selector.clone(), row.target.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draft_reports_its_problems_by_line_and_its_names_and_references() {
        let broken = check(ScriptDomain::Control, "param depth = 0.5 [0, 1]\nout1 = ");
        assert!(!broken.compiled);
        let first = broken.problems.first().map(|p| p.line);
        assert_eq!(first, Some(2), "{broken:?}");
        let good = check(
            ScriptDomain::Control,
            "param depth = 0.5 [0, 1] \"Depth\"\nsrc c = flt-1.cutoff\nsrc w = lfo-2.out\nout1 = c * w * depth",
        );
        assert!(good.compiled, "{good:?}");
        assert_eq!(
            good.parameters
                .iter()
                .map(ParameterKey::as_str)
                .collect::<Vec<_>>(),
            ["depth"]
        );
        assert_eq!(
            good.references.iter().map(spelling).collect::<Vec<_>>(),
            ["flt-1.cutoff", "lfo-2.out"]
        );
    }

    /// A range the document's declaration reader refuses is reported, so
    /// Apply cannot store a Script whose parameters the card cannot read.
    #[test]
    fn a_parameter_outside_or_without_its_range_is_refused() {
        for source in [
            "param depth = 2 [0, 1]\nout1 = depth",
            "param depth = 0.5 [1, 0]\nout1 = depth",
        ] {
            let checked = check(ScriptDomain::Control, source);
            assert!(!checked.compiled, "{source}: {checked:?}");
            assert!(checked.parameters.is_empty());
            assert!(
                checked
                    .problems
                    .iter()
                    .any(|p| p.message.contains("range must be finite")),
                "{checked:?}"
            );
        }
    }

    /// Every native type with a module type answers to a Script name.
    #[test]
    fn every_native_type_has_a_script_name() {
        let unnamed: Vec<&str> = synth_project_v2::authoring::presentation::modules()
            .map(|module| module.variant)
            .filter(|variant| module_name_of(variant).is_none())
            .collect();
        assert!(unnamed.is_empty(), "{unnamed:?}");
    }

    #[test]
    fn the_starter_compiles_and_declares_its_depth() {
        let starter = check(ScriptDomain::Control, STARTER);
        assert!(
            starter.compiled && starter.problems.is_empty(),
            "{starter:?}"
        );
        assert_eq!(starter.parameters.len(), 1);
    }

    #[test]
    fn places_count_lines_and_characters_from_one() {
        assert_eq!(place("ab\ncdé\nx", 0), (1, 1));
        assert_eq!(place("ab\ncdé\nx", 3), (2, 1));
        assert_eq!(place("ab\ncdé\nx", 8), (3, 1));
        assert_eq!(place("ab", 99), (1, 3));
    }

    #[test]
    fn types_answer_to_their_script_names() {
        let lfo = synth_project_v2::authoring::presentation::lfo::creation_preset()
            .map(|config| serde_json::json!({"lfo": config}));
        let filter = synth_project_v2::authoring::presentation::filter::creation_preset()
            .map(|config| serde_json::json!({"filter": config}));
        for (definition, name) in [(lfo, "lfo"), (filter, "flt")] {
            let definition: NodeDefinition =
                serde_json::from_value(definition.expect("preset")).expect("definition");
            assert_eq!(module_name(&definition), Some(name));
        }
    }
}
