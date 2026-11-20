//! In-memory project behind the two editable example modules.
use crate::filter_controls::FilterEdit;
use synth_core::{Gain, Hertz};
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    automation::{AbsoluteTarget, ProjectAutomationLane, TargetOwner},
    conversion::project::prepare_fresh_project_root,
    graph::{GraphNode, NodeDefinition},
    identity::{GraphId, NodeId, ProjectNamespace},
    mod_matrix::ModulationParameterLayer,
    native::FilterDefinition,
    script_bindings::*,
    script_parameters::{ScriptKnobValue, ScriptParameterState},
    scripts::{ScriptDefinition, ScriptDomain},
    values::{Frequency, LinearGain, ParameterKey},
};
use synth_script::{CompileOptions, CompiledProgram};

pub(crate) type Error = Box<dyn std::error::Error + Send + Sync>;

const DEPTH: &str = "param depth = 0.5 [0, 1] \"Depth\"";
const OFFSET: &str = "param offset = 0 [-1, 1] \"Offset\"";

fn source(reversed: bool) -> String {
    let (first, second) = if reversed {
        (OFFSET, DEPTH)
    } else {
        (DEPTH, OFFSET)
    };
    format!("{first}\n{second}\nsrc cut = flt-1.cutoff\nout1 = cut * depth + offset")
}

fn compile(text: &str) -> Result<CompiledProgram, Error> {
    let (program, diagnostics) = synth_script::compile(
        text,
        &CompileOptions {
            control_ports: true,
            ..CompileOptions::default()
        },
    );
    program.ok_or_else(|| format!("YAMS compilation failed: {diagnostics:?}").into())
}

fn names(program: &CompiledProgram) -> Result<Vec<ParameterKey>, Error> {
    program
        .params
        .iter()
        .map(|p| Ok(ParameterKey::try_from(p.name_str.to_owned())?))
        .collect()
}

pub(crate) enum EditValue {
    Filter(FilterEdit),
    Script(ScriptKnobValue),
}

impl EditValue {
    #[cfg(test)]
    pub fn from_control(address: &ScriptParameterAddress, value: f32) -> Result<Self, Error> {
        match address {
            ScriptParameterAddress::Native { .. } => Ok(Self::Filter(FilterEdit::Cutoff(
                Frequency::try_from(Hertz::new(value))?,
            ))),
            ScriptParameterAddress::Script { .. } => {
                Ok(Self::Script(ScriptKnobValue::try_from(value)?))
            }
        }
    }
}

pub(crate) struct ExampleProject {
    core: ApplicationCore,
    graph: GraphId,
    pub filter: NodeId,
    pub script: NodeId,
}

impl ExampleProject {
    pub fn new() -> Result<Self, Error> {
        let mut root =
            prepare_fresh_project_root(ProjectNamespace::from_bytes(*b"studio demo root"))?;
        let filter = root.allocation.allocate()?;
        let script = root.allocation.allocate()?;
        let text = source(false);
        let program = compile(&text)?;
        let cutoff = ParameterKey::try_from("cutoff".to_owned())?;
        let table = ScriptBindingTable::new(vec![ScriptBinding {
            selector: ScriptModuleSelector::new(
                ParameterKey::try_from("flt".to_owned())?,
                ScriptModuleInstance::new(1),
                cutoff.clone(),
            )?,
            target: ScriptBindingTarget::Parameter {
                address: ScriptParameterAddress::Native {
                    node: filter,
                    parameter: cutoff,
                },
                layer: ModulationParameterLayer::Base,
                representation: ScriptParameterRepresentation::Physical,
            },
        }])?;
        let state = ScriptParameterState::empty().reserve(names(&program)?)?;
        let depth = state
            .history()
            .get(&ParameterKey::try_from("depth".to_owned())?)
            .ok_or("missing depth")?;
        let definition = ScriptDefinition::new(
            ScriptDomain::Control,
            text.into(),
            root.allocation.allocate()?,
            state,
            table,
        );
        let master = &mut root.candidate.master;
        let graph = master.effects.id;
        master.effects.nodes.extend([
            GraphNode {
                id: filter,
                description: "Filter".into(),
                definition: NodeDefinition::Filter(FilterDefinition {
                    mode: Default::default(),
                    model: Default::default(),
                    cutoff: Frequency::try_from(Hertz::new(2400.0))?,
                    resonance: 0.24.try_into()?,
                    key_tracking: 0.0.try_into()?,
                    drive: LinearGain::try_from(Gain::UNITY)?,
                    envelope_amount: 0.0.try_into()?,
                    cutoff_mod: 0.0.try_into()?,
                    morph: 0.0.try_into()?,
                }),
            },
            GraphNode {
                id: script,
                description: "YAMS Script".into(),
                definition: NodeDefinition::Script(definition),
            },
        ]);
        master.effect_order.extend([filter, script]);
        root.candidate.automation.push(ProjectAutomationLane {
            id: root.allocation.allocate()?,
            target: AbsoluteTarget {
                owner: TargetOwner::Node(script),
                parameter: depth.into(),
            },
            points: vec![],
        });
        root.candidate.allocation = root.allocation.candidate_snapshot(&root.authority)?;
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(root.candidate, CanonicalAssets::default())?;
        let core = ApplicationCore::new(
            owner,
            ApplicationLimits {
                operations: OperationCount::new(1),
                document_bytes: DocumentByteCount::new(1 << 20),
                history_units: HistoryUnitCount::new(32),
                history_bytes: HistoryByteCount::new(1 << 25),
                restoration_bytes: HistoryByteCount::new(1 << 23),
                retained_asset_bytes: RetainedAssetByteCount::new(0),
                preparation_bytes: PreparationByteCount::new(1 << 22),
                copy_entities: CopyEntityCount::new(0),
                copy_choices: CopyChoiceCount::new(0),
            },
        )?;
        Ok(Self {
            core,
            graph,
            filter,
            script,
        })
    }

