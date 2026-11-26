//! In-memory project behind the two editable example modules.
use synth_project_v2::authoring::presentation::filter;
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
    values::{Frequency, ParameterKey},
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
    RegisteredField { path: String, encoded: String },
    NativeField(crate::song::FieldEdit),
    EnvelopeTime(synth_project_v2::native::AuthoredSeconds),
    Switch(bool),
    Waveform(synth_core::params::Waveform),
    Script(ScriptKnobValue),
}

impl EditValue {
    pub fn encode(self, address: &ScriptParameterAddress) -> Result<(String, String), Error> {
        let (path, encoded) = match (address, self) {
            (ScriptParameterAddress::Script { parameter, .. }, Self::Script(value)) => (
                format!("/parameters/{}", parameter.as_u16()),
                serde_json::to_string(&value)?,
            ),
            (ScriptParameterAddress::Native { parameter, .. }, edit) => {
                let key = parameter.as_str();
                let path = if let Some(input) = key.strip_prefix("input_") {
                    let index = input
                        .parse::<usize>()?
                        .checked_sub(1)
                        .ok_or("Invalid mixer input")?;
                    format!("/input_levels/{index}")
                } else {
                    format!("/{key}")
                };
                let encoded = match (key, edit) {
                    (
                        _,
                        Self::RegisteredField {
                            path: field,
                            encoded,
                        },
                    ) if field == path => encoded,
                    (key, Self::NativeField(edit)) if key == edit.key => edit.encoded,
                    ("waveform", Self::Waveform(value)) => serde_json::to_string(&value)?,
                    ("attack" | "release" | "decay", Self::EnvelopeTime(value)) => {
                        serde_json::to_string(&value)?
                    }
                    ("cv_bipolar" | "mute" | "limiter_enabled" | "dither", Self::Switch(value)) => {
                        serde_json::to_string(&value)?
                    }
                    _ => return Err("Control value does not match the parameter".into()),
                };
                (path, encoded)
            }
            _ => return Err("Control value does not match the parameter address".into()),
        };
        Ok((path, encoded))
    }

    #[cfg(test)]
    pub fn from_control(address: &ScriptParameterAddress, value: f32) -> Result<Self, Error> {
        match address {
            ScriptParameterAddress::Native { parameter, .. } => {
                let field = filter::parameters(&filter::creation_preset()?)?
                    .into_iter()
                    .find(|f| f.key == parameter.as_str())
                    .ok_or("unknown Filter parameter")?;
                let encoded = serde_json::to_string(&value)?;
                (field.set)(
                    &NodeDefinition::Filter(filter::creation_preset()?),
                    &encoded,
                )?;
                Ok(Self::NativeField(crate::song::FieldEdit {
                    key: field.key,
                    encoded,
                }))
            }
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

pub(crate) fn open_core(
    candidate: synth_project_v2::document::ProjectCandidate,
    assets: CanonicalAssets,
) -> Result<ApplicationCore, Error> {
    thread_local! {
        static REGISTRY: std::cell::RefCell<OpenInstanceRegistry> = std::cell::RefCell::new(OpenInstanceRegistry::new(OpenInstanceCount::new(65_536)));
    }
    let format = synth_project_v2::format::FormatReadLimits::DEFAULT;
    let envelope_bytes = u64::try_from(format.json.bytes.get())?;
    let snapshot_budget = format.total_decoded_bytes.get() + 8 * envelope_bytes;
    let owner = REGISTRY.with_borrow_mut(|registry| registry.open(candidate, assets))?;
    Ok(ApplicationCore::new(
        owner,
        ApplicationLimits {
            operations: OperationCount::new(1),
            document_bytes: DocumentByteCount::new(format.json.bytes.get()),
            history_units: HistoryUnitCount::new(32),
            history_bytes: HistoryByteCount::new(4 * snapshot_budget),
            restoration_bytes: HistoryByteCount::new(snapshot_budget),
            retained_asset_bytes: RetainedAssetByteCount::new(format.total_decoded_bytes.get()),
            preparation_bytes: PreparationByteCount::new(4 * envelope_bytes),
            copy_entities: CopyEntityCount::new(0),
            copy_choices: CopyChoiceCount::new(0),
        },
    )?)
}
pub(crate) fn apply(core: &mut ApplicationCore, operation: ProjectOperation) -> Result<(), Error> {
    apply_notifying(core, operation, None)
}

pub(crate) fn apply_notifying(
    core: &mut ApplicationCore,
    operation: ProjectOperation,
    revision: Option<&pert_ui::Signal<synth_project_v2::authoring::revision::ExpectedRevision>>,
) -> Result<(), Error> {
    // Studio has no undo command. Release previous history before the next edit.
    let retained = core.history_position().get();
    if retained > 0 {
        let _report = core.trim_history(HistoryUnitCount::new(retained))?;
    }
    let prepared = core.prepare(
        core.snapshot().revision().expected(),
        AtomicEdit::single(operation),
    )?;
    publish_notifying(core, prepared, revision)
}

pub(crate) fn publish_notifying(
    core: &mut ApplicationCore,
    prepared: synth_project_v2::authoring::operations::PreparedOperation,
    revision: Option<&pert_ui::Signal<synth_project_v2::authoring::revision::ExpectedRevision>>,
) -> Result<(), Error> {
    match core.reserve(prepared) {
        OperationReservation::Ready(edit) => {
            let result = edit.proposed_result();
            if !result.diagnostics().is_empty() || result.effect() == OperationEffect::Partial {
                return Err(format!("Project edit: {:?}", result.diagnostics()).into());
            }
            if let Some(revision) = revision {
                // Signal invalidations run on the owning UI thread after this
                // call. Failure abandons the reserved edit before publication.
                revision.set(result.result_revision().expected())?;
            }
            let _published = edit.publish();
        }
        OperationReservation::Refused(result) => {
            return Err(format!("Project edit: {:?}", result.diagnostics()).into());
        }
        OperationReservation::Foreign(_) => {
            return Err("Prepared edit belongs to a different project".into());
        }
    }
    Ok(())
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
                definition: NodeDefinition::Filter(filter::creation_preset()?),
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
        let core = open_core(root.candidate, CanonicalAssets::default())?;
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
        apply(
            &mut self.core,
            ProjectOperation::SetScriptSource {
                graph: GraphTarget::Existing(self.graph),
                node: NodeTarget::Existing(self.script),
                source: text.into(),
                reserve_names,
            },
        )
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
        let (path, encoded) = value.encode(address)?;
        let snapshot = self.core.snapshot();
        let (_, _, owner) =
            synth_project_v2::authoring::parameter_fields::nodes(snapshot.document())
                .find(|(_, id, _)| *id == address.node())
                .ok_or("Unknown project node")?;
        let operation = owner.operation(address.node(), &path, &encoded)?;
        apply(&mut self.core, operation)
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
        apply(
            &mut project.core,
            ProjectOperation::AddNode {
                graph: GraphTarget::Existing(project.graph),
                draft: NodeDraft {
                    description: "Second Script".into(),
                    factory: NativeNodeFactory::Script {
                        domain: ScriptDomain::Control,
                        source: "param depth = 0.0\nout1 = depth".to_owned().into(),
                        reserve_names: vec![name.clone()],
                    },
                },
            },
        )?;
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
