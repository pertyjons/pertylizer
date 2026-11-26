//! Convert the bundled Stockholm song with the same source reader as the corpus.
#[path = "../../../crates/synth_project_v2/tests/support/project_runtime_conversion_limits.rs"]
mod conversion_limits;

use crate::example_project::Error;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{parameter_fields, revision::ExpectedRevision},
    format::PublicationId,
    identity::{GraphId, NodeId},
};
use synth_project_v2::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount,
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
    format::FormatReadLimits,
    identity::ProjectNamespace,
    json::CanonicalJsonDepth,
};

pub(crate) fn load() -> Result<ValidatedProjectConversion, Error> {
    let capture = SourceCapture::plain(
        include_bytes!("../../../assets/examples/projects/Escape from Stockholm.ptz"),
        CaptureLimits {
            members: SourceMemberCount::new(1),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(16 << 20),
            values: JsonValueCount::new(2_000_000),
            pointers: JsonPointerBytes::new(256 << 20),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )?;
    let mut limits = conversion_limits::limits();
    limits.census.total = ProjectOwnerCount::new(20_000);
    limits.note_owners.notes = LegacyNoteCount::new(100_000);
    limits.note_owners.notes_per_pattern = LegacyNoteCount::new(10_000);
    limits.report.entries = ReportEntries::new(1_000_000);
    limits.report.encoded_bytes = ReportBytes::new(256 << 20);
    limits.report.native_capture_bytes = ReportBytes::new(64 << 20);
    limits.report.native_index_values = JsonValueCount::new(2_000_000);
    limits.report.native_index_pointer_bytes = JsonPointerBytes::new(256 << 20);
    Ok(prepare_project_conversion(
        Arc::new(capture),
        ProjectNamespace::from_bytes(*b"Studio Stockholm"),
        Arc::new(Catalogue::builtin()?),
        limits,
    )?
    .validate()?)
}
pub(crate) use synth_project_v2::authoring::presentation::FieldSetter;

pub(crate) struct FieldEdit {
    pub key: &'static str,
    pub encoded: String,
}

use synth_project_v2::{
    authoring::operations::{GraphConnection, GraphEdit, ProjectOperation},
    document::ProjectCandidate,
    graph::{GraphDefinition, NodeDefinition},
};

pub(crate) struct ConnectionCase {
    pub cable: GraphConnection,
}

pub(crate) fn audio_pair(source: &NodeDefinition, target: &NodeDefinition) -> bool {
    matches!(
        (source, target),
        (NodeDefinition::Oscillator(_), NodeDefinition::Filter(_))
            | (NodeDefinition::Filter(_), NodeDefinition::Amplifier(_))
    )
}

pub(crate) fn audio_cable(
    graph: &GraphDefinition,
    from: synth_project_v2::identity::NodeId,
    to: synth_project_v2::identity::NodeId,
) -> Result<GraphConnection, Error> {
    use synth_project_v2::graph::GraphEndpoint;
    Ok(GraphConnection {
        graph: graph.id,
        from: GraphEndpoint {
            node: from,
            port: "out".to_owned().try_into()?,
        },
        to: GraphEndpoint {
            node: to,
            port: "in".to_owned().try_into()?,
        },
    })
}

pub(crate) fn check_cable(
    graph: &GraphDefinition,
    cable: &GraphConnection,
) -> Result<(), &'static str> {
    if let Some(reason) = connection_limitation(graph, &cable.from, &cable.to) {
        return Err(reason);
    }
    let source = graph
        .nodes
        .iter()
        .find(|n| n.id == cable.from.node)
        .ok_or("Missing source")?;
    let target = graph
        .nodes
        .iter()
        .find(|n| n.id == cable.to.node)
        .ok_or("Missing target")?;
    if cable.from.port.as_str() != "out"
        || cable.to.port.as_str() != "in"
        || !audio_pair(&source.definition, &target.definition)
    {
        return Err(
            "Unverified route. Choose Oscillator out → Filter in or Filter out → Amplifier in.",
        );
    }
    if graph.edges.iter().any(|e| e.to == cable.to) {
        return Err("Audio input already connected. Disconnect its cable first.");
    }
    let mut pending = vec![target.id];
    let mut seen = std::collections::BTreeSet::new();
    while let Some(node) = pending.pop() {
        if node == source.id {
            return Err("This cable would create a cycle");
        }
        if seen.insert(node) {
            pending.extend(
                graph
                    .edges
                    .iter()
                    .filter(|e| e.from.node == node)
                    .map(|e| e.to.node),
            );
        }
    }
    Ok(())
}
pub(crate) fn connection_limitation(
    graph: &GraphDefinition,
    from: &synth_project_v2::graph::GraphEndpoint,
    to: &synth_project_v2::graph::GraphEndpoint,
) -> Option<&'static str> {
    let source = graph.nodes.iter().find(|n| n.id == from.node)?;
    let target = graph.nodes.iter().find(|n| n.id == to.node)?;
    if matches!(source.definition, NodeDefinition::Lfo(_)) && from.port.as_str() == "out"
        || matches!(target.definition, NodeDefinition::Filter(_)) && to.port.as_str() == "cutoff_cv"
    {
        return Some("Unsupported direct connection on the owned-patch path");
    }
    None
}
pub(crate) struct Song {
    revision_signal: std::cell::OnceCell<pert_ui::Signal<ExpectedRevision>>,
    native_file: std::cell::RefCell<Option<(std::path::PathBuf, PublicationId)>>,
    bindings:
        std::cell::RefCell<std::collections::HashMap<pert_ui::ParameterId, pert_ui::ParameterId>>,
    pub case: Option<ConnectionCase>,
    pub core: synth_project_v2::authoring::operations::ApplicationCore,
}
fn open_regular(path: &Path) -> Result<std::fs::File, Error> {
    if !std::fs::metadata(path)?.is_file() {
        return Err("Native project source must be a regular file".into());
    }
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Native project source changed while opening".into());
    }
    Ok(file)
}

