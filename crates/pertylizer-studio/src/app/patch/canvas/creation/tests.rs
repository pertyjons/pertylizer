use super::*;
#[test]
fn every_presented_module_has_a_creation_preset() {
    for module in synth_project_v2::authoring::presentation::modules() {
        factory(module.variant, Some(1.try_into().unwrap()))
            .unwrap_or_else(|e| panic!("{}: {e}", module.variant));
    }
}