    pub fn cutoff_address(&self) -> Result<ScriptParameterAddress, Error> {
        Ok(ScriptParameterAddress::Native {
            node: self.filter,
            parameter: ParameterKey::try_from("cutoff".to_owned())?,
        })
    }

    fn apply(&mut self, operation: ProjectOperation) -> Result<(), Error> {
        // Studio has no undo command. Release previous history before the next edit.
        let retained = self.core.history().len();
        if retained > 0 {
            let _report = self.core.trim_history(HistoryUnitCount::new(retained))?;
        }
        let result = self.core.execute(
            self.core.snapshot().revision().expected(),
            AtomicEdit::single(operation),
        )?;
        if !result.diagnostics().is_empty() || result.effect() == OperationEffect::Partial {
            return Err(format!("Project edit: {:?}", result.diagnostics()).into());
        }
        Ok(())
    }

    fn definition(&self, id: NodeId) -> Result<NodeDefinition, Error> {
        let snapshot = self.core.snapshot();
        let graph = snapshot
            .document()
            .dsp_graph(self.graph)
            .ok_or("missing example graph")?;
        Ok(graph
            .nodes
            .iter()
            .find(|n| n.id == id)
            .ok_or("missing example node")?
            .definition
            .clone())
    }

    pub fn script_definition(&self) -> Result<ScriptDefinition, Error> {
        match self.definition(self.script)? {
            NodeDefinition::Script(script) => Ok(script),
            _ => Err("missing Script definition".into()),
        }
    }

    pub fn program(&self) -> Result<CompiledProgram, Error> {
        compile(self.script_definition()?.source().as_str())
    }

    pub fn targeted(&self, address: &ScriptParameterAddress) -> bool {
        self.core
            .snapshot()
            .document()
            .data()
            .automation
            .iter()
            .any(|lane| {
                lane.target.owner == TargetOwner::Node(address.node())
                    && lane.target.parameter == address.selector()
            })
    }

    pub fn reorder(&mut self, reversed: bool) -> Result<(), Error> {
        let text = source(reversed);
        let reserve_names = names(&compile(&text)?)?;
        self.apply(ProjectOperation::SetScriptSource {
            graph: GraphTarget::Existing(self.graph),
            node: NodeTarget::Existing(self.script),
            source: text.into(),
            reserve_names,
        })
    }

    pub fn filter_definition(&self) -> Result<FilterDefinition, Error> {
        match self.definition(self.filter)? {
            NodeDefinition::Filter(f) => Ok(f),
            _ => Err("missing Filter definition".into()),
        }
    }

    pub fn cutoff(&self) -> Result<Frequency, Error> {
        Ok(self.filter_definition()?.cutoff)
    }

    pub fn bound_cutoff(&self) -> Result<Option<Frequency>, Error> {
        let definition = self.script_definition()?;
        let program = compile(definition.source().as_str())?;
        let address = self.cutoff_address()?;
        for input in definition
            .bindings()
            .resolve_compiled_modules(&program.inputs)?
        {
            if let ScriptBindingTarget::Parameter {
                address: target,
                layer: ModulationParameterLayer::Base,
                representation: ScriptParameterRepresentation::Physical,
            } = input.target
                && *target == address
            {
                return Ok(Some(self.cutoff()?));
            }
        }
        Ok(None)
    }

