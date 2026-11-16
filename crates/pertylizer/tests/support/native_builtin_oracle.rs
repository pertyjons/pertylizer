//! Assertions over source objects and mapped native values, separate from digest binding.
use super::*;
use synth_project_v2::editor::ModuleGroup;

fn node_mapping(converted: &ValidatedProjectConversion, index: usize) -> Option<EntityIdentity> {
    let path = format!("/instruments/0/patch/modules/{index}/id");
    converted.report().entries().find_map(|row| {
        if row.path().as_str() != path {
            return None;
        }
        match row.action() {
            ReportAction::Exact {
                destination: ReportDestination::Entity(id),
            } => Some(*id),
            _ => None,
        }
    })
}

pub(super) fn check_graph_dispositions(
    patch: &Patch,
    source: &serde_json::Value,
    converted: &ValidatedProjectConversion,
    catalogue: &Catalogue,
) {
    let mut omitted = Vec::new();
    let mut retained = 0;
    for (index, module) in patch.modules.iter().enumerate() {
        let path = format!("/instruments/0/patch/modules/{index}");
        let loss = converted.report().entries().find(|row| {
            row.path().as_str() == path && matches!(row.action(), ReportAction::Omitted { .. })
        });
        if catalogue
            .module(LegacyProjectVersion::V1_1, module.module_type)
            .is_none()
        {
            let row = loss
                .unwrap_or_else(|| panic!("{}: unreported unsupported {}", patch.name, module.id));
            assert!(matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::UnsupportedKind
                }
            ));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(row.original().unwrap()).unwrap(),
                *source.pointer(&path).unwrap()
            );
            assert!(node_mapping(converted, index).is_none());
            omitted.push((module.id.as_str(), module.module_type));
        } else if let Some(row) = loss {
            // A source-only project fixture has no sample bundle. Do not turn
            // missing source material into a fabricated default sound.
            assert_eq!(
                module.module_type,
                synth_core::ModuleType::Sampler,
                "{}: {}",
                patch.name,
                module.id
            );
            assert!(matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::MissingAsset
                        | Omission::InvalidAsset
                        | Omission::DependentOmission
                }
            ));
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(row.original().unwrap()).unwrap(),
                *source.pointer(&path).unwrap()
            );
            omitted.push((module.id.as_str(), module.module_type));
        } else {
            assert!(
                node_mapping(converted, index).is_some(),
                "{}: {}",
                patch.name,
                module.id
            );
            retained += 1;
        }
    }
    let instrument = &converted.document().data().instruments[0];
    assert_eq!(
        instrument.patch.graph.nodes.len() + instrument.channel.inserts.nodes.len(),
        retained,
        "{}",
        patch.name
    );
    let mut dropped_connections = Vec::new();
    for index in 0..patch.connections.len() {
        let path = format!("/instruments/0/patch/connections/{index}");
        let row = converted
            .report()
            .entries()
            .find(|row| {
                row.path().as_str() == path
                    && matches!(
                        row.action(),
                        ReportAction::Exact { .. }
                            | ReportAction::Normalized { .. }
                            | ReportAction::Omitted { .. }
                    )
            })
            .unwrap_or_else(|| panic!("{}: connection {index} has no disposition", patch.name));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(row.original().unwrap()).unwrap(),
            *source.pointer(&path).unwrap()
        );
        if let ReportAction::Omitted { reason } = row.action() {
            dropped_connections.push(index);
            if matches!(
                patch.name.as_str(),
                "Chorus + Reverb" | "Delay + Reverb" | "Distortion + EQ"
            ) {
                assert!(matches!(reason, Omission::InvalidTopology));
            } else if patch.name == "AM Synthesis" && index < 3 {
                assert!(matches!(reason, Omission::DependentOmission));
            }
        }
    }
    let expected_group_losses: Option<&[usize]> = match patch.name.as_str() {
        "Chorus + Reverb" | "Delay + Reverb" => Some(&[0, 1]),
        "Distortion + EQ" => Some(&[0]),
        "AM Synthesis" => Some(&[0, 1, 2]),
        _ => None,
    };
    if let Some(expected) = expected_group_losses {
        assert_eq!(dropped_connections, expected, "{}", patch.name);
    }
    println!(
        "{}: omitted_modules={omitted:?}, omitted_connections={dropped_connections:?}",
        patch.name
    );
}