impl Song {
    pub fn parameter_revision(&self, ui: &pert_ui::Runtime) -> pert_ui::Signal<ExpectedRevision> {
        self.revision_signal
            .get_or_init(|| ui.signal(self.core.snapshot().revision().expected()))
            .clone()
    }
    pub(crate) fn apply(&mut self, operation: ProjectOperation) -> Result<(), Error> {
        crate::example_project::apply_notifying(
            &mut self.core,
            operation,
            self.revision_signal.get(),
        )
    }

    pub fn open() -> Result<Self, Error> {
        let (document, assets, _) = load()?.into_parts();
        Ok(Self {
            bindings: Default::default(),
            revision_signal: Default::default(),
            native_file: Default::default(),
            case: None,
            core: crate::example_project::open_core(document.into_candidate(), assets)?,
        })
    }
    pub fn open_native(path: &Path) -> Result<Self, Error> {
        let path = path.canonicalize()?;
        let archive = archive::decode(&mut open_regular(&path)?, ArchiveLimits::DEFAULT)?;
        let DecodedArchive::Native {
            document,
            assets,
            publication,
        } = archive
        else {
            return Err("Legacy project requires explicit V1 conversion".into());
        };
        Ok(Self {
            bindings: Default::default(),
            revision_signal: Default::default(),
            native_file: std::cell::RefCell::new(Some((path, publication))),
            case: None,
            core: crate::example_project::open_core(document.into_candidate(), assets)?,
        })
    }

