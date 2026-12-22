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
