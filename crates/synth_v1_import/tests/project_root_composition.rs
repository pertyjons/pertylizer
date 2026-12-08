//! Root-stage composition and complete cold project conversion controls.
#[path = "support/project_automation_join.rs"]
mod automation_join;
#[path = "support/project_automation_targets.rs"]
mod automation_targets;
#[path = "support/project_complete_conversion.rs"]
mod complete_conversion;
#[path = "support/project_complete_corpus.rs"]
mod complete_corpus;
#[path = "support/project_mod_external_targets.rs"]
mod external_targets;
#[path = "support/project_note_limits.rs"]
mod note_limits;
#[path = "support/root_composition_source.rs"]
mod source_fixture;
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets, format::FormatReadLimits, identity::ProjectNamespace,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount,
            effects::LegacyEffectOrderCount,
            library::instruments::{
                LegacyInstrumentCount,
                mixer::{
                    LegacyReturnCount, LegacyTrackCount,
                    song::{
                        LegacySectionCount,
                        timeline::{LegacyArrangementCount, LegacyNoteCount, LegacyPatternCount},
                    },
                },
            },
        },
        saved_metadata::SavedMetadataTagCount,
        saved_mod_pool::LegacyModGraphCount,
        saved_modules::SavedModuleCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{
        catalogue::Catalogue, graph_parts::GraphSourceLimits, project::*, report::*, source::*,
    },
};
fn pattern_limits(fields: SourceRecordFieldCount) -> ProjectPatternLimits {
    use synth_v1_import::authoring::{
        copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
        saved_note_config::LegacyNoteConfigEntries,
    };
    ProjectPatternLimits {
        graphs: note_limits::limits(fields),
        automation: SourceAutomationLimits {
            fields,
            lanes: SourceAutomationLaneCount::new(100),
            lanes_per_pattern: SourceAutomationLaneCount::new(100),
            points: SourceAutomationPointCount::new(1000),
            points_per_lane: SourceAutomationPointCount::new(1000),
        },
        fields,
        racks: ProjectRackLimits {
            stages: LegacyRetiredStageCount::new(100),
            stages_per_pattern: LegacyRetiredStageCount::new(100),
            array_entries: LegacyNoteConfigEntries::new(100),
        },
    }
}
fn owner_limits() -> ProjectCensusLimits {
    ProjectCensusLimits {
        instruments: LegacyInstrumentCount::new(100),
        tracks: LegacyTrackCount::new(100),
        patterns: LegacyPatternCount::new(100),
        returns: LegacyReturnCount::new(100),
        sections: LegacySectionCount::new(100),
        note_graphs: LegacyNotePoolGraphCount::new(100),
        mod_graphs: LegacyModGraphCount::new(100),
        total: ProjectOwnerCount::new(100),
    }
}
fn instrument_limits() -> InstrumentPreparationLimits {
    InstrumentPreparationLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
        effect_order: LegacyEffectOrderCount::new(100),
        groups: ProjectGroupLimits {
            fields: SourceRecordFieldCount::new(100),
            groups: ProjectGroupCount::new(100),
            members: ProjectGroupMemberCount::new(100),
            ports: ProjectExposedPortCount::new(100),
        },
    }
}
fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(20_000),
        encoded_bytes: ReportBytes::new(5_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
#[test]
fn implemented_root_stages_keep_one_original_batch_and_emit_against_one_final_candidate() {
    for version in ["1.0", "1.1"] {
        compose(version, None, false);
        for mutation in [
            TapMutation::TrackInstrument,
            TapMutation::Instrument,
            TapMutation::Master,
            TapMutation::TrackReference,
        ] {
            compose(version, Some(mutation), false);
        }
    }
}
#[derive(Clone, Copy, Debug)]
enum TapMutation {
    TrackInstrument,
    Instrument,
    Master,
    TrackReference,
}
fn compose(version: &str, mutation: Option<TapMutation>, joined: bool) {
    let mut input = source_fixture::project();
    input["version"] = serde_json::json!(version);
    if joined {
        input["song"]["patterns"][0]["automation"] = serde_json::json!([
            {"target":{"Global":"MasterVolume"},"points":[[0,0.25,"Linear"]]},
            {"target":{"Module":{"instrument":9,"module_type":"amplifier","instance":1,"param_id":"level"}},"points":[[0,0.5,"Step"]]},
            {"target":{"Track":{"param":"Volume"}},"points":[[0,0.25,"Linear"]]},
            {"target":{"Track":{"param":"Volume"}},"points":[[0,0.75,"Step"]]},
            {"target":{"Track":{"param":"Pitch"}},"points":[[0,0.5,"Linear"]]}
        ]);
    }
    let capture = Arc::new(
        SourceCapture::plain(
            input.to_string().as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(10_000),
                pointers: JsonPointerBytes::new(1_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    let PreparedProjectRoot {
        mut candidate,
        authority,
        allocation,
    } = prepare_fresh_project_root(ProjectNamespace::from_bytes([76; 16])).unwrap();
    let census = ProjectOwnerCensus::capture(capture.primary().clone(), owner_limits()).unwrap();
    let (owners, allocation) = reserve_project_owners(census, allocation, &authority)
        .unwrap()
        .into_parts();
    let (owners, allocation) = reserve_project_note_owners(
        owners,
        allocation,
        &authority,
        ProjectNoteOwnerLimits {
            fields: SourceRecordFieldCount::new(100),
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
    )
    .unwrap();
    assert_eq!(owners.note_owners().unwrap().pools().len(), 1);
    let catalogue = Catalogue::builtin().unwrap();
    use synth_v1_import::{
        authoring::legacy_sample_assets::*,
        conversion::{sample_library::*, sampler::*},
    };
    let library = convert_sample_library(
        capture.clone(),
        allocation,
        authority.snapshot().namespace(),
        &catalogue,
        LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100000),
                    pcm: LegacyPcmBytes::new(100000),
                },
                total_pcm: LegacyPcmBytes::new(100000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
    )
    .unwrap();
    let resources = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
    )
    .unwrap();
    let resource_bindings = resources.bindings;
    let library_trace = resources.library_trace;
    candidate.sampling = resources.sampling;
    let allocation = resources.allocation;
    let PreparedInstrumentSet {
        instruments,
        layouts,
        trace: instrument_trace,
        mut allocation,
        bindings,
    } = prepare_project_instruments(
        InstrumentSetContext {
            owners: &owners,
            authority: &authority,
            catalogue: &catalogue,
            resources: Some(resource_bindings.clone()),
            limits: instrument_limits(),
        },
        allocation,
    )
    .unwrap();
    candidate.instruments = instruments;
    candidate.editor.layouts = layouts;
    let fields = SourceRecordFieldCount::new(100);
    let PreparedReturnSet {
        returns,
        trace: return_trace,
    } = prepare_project_returns(&owners, &allocation, &authority, fields).unwrap();
    candidate.returns = returns;
    let PreparedTrackSet {
        tracks,
        trace: track_trace,
    } = prepare_project_tracks(
        &owners,
        &allocation,
        &authority,
        &candidate.instruments,
        fields,
    )
    .unwrap();
    candidate.tracks = tracks;
    let PreparedProjectSections {
        sections,
        trace: section_trace,
    } = prepare_project_sections(&owners, &allocation, &authority, fields).unwrap();
    candidate.transport.sections = sections;
    let PreparedProjectPatterns {
        patterns,
        note_lanes,
        trace: mut pattern_trace,
        note_graphs,
        graph_layouts,
        automation,
    } = prepare_project_patterns(&owners, &mut allocation, &authority, pattern_limits(fields))
        .unwrap();
    assert_eq!(automation.is_empty(), !joined);
    candidate.patterns = patterns;
    candidate.editor.note_lanes = note_lanes;
    candidate.note_graphs.extend(note_graphs);
    candidate.editor.layouts.extend(graph_layouts);
    let PreparedProjectArrangement {
        placements,
        allocation: next_allocation,
        trace: arrangement_trace,
    } = prepare_project_arrangement(
        ProjectArrangementContext {
            owners: &owners,
            authority: &authority,
            patterns: &candidate.patterns,
            tracks: &candidate.tracks,
            limits: ProjectArrangementLimits {
                fields,
                placements: LegacyArrangementCount::new(100),
            },
        },
        allocation,
    )
    .unwrap();
    allocation = next_allocation;
    candidate.placements = placements;
    let metadata = convert_project_metadata(capture.primary().clone(), fields).unwrap();
    candidate.metadata = metadata.metadata().clone();
    let transport = convert_project_transport(
        capture.primary().clone(),
        ProjectTransportLimits {
            fields,
            tempo_changes: ProjectTransportChangeCount::new(100),
            meter_changes: ProjectTransportChangeCount::new(100),
        },
    )
    .unwrap();
    transport.apply_to(&mut candidate);
    let globals =
        convert_project_global_controls(capture.primary().clone(), candidate.master.id, fields)
            .unwrap();
    globals.apply_to(&mut candidate).unwrap();
    let effects = prepare_global_effects(
        GlobalEffectContext {
            owners: &owners,
            authority: &authority,
            master: &candidate.master,
            returns: &candidate.returns,
            catalogue: &catalogue,
            limits: GlobalEffectLimits {
                carriers: GlobalEffectCarrierCount::new(100),
                modules: SavedModuleCount::new(100),
                fields,
            },
        },
        &mut allocation,
    )
    .unwrap();
    effects
        .apply_to(
            &mut candidate.master,
            &mut candidate.returns,
            &mut candidate.editor,
        )
        .unwrap();
    let sends=prepare_project_sends(ProjectSendContext{owners:&owners,allocation:&allocation,authority:&authority,tracks:&candidate.tracks,returns:&candidate.returns,limits:ProjectSendLimits{fields,sends:synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::LegacySendCount::new(100)}}).unwrap();
    sends
        .apply_to(&mut candidate.tracks, &mut candidate.returns)
        .unwrap();
    let mods = prepare_project_mod_grids(
        ProjectModGridContext {
            owners: &owners,
            authority: &authority,
            catalogue: &catalogue,
            candidate: &candidate,
            bindings: &bindings,
            resources: Some(resource_bindings),
            limits: ProjectModGridLimits {
                fields,
                graphs: synth_v1_import::authoring::saved_mod_pool::LegacyModGraphCount::new(100),
                nodes: synth_v1_import::authoring::saved_mod_pool::LegacyModNodeCount::new(100),
                nodes_per_graph:
                    synth_v1_import::authoring::saved_mod_pool::LegacyModNodeCount::new(100),
                edges: synth_v1_import::authoring::saved_mod_pool::LegacyModEdgeCount::new(100),
                edges_per_graph:
                    synth_v1_import::authoring::saved_mod_pool::LegacyModEdgeCount::new(100),
                assignments:
                    synth_v1_import::authoring::saved_mod_pool::LegacyModAssignmentCount::new(100),
                metadata: ProjectModMetadataCount::new(100),
                parameters:
                    synth_v1_import::authoring::saved_mod_pool::LegacyModParameterCount::new(100),
                parameters_per_module:
                    synth_v1_import::authoring::saved_mod_pool::LegacyModParameterCount::new(100),
            },
        },
        &mut allocation,
    )
    .unwrap();
    candidate.mod_grids = mods.graphs;
    candidate.editor.layouts.extend(mods.layouts);
    if joined {
        let prepared = prepare_project_automation(
            ProjectAutomationJoinContext {
                targets: ProjectAutomationTargetContext {
                    owners: &owners,
                    authority: &authority,
                    candidate: &candidate,
                    bindings: &bindings,
                },
                limits: ProjectAutomationJoinLimits {
                    arrangement: ProjectArrangementLimits {
                        fields,
                        placements: LegacyArrangementCount::new(100),
                    },
                    clips: ProjectAutomationDerivedCount::new(100),
                    tracks: ProjectAutomationDerivedCount::new(100),
                    placements: ProjectAutomationDerivedCount::new(100),
                },
                assets: &CanonicalAssets::default(),
            },
            automation,
            &mut allocation,
        )
        .unwrap();
        candidate.automation_clips.extend(prepared.clips);
        candidate.tracks.extend(prepared.tracks);
        candidate.placements.extend(prepared.placements);
        pattern_trace = pattern_trace.with_automation(prepared.trace).unwrap();
    }
    candidate.allocation = allocation.candidate_snapshot(&authority).unwrap();
    match mutation {
        Some(TapMutation::TrackInstrument) => {
            let synth_project_v2::document::Track::Instrument(track) = &mut candidate.tracks[1]
            else {
                panic!("tap source track")
            };
            track.instrument = Some(candidate.instruments[1].id);
        }
        Some(TapMutation::Instrument) => candidate.instruments[0].name.push('!'),
        Some(TapMutation::Master) => {
            std::mem::swap(&mut candidate.master.id, &mut candidate.returns[0].id);
        }
        Some(TapMutation::TrackReference) => {
            let mut grid = candidate.mod_grids.pop().unwrap().data().clone();
            let tap = grid
                .nodes
                .iter_mut()
                .find_map(|node| {
                    if let synth_project_v2::mod_grid::ModGridConfig::AudioTap {
                        source:
                            synth_project_v2::mod_grid::ModGridAudioTap::TrackSourceChannel {
                                track,
                                ..
                            },
                    } = &mut node.config
                    {
                        Some(track)
                    } else {
                        None
                    }
                })
                .unwrap();
            *tap = candidate.tracks[0].id();
            candidate
                .mod_grids
                .push(synth_project_v2::mod_grid::ModGridDefinition::try_from(grid).unwrap());
        }
        None => {}
    }
    let native = candidate.validate(&CanonicalAssets::default()).unwrap();
    if mutation.is_some() {
        let mut report =
            ReportBuilder::new_v5(capture, &native, &catalogue, report_limits()).unwrap();
        library_trace.emit_report(&mut report).unwrap();
        assert!(mods.trace.emit_report(&mut report).is_err(), "{mutation:?}");
        assert!(report.finish().is_err());
        return;
    }
    assert_eq!(authority.snapshot().high_water().as_u64(), 0);
    assert_eq!(native.data().instruments.len(), 2);
    assert_eq!(native.data().instruments[0].patch.graph.nodes.len(), 2);
    assert_eq!(native.data().instruments[0].channel.inserts.nodes.len(), 2);
    assert_eq!(native.data().tracks.len(), if joined { 4 } else { 2 });
    let synth_project_v2::document::Track::Instrument(track) = &native.data().tracks[0] else {
        panic!("instrument track")
    };
    assert_eq!(track.instrument, Some(native.data().instruments[1].id));
    assert_eq!(track.sends.len(), 1);
    assert_eq!(track.sends[0].target, native.data().returns[1].id);
    assert_eq!(track.sends[0].level.as_normalized().as_f32(), 0.25);
    assert!(!track.sends[0].enabled);
    assert!(track.sends[0].pre_fader);
    assert_eq!(native.data().returns.len(), 2);
    assert_eq!(native.data().transport.sections.len(), 1);
    assert_eq!(native.data().master.effect_order.len(), 1);
    use synth_project_v2::graph::NodeDefinition;
    let channel = &native.data().instruments[0].channel;
    assert_eq!(channel.insert_order.len(), 2);
    let effect = |id| {
        &channel
            .inserts
            .nodes
            .iter()
            .find(|node| node.id == id)
            .unwrap()
            .definition
    };
    assert!(matches!(
        effect(channel.insert_order[0]),
        NodeDefinition::Chorus(_)
    ));
    assert!(matches!(
        effect(channel.insert_order[1]),
        NodeDefinition::Delay(_)
    ));
    assert!(matches!(
        &native.data().master.effects.nodes[0].definition,
        NodeDefinition::Reverb(_)
    ));
    assert!(native.data().returns[0].effect_order.is_empty());
    assert_eq!(native.data().returns[1].effect_order.len(), 1);
    assert!(matches!(
        &native.data().returns[1].effects.nodes[0].definition,
        NodeDefinition::Distortion(_)
    ));
    assert_eq!(native.data().metadata.name, "Composition");
    assert_eq!(native.data().transport.default_tempo.as_f64(), 144.0);
    assert_eq!(native.data().tunings[0].scale().degrees().len(), 12);
    assert_eq!(native.data().patterns.len(), 1);
    assert_eq!(native.data().note_graphs.len(), 2);
    let pooled = native
        .data()
        .note_graphs
        .iter()
        .find(|graph| Some(graph.id) == native.data().patterns[0].note_graph)
        .unwrap();
    let rack = native
        .data()
        .note_graphs
        .iter()
        .find(|graph| graph.id != pooled.id)
        .unwrap();
    assert_eq!(pooled.nodes.len(), 1);
    assert!(
        matches!(pooled.nodes[0].config,synth_project_v2::note_grid::NoteGridConfig::ProbabilityGate {seed,..} if seed.as_u64()==u64::MAX)
    );
    assert_eq!(rack.nodes.len(), 2);
    assert_eq!(rack.edges.len(), 1);
    assert_eq!(native.data().patterns[0].note_graph, Some(pooled.id));
    let synth_project_v2::note_grid::NoteGridConfig::Humanize { seed, .. } = &rack.nodes[0].config
    else {
        panic!("humanize");
    };
    assert_eq!(seed.as_u64(), u64::MAX);
    let note = &native.data().patterns[0].notes[0];
    assert_eq!(note.note_graph, Some(pooled.id));
    assert_eq!(note.pitch.as_u8(), 67);
    assert_eq!(note.duration.unwrap().as_u64(), 0);
    assert!(note.glide.is_some());
    assert!(note.expression.is_some());
    assert!(note.ornament.is_some());
    assert_eq!(native.data().editor.note_lanes[0].lane.as_u8(), 2);
    assert_eq!(native.data().placements.len(), if joined { 10 } else { 2 });
    let synth_project_v2::timeline::Placement::Pattern(placement) = &native.data().placements[0]
    else {
        panic!("pattern placement");
    };
    assert_eq!(placement.pattern, native.data().patterns[0].id);
    assert_eq!(placement.track, native.data().tracks[0].id());
    assert_eq!(placement.length_override.unwrap().as_u64(), 1920);
    assert_eq!(placement.gain.as_gain().as_f32(), 1.25);
    let grid = native.data().mod_grids[0].data();
    assert_eq!(grid.nodes.len(), 15);
    assert_eq!(grid.edges.len(), 12);
    assert_eq!(
        grid.assigned_tracks,
        vec![native.data().tracks[0].id(), native.data().tracks[0].id()]
    );
    use synth_project_v2::{
        automation::TargetOwner,
        document::{AudioTap, AudioTapOwner, TapPosition},
        mod_grid::{ModGridAudioTap, ModGridConfig, ModGridTarget},
    };
    assert!(matches!(grid.nodes[8].config, ModGridConfig::AudioTap {
        source: ModGridAudioTap::Point(AudioTap {owner:AudioTapOwner::Bus(id),position:TapPosition::PreFader})
    } if id == native.data().master.id));
    assert!(matches!(grid.nodes[9].config, ModGridConfig::AudioTap {
        source: ModGridAudioTap::TrackSourceChannel {track,position:TapPosition::PreFader}
    } if track == native.data().tracks[1].id()));
    let ModGridConfig::Module { definition, .. } = &grid.nodes[10].config else {
        panic!("Script host")
    };
    let synth_project_v2::graph::NodeDefinition::Script(script) = definition.as_ref() else {
        panic!("Script definition")
    };
    let amount = script
        .parameters()
        .get(&synth_project_v2::values::ParameterKey::try_from("Amount".to_owned()).unwrap())
        .unwrap();
    assert_eq!(
        script.parameter_state().value(amount).unwrap().as_f32(),
        0.75
    );
    assert!(script.source().as_str().is_empty());
    let ModGridConfig::Module { definition, .. } = &grid.nodes[11].config else {
        panic!("Sampler host")
    };
    let synth_project_v2::graph::NodeDefinition::Sampler(sampler) = definition.as_ref() else {
        panic!("Sampler definition")
    };
    assert_eq!(sampler.map, native.data().sampling.maps()[0].id());
    assert!(native.data().sampling.maps()[0].zones().is_empty());
    assert_eq!(sampler.level.as_gain().as_f32(), 0.25);
    assert!(
        matches!(&grid.nodes[1].config,ModGridConfig::Target {target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Channel(native.data().instruments[1].channel.id))
    );
    let amplifier = native.data().instruments[1]
        .patch
        .graph
        .nodes
        .iter()
        .find(|node| {
            matches!(
                node.definition,
                synth_project_v2::graph::NodeDefinition::Amplifier(_)
            )
        })
        .unwrap()
        .id;
    assert!(
        matches!(&grid.nodes[2].config,ModGridConfig::Target {target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Node(amplifier))
    );
    assert!(
        matches!(&grid.nodes[3].config,ModGridConfig::Target {target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Track(native.data().tracks[0].id()))
    );
    assert!(
        matches!(&grid.nodes[4].config,ModGridConfig::Target {target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Bus(native.data().master.id))
    );
    assert!(
        matches!(&grid.nodes[6].config,ModGridConfig::Target {target:ModGridTarget::Absolute(target),..} if target.owner==TargetOwner::Channel(native.data().instruments[0].channel.id))
    );
    let matrix = grid
        .nodes
        .iter()
        .find_map(|node| {
            if let synth_project_v2::mod_grid::ModGridConfig::Module { definition, .. } =
                &node.config
                && let NodeDefinition::ModMatrix(matrix) = definition.as_ref()
            {
                Some(matrix)
            } else {
                None
            }
        })
        .unwrap();
    let lfos: Vec<_> = grid
        .nodes
        .iter()
        .filter(|node| {
            matches!(&node.config,
        synth_project_v2::mod_grid::ModGridConfig::Module { definition,.. }
            if matches!(definition.as_ref(), NodeDefinition::Lfo(_)))
        })
        .map(|node| node.id)
        .collect();
    assert_eq!(lfos.len(), 2);
    assert!(matches!(&matrix.slots()[0].source,
        Some(synth_project_v2::mod_matrix::ModulationSource::Signal {node,..}) if *node==lfos[1]));
    assert!(matrix.slots()[0].destination.is_some());
    assert_eq!(matrix.slots()[0].amount.as_bipolar().as_f32(), -0.375);
    assert!(matrix.slots().iter().all(|slot| slot.script.is_none()));
    let mut report = ReportBuilder::new_v5(capture, &native, &catalogue, report_limits()).unwrap();
    library_trace.emit_report(&mut report).unwrap();
    assert_eq!(instrument_trace.emit_report(&mut report).unwrap().len(), 2);
    return_trace.emit_report(&mut report).unwrap();
    track_trace.emit_report(&mut report).unwrap();
    section_trace.emit_report(&mut report).unwrap();
    pattern_trace.emit_report(&mut report).unwrap();
    arrangement_trace.emit_report(&mut report).unwrap();
    metadata.emit_report(&mut report).unwrap();
    transport.emit_report(&mut report).unwrap();
    globals.emit_report(&mut report).unwrap();
    effects.emit_report(&mut report).unwrap();
    sends.emit_report(&mut report).unwrap();
    mods.trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    for source in [
        "/song/mod_graphs/0/nodes/10/AudioTap/source",
        "/song/mod_graphs/0/nodes/11/AudioTap/source",
    ] {
        assert!(report.entries().any(|entry| entry.path().as_str() == source
            && matches!(entry.action(), ReportAction::Normalized {reason:Normalization::SourceType,policy,..}
                if policy.as_str()=="v1_mod_grid_prefader_tap_intent_v1")));
        assert!(
            report.entries().any(|entry| entry.path().as_str() == source
                && matches!(entry.action(),ReportAction::Unqualified {capability,..}
                if capability.as_str()=="v1_mod_grid_tap_delay_follower_mute_click_not_qualified"))
        );
    }
    assert_eq!(authority.snapshot().high_water().as_u64(), 0);
    for path in [
        "/song/name",
        "/song/default_tempo",
        "/song/sections/0/name",
        "/song/patterns/0/notes/0/id",
        "/song/arrangement/0/pattern_id",
        "/song/patterns/0/processors/0/Humanize/seed",
        "/global/master_volume",
        "/global/master_effects/0/id",
        "/global/return_bus_effects/0/id",
        "/instruments/0/patch/modules/2/id",
    ] {
        assert!(
            report.entries().any(|entry| entry.path().as_str() == path),
            "{path}"
        );
    }
}

#[test]
fn composed_root_traces_accept_a_final_join_with_derived_tracks_and_placements() {
    for version in ["1.0", "1.1"] {
        compose(version, None, true);
    }
}