    pub fn save_native(&self, path: &Path) -> Result<(), Error> {
        if !path
            .file_name()
            .and_then(|f| f.to_str())
            .is_some_and(|f| f.to_ascii_lowercase().ends_with(".ptz.zip"))
        {
            return Err("Native project destination must end in .ptz.zip".into());
        }
        let directory = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let destination = match path.canonicalize() {
            Ok(existing) => existing,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => directory
                .canonicalize()?
                .join(path.file_name().ok_or("Missing destination filename")?),
            Err(error) => return Err(error.into()),
        };
        let directory = destination
            .parent()
            .ok_or("Missing destination directory")?;
        let expected = self
            .native_file
            .borrow()
            .as_ref()
            .filter(|(saved, _)| saved == &destination)
            .map(|(_, id)| *id);
        let publication = PublicationId::generate()?;
        let snapshot = self.core.snapshot();
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        archive::encode(
            temp.as_file_mut(),
            snapshot.document(),
            snapshot.assets(),
            publication,
            ArchiveLimits::DEFAULT,
        )?;
        temp.as_file().sync_all()?;
        if let Some(expected) = expected {
            // Serialize overlapping replacements by Studio publishers. Reopen
            // the name after obtaining the lock in case its inode was replaced.
            let lock = open_regular(&destination)?;
            lock.try_lock()?;
            let current =
                archive::decode(&mut open_regular(&destination)?, ArchiveLimits::DEFAULT)?;
            if !matches!(current, DecodedArchive::Native {publication,..} if publication==expected)
            {
                return Err("Destination changed since the last native open or save".into());
            }
            temp.persist(&destination)?;
        } else {
            temp.persist_noclobber(&destination)?;
        }
        // The rename is already visible even if syncing the directory fails.
        #[cfg(unix)]
        let durable = std::fs::File::open(directory).and_then(|dir| dir.sync_all());
        self.native_file.replace(Some((destination, publication)));
        #[cfg(unix)]
        durable?;
        Ok(())
    }
    pub fn parameter_nodes(&self) -> Result<Vec<(GraphId, NodeId, String)>, Error> {
        let snapshot = self.core.snapshot();
        parameter_fields::nodes(snapshot.document())
            .map(|(graph, node, owner)| Ok((graph, node, owner.variant()?)))
            .collect()
    }
    pub fn parameters(&self, node: NodeId) -> Result<Value, Error> {
        let snapshot = self.core.snapshot();
        let (_, _, owner) = parameter_fields::nodes(snapshot.document())
            .find(|(_, id, _)| *id == node)
            .ok_or("Unknown project node")?;
        Ok(Value::Array(owner.descriptors()?))
    }
    pub fn read_field(&self, node: NodeId, path: &str) -> Result<Value, Error> {
        let Value::Array(fields) = self.parameters(node)? else {
            return Err("Invalid parameter discovery result".into());
        };
        fields
            .into_iter()
            .find(|f| f["path"] == path)
            .ok_or_else(|| "Unknown parameter path".into())
    }
    pub fn write_field_json(
        &mut self,
        expected: ExpectedRevision,
        node: NodeId,
        path: &str,
        encoded: &str,
    ) -> Result<GraphId, Error> {
        let snapshot = self.core.snapshot();
        if expected != snapshot.revision().expected() {
            return Err("Stale or foreign document revision".into());
        }
        let (graph, _, owner) = parameter_fields::nodes(snapshot.document())
            .find(|(_, id, _)| *id == node)
            .ok_or("Unknown project node")?;
        let operation = owner.operation(node, path, encoded)?;
        self.apply(operation)?;
        Ok(graph)
    }