    pub fn write(
        &mut self,
        address: &ScriptParameterAddress,
        value: EditValue,
    ) -> Result<(), Error> {
        let graph = GraphTarget::Existing(self.graph);
        let node = NodeTarget::Existing(address.node());
        let operation = match (self.definition(address.node())?, address, value) {
            (
                NodeDefinition::Filter(mut filter),
                ScriptParameterAddress::Native { parameter, .. },
                EditValue::Filter(value),
            ) if parameter.as_str() == value.key() => {
                value.apply(&mut filter);
                ProjectOperation::SetNodeConfiguration {
                    graph,
                    node,
                    configuration: NativeNodeFactory::Filter(filter),
                }
            }
            (
                NodeDefinition::Script(script),
                ScriptParameterAddress::Script { parameter, .. },
                EditValue::Script(value),
            ) => {
                let mut values = Vec::new();
                let mut found = false;
                for entry in script.parameters().entries() {
                    let stored = if entry.id == *parameter {
                        found = true;
                        Some(value)
                    } else {
                        script.parameter_state().value(entry.id)
                    };
                    if let Some(value) = stored {
                        values.push(ScriptValue {
                            name: entry.name.clone(),
                            value,
                        });
                    }
                }
                if !found {
                    return Err("unreserved Script parameter".into());
                }
                ProjectOperation::SetScriptValues {
                    graph,
                    node,
                    values,
                }
            }
            _ => return Err("parameter does not belong to this node".into()),
        };
        self.apply(operation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_scripts_can_own_the_same_local_parameter_id() -> Result<(), Error> {
        let mut project = ExampleProject::new()?;
        let name = ParameterKey::try_from("depth".to_owned())?;
        let local = project
            .script_definition()?
            .parameters()
            .get(&name)
            .ok_or("missing depth")?;
        project.apply(ProjectOperation::AddNode {
            graph: GraphTarget::Existing(project.graph),
            draft: NodeDraft {
                description: "Second Script".into(),
                factory: NativeNodeFactory::Script {
                    domain: ScriptDomain::Control,
                    source: "param depth = 0.0\nout1 = depth".to_owned().into(),
                    reserve_names: vec![name.clone()],
                },
            },
        })?;
        let snapshot = project.core.snapshot();
        let second = snapshot
            .document()
            .data()
            .master
            .effects
            .nodes
            .iter()
            .find(|node| {
                node.id != project.script && matches!(node.definition, NodeDefinition::Script(_))
            })
            .ok_or("missing second Script")?
            .id;
        let address = ScriptParameterAddress::Script {
            node: second,
            parameter: local,
        };
        project.write(&address, EditValue::from_control(&address, 0.3)?)?;
        assert!(!project.targeted(&address));
        let NodeDefinition::Script(edited) = project.definition(second)? else {
            return Err("missing Script".into());
        };
        assert_eq!(edited.parameters().get(&name), Some(local));
        assert_eq!(
            edited
                .parameter_state()
                .value(local)
                .ok_or("missing value")?
                .as_f32(),
            0.3
        );
        assert!(
            project
                .script_definition()?
                .parameter_state()
                .value(local)
                .is_none()
        );
        Ok(())
    }

    #[test]
    fn project_edits_preserve_script_targets_and_other_overrides() -> Result<(), Error> {
        let mut project = ExampleProject::new()?;
        let cutoff = project.cutoff_address()?;
        for hz in 1200_u16..=1234 {
            project.write(&cutoff, EditValue::from_control(&cutoff, f32::from(hz))?)?;
        }
        assert_eq!(project.cutoff()?.as_hertz().as_f32(), 1234.0);
        assert!(EditValue::from_control(&cutoff, -1.0).is_err());
        assert_eq!(project.cutoff()?.as_hertz().as_f32(), 1234.0);

        let original = project.script_definition()?;
        let target = |key: &str| -> Result<ScriptParameterAddress, Error> {
            let key = ParameterKey::try_from(key.to_owned())?;
            Ok(ScriptParameterAddress::Script {
                node: project.script,
                parameter: original
                    .parameters()
                    .get(&key)
                    .ok_or("missing reservation")?,
            })
        };
        let depth = target("depth")?;
        let offset = target("offset")?;
        project.write(&depth, EditValue::from_control(&depth, 0.75)?)?;
        project.write(&offset, EditValue::from_control(&offset, -0.25)?)?;
        project.reorder(true)?;
        let edited = project.script_definition()?;
        assert_eq!(original.parameters(), edited.parameters());
        assert_eq!(original.bindings(), edited.bindings());
        assert!(project.targeted(&depth));
        assert!(!project.targeted(&offset));
        let program = project.program()?;
        assert_eq!(
            program
                .params
                .first()
                .ok_or("missing declaration")?
                .name_str,
            "offset"
        );
        assert_eq!(
            edited
                .bindings()
                .resolve_compiled_modules(&program.inputs)?
                .len(),
            1
        );
        for (address, expected) in [(depth, 0.75), (offset, -0.25)] {
            let ScriptParameterAddress::Script { parameter, .. } = address else {
                return Err("expected Script parameter".into());
            };
            assert_eq!(
                edited
                    .parameter_state()
                    .value(parameter)
                    .ok_or("missing override")?
                    .as_f32(),
                expected
            );
        }
        Ok(())
    }
}