pub(super) fn check_group_ports(
    converted: &ValidatedProjectConversion,
    group: &ModuleGroup,
    name: &str,
) {
    let native = serde_json::to_value(converted.document()).unwrap();
    let mut modules = BTreeMap::new();
    for row in converted.report().entries() {
        let Some(index) = row
            .path()
            .as_str()
            .strip_prefix("/instruments/0/patch/modules/")
            .and_then(|path| path.strip_suffix("/id"))
            .and_then(|index| index.parse::<usize>().ok())
        else {
            continue;
        };
        let Some(node) = node_mapping(converted, index) else {
            continue;
        };
        let source_id: String = serde_json::from_str(row.original().unwrap()).unwrap();
        modules.insert(source_id, node);
    }
    assert_eq!(
        group
            .members
            .iter()
            .map(|node| EntityIdentity::of(*node))
            .collect::<BTreeSet<_>>(),
        modules.values().copied().collect::<BTreeSet<_>>(),
        "{name}"
    );
    for (field, actual) in [
        ("exposed_inputs", &group.inputs),
        ("exposed_outputs", &group.outputs),
    ] {
        let prefix = format!("/instruments/0/patch/groups/0/{field}/");
        let mut checked = BTreeSet::new();
        for row in converted.report().entries() {
            let Some(index) = row
                .path()
                .as_str()
                .strip_prefix(&prefix)
                .and_then(|path| path.strip_suffix("/module_id"))
                .and_then(|index| index.parse::<usize>().ok())
            else {
                continue;
            };
            if matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::DependentOmission
                }
            ) {
                let parent = format!("{prefix}{index}");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == parent
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::InvalidTopology
                                }
                            )),
                    "{name}: dependent port node without its discarded parent"
                );
                continue;
            }
            let ReportAction::Exact {
                destination: ReportDestination::SnapshotField { field: target },
            } = row.action()
            else {
                panic!("{name}: unmapped port node")
            };
            let source_id: String = serde_json::from_str(row.original().unwrap()).unwrap();
            let mapped = native.pointer(target.as_str()).unwrap();
            let port_path = format!("{prefix}{index}/port");
            let source_port = converted
                .report()
                .entries()
                .find(|entry| entry.path().as_str() == port_path)
                .unwrap();
            let original: String = serde_json::from_str(source_port.original().unwrap()).unwrap();
            let ReportAction::Exact {
                destination: ReportDestination::SnapshotField { field: destination },
            } = source_port.action()
            else {
                panic!("{name}: unmapped port address")
            };
            let native_prefix = target.as_str().strip_suffix("/node").unwrap();
            assert_eq!(
                destination.as_str().strip_suffix("/port"),
                Some(native_prefix),
                "{name}"
            );
            let label_path = format!("{prefix}{index}/label");
            let label_row = converted
                .report()
                .entries()
                .find(|entry| entry.path().as_str() == label_path)
                .unwrap();
            let ReportAction::Exact {
                destination:
                    ReportDestination::SnapshotField {
                        field: label_destination,
                    },
            } = label_row.action()
            else {
                panic!("{name}: unmapped port label")
            };
            assert_eq!(
                label_destination.as_str().strip_suffix("/label"),
                Some(native_prefix),
                "{name}"
            );
            let source_label: String = serde_json::from_str(label_row.original().unwrap()).unwrap();
            let mapped_port = native.pointer(destination.as_str()).unwrap();
            let port = actual
                .iter()
                .find(|port| {
                    serde_json::to_value(port.node).unwrap() == *mapped
                        && serde_json::to_value(port.port.as_str()).unwrap() == *mapped_port
                })
                .unwrap();
            assert_eq!(EntityIdentity::of(port.node), modules[&source_id], "{name}");
            assert_eq!(port.label, source_label, "{name}");
            assert_eq!(
                native.pointer(label_destination.as_str()).unwrap(),
                &serde_json::to_value(&source_label).unwrap()
            );
            assert_eq!(
                native.pointer(destination.as_str()).unwrap(),
                &serde_json::to_value(port.port.as_str()).unwrap()
            );
            assert_eq!(port.port.as_str(), original, "{name}");
            checked.insert((port.node, port.port.as_str()));
        }
        assert_eq!(checked.len(), actual.len(), "{name}");
    }
}