    pub fn binding(
        &self,
        base: pert_ui::ParameterId,
    ) -> Result<pert_ui::ParameterId, pert_ui::RuntimeError> {
        let mut bindings = self.bindings.borrow_mut();
        let binding = match bindings.get(&base) {
            Some(previous) => previous.next_incarnation()?,
            None => base.clone(),
        };
        bindings.insert(base, binding.clone());
        Ok(binding)
    }
    pub fn connection_lab() -> Result<Self, Error> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../crates/synth_project_v2/tests/fixtures/studio_connection.json"
        ))?;
        let project: ProjectCandidate = serde_json::from_value(fixture["project"].clone())?;
        let example = fixture["cases"]
            .as_array()
            .and_then(|cases| cases.iter().find(|c| c["outcome"] == "rendered"))
            .ok_or("Missing rendered case")?;
        let cable = GraphConnection {
            graph: serde_json::from_value(example["graph"].clone())?,
            from: serde_json::from_value(example["from"].clone())?,
            to: serde_json::from_value(example["to"].clone())?,
        };
        Ok(Self {
            bindings: Default::default(),
            revision_signal: Default::default(),
            native_file: Default::default(),
            core: crate::example_project::open_core(project, Default::default())?,
            case: Some(ConnectionCase { cable }),
        })
    }

    pub fn check_connection(&self, cable: &GraphConnection) -> Result<(), &'static str> {
        let initial = self.core.snapshot();
        let graph = initial
            .document()
            .data()
            .instruments
            .iter()
            .map(|i| &i.patch.graph)
            .find(|g| g.id == cable.graph)
            .ok_or("Choose ports in the instrument voice patch")?;
        check_cable(graph, cable)
    }
    pub fn connect(&mut self, cable: GraphConnection) -> Result<(), Error> {
        self.check_connection(&cable)?;
        let initial = self.core.snapshot();
        let preview = self
            .core
            .preview_connection(initial.revision().expected(), cable)
            .map_err(|d| format!("Connection preview: {d:?}"))?;
        self.apply(ProjectOperation::Graph(GraphEdit::Connect(
            preview.connection().clone(),
        )))
    }
    pub fn write(
        &mut self,
        address: &synth_project_v2::script_bindings::ScriptParameterAddress,
        edit: crate::example_project::EditValue,
    ) -> Result<(), Error> {
        self.write_at(self.core.snapshot().revision().expected(), address, edit)
    }

    pub fn write_at(
        &mut self,
        expected: ExpectedRevision,
        address: &synth_project_v2::script_bindings::ScriptParameterAddress,
        edit: crate::example_project::EditValue,
    ) -> Result<(), Error> {
        let (path, encoded) = edit.encode(address)?;
        self.write_field_json(expected, address.node(), &path, &encoded)
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connection_preflight_preserves_revision_and_edges_on_failure() -> Result<(), Error> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../crates/synth_project_v2/tests/fixtures/studio_connection.json"
        ))?;
        for case in fixture["cases"].as_array().ok_or("missing cases")? {
            let mut project = fixture["project"].clone();
            let nodes = project["instruments"][0]["patch"]["graph"]["nodes"]
                .as_array_mut()
                .ok_or("nodes")?;
            let source = nodes
                .iter_mut()
                .find(|n| n["id"] == case["from"]["node"])
                .ok_or("source")?;
            if let Some(definition) = case.get("source_definition") {
                source["definition"] = definition.clone();
            }
            let mut song = Song::connection_lab()?;
            song.core = crate::example_project::open_core(
                serde_json::from_value(project)?,
                Default::default(),
            )?;
            let initial = song.core.snapshot();
            let cable = GraphConnection {
                graph: serde_json::from_value(case["graph"].clone())?,
                from: serde_json::from_value(case["from"].clone())?,
                to: serde_json::from_value(case["to"].clone())?,
            };
            if case["outcome"] == "rendered" {
                song.connect(cable)?;
            } else {
                let error = song.connect(cable).unwrap_err().to_string();
                assert!(
                    match case["outcome"].as_str() {
                        Some("unsupported") => error.contains("Unsupported"),
                        Some("unverified") => error.contains("Unverified"),
                        _ => false,
                    },
                    "{error}"
                );
                assert_eq!(initial.revision(), song.core.snapshot().revision());
                assert_eq!(
                    initial.document().data(),
                    song.core.snapshot().document().data()
                );
            }
        }
        Ok(())
    }
    #[test]
    fn an_existing_return_path_prevents_an_audio_cycle() -> Result<(), Error> {
        let song = Song::connection_lab()?;
        let snapshot = song.core.snapshot();
        let mut graph = snapshot.document().data().instruments[0]
            .patch
            .graph
            .clone();
        let proposal = song.case.as_ref().ok_or("reference cable")?.cable.clone();
        // Preserve an imported edge with an unfamiliar port on the return path.
        // It still participates in reachability when adding a new cable.
        let edge = graph.edges.first_mut().ok_or("fixture edge")?;
        edge.from = proposal.to.clone();
        edge.to = proposal.from.clone();
        assert_eq!(
            check_cable(&graph, &proposal),
            Err("This cable would create a cycle")
        );
        Ok(())
    }
    #[test]
    fn native_edits_reload_exactly_and_stale_or_invalid_writes_do_not_publish() -> Result<(), Error>
    {
        let mut song = Song::connection_lab()?;
        let (graph, node, _) = song
            .parameter_nodes()?
            .into_iter()
            .find(|(_, _, kind)| kind == "envelope")
            .ok_or("envelope")?;
        let first = song.core.snapshot().revision().expected();
        let sibling = song.read_field(node, "/release")?;
        assert_eq!(
            song.write_field_json(first, node, "/attack", "12.5")?,
            graph
        );
        assert_eq!(song.read_field(node, "/attack")?["native_value"], 12.5);
        assert_eq!(song.read_field(node, "/release")?, sibling);
        let revision = song.core.snapshot().revision().expected();
        assert!(song.write_field_json(first, node, "/attack", "3").is_err());
        for (key, value) in [("/attack", "-1"), ("/unknown", "0"), ("/attack", "null")] {
            assert!(song.write_field_json(revision, node, key, value).is_err());
            assert_eq!(song.core.snapshot().revision().expected(), revision);
        }
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("envelope.ptz.zip");
        song.save_native(&path)?;
        let mut reopened = Song::open_native(&path)?;
        assert_eq!(
            song.core.snapshot().document(),
            reopened.core.snapshot().document()
        );
        assert!(
            reopened
                .write_field_json(revision, node, "/attack", "0.125")
                .is_err()
        );
        assert_eq!(
            reopened.write_field_json(
                reopened.core.snapshot().revision().expected(),
                node,
                "/attack",
                "0.125",
            )?,
            graph
        );
        reopened.save_native(&path)?;
        assert_eq!(
            Song::open_native(&path)?.read_field(node, "/attack")?["native_value"],
            0.125
        );
        assert!(
            song.save_native(&path).is_err(),
            "earlier publisher overwrote new content"
        );
        let unrelated = dir.path().join("existing.ptz.zip");
        std::fs::write(&unrelated, b"existing file")?;
        assert!(reopened.save_native(&unrelated).is_err());
        assert_eq!(std::fs::read(unrelated)?, b"existing file");
        Ok(())
    }

    #[test]
    fn hosted_script_updates_its_declared_field_without_losing_siblings() -> Result<(), Error> {
        use synth_project_v2::{
            mod_grid::*, mod_matrix::*, script_bindings::ScriptBindingTable,
            script_parameters::ScriptParameterState, scripts::*, values::ParameterKey,
        };
        let mut root =
            prepare_fresh_project_root(ProjectNamespace::from_bytes(*b"Studio Test Grid"))?;
        let graph = root.allocation.allocate()?;
        let parent = root.allocation.allocate()?;
        let child = root.allocation.allocate()?;
        let state = root.allocation.allocate()?;
        let keys = ["depth", "frequency"]
            .map(|s| ParameterKey::try_from(s.to_owned()))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let parameters = ScriptParameterState::empty().reserve(keys)?;
        let script = ScriptDefinition::new(
            ScriptDomain::Control,
            "param depth = 0.5 [0, 1]\nparam frequency = 7 [0, 20]\nout = depth * frequency"
                .to_owned()
                .into(),
            state,
            parameters,
            ScriptBindingTable::empty(),
        );
        let mut hosted = Some(ControlScriptNode::new(child, String::new(), script)?);
        let mut slots = Vec::new();
        for n in (0..16).rev() {
            slots.push(ModMatrixSlot {
                position: n.try_into()?,
                amount: 0.0.try_into()?,
                enabled: false,
                source: None,
                destination: None,
                script: if n == 14 { hosted.take() } else { None },
            });
        }
        let matrix =
            ModMatrixDefinition::new(synth_core::params::ModMatrixGridSize::Grid1x1, slots)?;
        root.candidate.mod_grids.push(
            ModGridCandidate {
                version: ModGridVersion,
                id: graph,
                name: "Hosted control".into(),
                description: String::new(),
                color: None,
                scope: ModGridScope::Global,
                assigned_tracks: vec![],
                edges: vec![],
                nodes: vec![ModGridNode {
                    id: parent,
                    description: String::new(),
                    config: ModGridConfig::Module {
                        definition: Box::new(NodeDefinition::ModMatrix(Box::new(matrix))),
                        seed: None,
                    },
                }],
            }
            .try_into()?,
        );
        root.candidate.allocation = root.allocation.candidate_snapshot(&root.authority)?;
        let mut song = Song {
            bindings: Default::default(),
            revision_signal: Default::default(),
            native_file: Default::default(),
            case: None,
            core: crate::example_project::open_core(root.candidate, Default::default())?,
        };
        assert!(
            song.parameter_nodes()?
                .iter()
                .any(|(g, n, kind)| *g == graph && *n == child && kind == "script")
        );
        let fields = song.parameters(child)?;
        let depth = fields[0]["path"].as_str().ok_or("depth path")?;
        let frequency = fields[1]["path"].as_str().ok_or("frequency path")?;
        assert_eq!(song.read_field(child, depth)?["stored_value"], Value::Null);
        assert_eq!(
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                child,
                frequency,
                "12",
            )?,
            graph
        );
        assert_eq!(
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                child,
                depth,
                "0.75",
            )?,
            graph
        );
        assert_eq!(
            song.write_field_json(
                song.core.snapshot().revision().expected(),
                parent,
                "/slots/14/amount",
                "-0.5",
            )?,
            graph
        );
        assert_eq!(song.read_field(child, frequency)?["native_value"], 12.0);
        assert_eq!(song.read_field(child, depth)?["stored_value"], 0.75);
        assert_eq!(
            song.read_field(parent, "/slots/14/amount")?["native_value"],
            -0.5
        );
        let snapshot = song.core.snapshot();
        assert!(
            song.write_field_json(snapshot.revision().expected(), child, depth, "1.1")
                .is_err()
        );
        assert!(
            song.write_field_json(
                snapshot.revision().expected(),
                parent,
                "/slots/14/script",
                "null"
            )
            .is_err()
        );
        assert_eq!(snapshot.revision(), song.core.snapshot().revision());
        Ok(())
    }
    #[test]
    fn stockholm_graphs() -> Result<(), Error> {
        let song = load()?;
        let instruments = &song.document().data().instruments;
        assert_eq!(instruments.len(), 8);
        let bass = instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .ok_or("bass")?;
        let graph = &bass.patch.graph;
        assert_eq!((graph.nodes.len(), graph.edges.len()), (8, 8));
        let (filter, config) = graph
            .nodes
            .iter()
            .find_map(|n| match &n.definition {
                synth_project_v2::graph::NodeDefinition::Filter(f) => Some((n.id, f)),
                _ => None,
            })
            .ok_or("filter")?;
        assert_eq!(config.cutoff.as_hertz().as_f32(), 700.0);
        let sources: Vec<_> = graph
            .edges
            .iter()
            .filter(|e| e.to.node == filter && e.to.port.as_str() == "cutoff_cv")
            .filter_map(|e| graph.nodes.iter().find(|n| n.id == e.from.node))
            .collect();
        assert_eq!(sources.len(), 2);
        assert!(sources.iter().any(|n| matches!(
            n.definition,
            synth_project_v2::graph::NodeDefinition::Envelope(_)
        )));
        assert!(sources.iter().any(|n| matches!(
            n.definition,
            synth_project_v2::graph::NodeDefinition::Lfo(_)
        )));
        song.report().verify_candidate(song.document())?;
        Ok(())
    }
}
