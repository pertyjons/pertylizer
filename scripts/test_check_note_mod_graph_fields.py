#!/usr/bin/env python3
"""Mutation controls for the bounded Note/Mod graph field-address register."""
import copy
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_note_mod_graph_fields as check


class GraphFieldsTest(unittest.TestCase):
    def setUp(self):
        self.data = check.read_json(check.ROOT / check.MAP)
        self.schema = check.read_json(check.ROOT / 'schemas/project.schema.json')
        self.ledger = (check.ROOT / 'plans/v2/inventories/state-ownership.md').read_text()

    def validate(self):
        return check.validate(self.data, self.schema, self.ledger)

    def rejects(self, text):
        with self.assertRaisesRegex(ValueError, text):
            self.validate()

    def test_repository_register_agrees(self):
        total, addressed, gaps = self.validate()
        self.assertEqual(total, addressed + gaps)
        self.assertGreater(addressed, 0)
        self.assertGreater(gaps, 0)

    def test_missing_source_field_fails(self):
        self.data['fields'].pop('.song.note_graphs[].nodes{}.Euclidean.steps')
        self.rejects('source coverage mismatch')

    def test_extra_source_field_fails(self):
        self.data['fields']['.song.mod_graphs[].invented'] = copy.deepcopy(next(iter(self.data['fields'].values())))
        self.rejects('source coverage mismatch')

    def test_new_actual_schema_field_is_not_silently_covered_by_parent(self):
        self.schema['$defs']['NoteGraph']['properties']['new_authored_field'] = {'type': 'number'}
        self.rejects('new_authored_field')

    def test_new_actual_map_payload_field_requires_its_own_row(self):
        self.schema['$defs']['ModuleNode']['properties']['new_authored_field'] = {'type': 'number'}
        self.rejects('new_authored_field')

    def test_duplicate_json_members_fail(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'map.json'
            path.write_text('{"fields": {}, "fields": {}}')
            with self.assertRaisesRegex(ValueError, 'duplicate JSON member'):
                check.read_json(path)

    def test_unknown_top_field_fails(self):
        self.data['faithful'] = True
        self.rejects('expected exact fields')

    def test_strengthening_proof_scope_fails(self):
        self.data['proof'] = 'faithful_v1_conversion'
        self.rejects('unsupported proof scope')

    def test_component_register_cannot_claim_complete_root_coverage(self):
        self.data['mod_grid_scope'] = 'approved_published_root'
        self.rejects('unsupported proof scope')

    def test_boolean_version_does_not_alias_integer_version(self):
        self.data['format_version'] = True
        self.rejects('unsupported proof scope')

    def test_count_cannot_alias_strum(self):
        path = '.song.note_graphs[].nodes{}.Processor.Chord.count'
        self.data['fields'][path] = {'status':'field_address','targets':[{'case':'note.chord','pointer':'/chord/strum'}],'constraint':'Pretend count is strum.'}
        self.rejects('multiple source fields')

    def test_unknown_gap_code_fails(self):
        self.data['fields']['.song.note_graphs[].connections[].to_input']['code'] = 'removed'
        self.rejects('unresolved mapping must remain')

    def test_non_gap_cannot_hide_as_generic_gap(self):
        self.data['fields']['.song.note_graphs[].name'] = {'status':'gap','code':'unknown','reason':'Hide address.'}
        self.rejects('expected exact fields')

    def test_empty_gap_reason_fails(self):
        self.data['fields']['.song.note_graphs[].connections[].to_input']['reason'] = ''
        self.rejects('expected nonempty text')

    def test_wrong_component_family_fails(self):
        row = self.data['fields']['.song.note_graphs[].nodes{}.Euclidean.steps']
        row['targets'][0]['case'] = 'note.humanize'
        self.rejects('wrong component family')

    def test_numeric_first_element_does_not_replace_wildcard(self):
        row = self.data['fields']['.song.note_graphs[].nodes{}.StepLfo.steps[]']
        row['targets'][0]['pointer'] = '/step_lfo/steps/0'
        self.rejects('all array elements require a wildcard')

    def test_wrong_rgb_role_fails(self):
        self.data['fields']['.song.note_graphs[].color.r']['targets'][0]['pointer'] = '/color/1'
        self.rejects('positional selector is not a fixed RGB role')

    def test_positional_entity_selection_fails(self):
        self.data['fields']['.song.note_graphs[].nodes{key}']['targets'][0]['pointer'] = '/nodes/0/id'
        self.rejects('positional selector is not a fixed RGB role')

    def test_invalid_pointer_fails(self):
        self.data['fields']['.song.note_graphs[].name']['targets'][0]['pointer'] = 'name'
        self.rejects('invalid pointer')

    def test_duplicate_targets_fail(self):
        targets = self.data['fields']['.song.note_graphs[].name']['targets']
        targets.append(copy.deepcopy(targets[0]))
        self.rejects('duplicate target')

    def test_empty_addresses_and_constraints_fail(self):
        row = self.data['fields']['.song.note_graphs[].name']
        row['targets'] = []
        self.rejects('missing addresses')
        row['constraint'] = ''
        self.rejects('expected nonempty text')

    def test_two_fields_cannot_claim_the_same_component_field(self):
        row = self.data['fields']['.song.note_graphs[].nodes{}.Euclidean.pulses']
        row['targets'][0]['pointer'] = '/euclidean/steps'
        self.rejects('multiple source fields claim one target')

    def test_case_variants_do_not_evade_duplicate_ownership(self):
        row = self.data['fields']['.song.mod_graphs[].description']
        row['targets'][0] = {'case':'mod.graph.color','pointer':'/name'}
        self.rejects('multiple source fields claim one target')

    def test_identity_join_cannot_gain_another_source(self):
        self.data['fields']['.song.note_graphs[].node_descriptions{}']['targets'][0]['pointer'] = '/id'
        self.rejects('identity join owners differ')

    def test_identity_join_cannot_lose_a_required_source(self):
        self.data['fields']['.song.note_graphs[].node_descriptions{key}']['targets'][0]['pointer'] = '/description'
        self.rejects('identity join owners differ')

    def test_scalar_cannot_claim_a_vector_wildcard(self):
        self.data['fields']['.song.mod_graphs[].name']['targets'][0] = {'case':'mod.graph.assigned','pointer':'/assigned_tracks/*'}
        self.rejects('wildcard has no source element role')

    def test_source_cannot_claim_a_construction_only_field(self):
        self.data['fields']['.song.note_graphs[].description']['targets'][0]['pointer'] = '/output'
        self.rejects('source claims an unqualified target field')

    def test_mod_grid_component_version_cannot_be_claimed_by_a_source_value(self):
        self.data['fields']['.song.mod_graphs[].name']['targets'][0] = {'case':'mod.graph.assigned','pointer':'/version'}
        self.rejects('source claims an unqualified target field')

    def test_unqualified_target_laws_cannot_disappear(self):
        self.data['unqualified_targets'].pop('note_input_resolution')
        self.rejects('unqualified target laws differ')

    def test_unqualified_target_address_cannot_be_changed(self):
        self.data['unqualified_targets']['track_tap_position']['targets'][0]['pointer'] = '/audio_tap/source'
        self.rejects('unqualified target addresses differ')

    def test_master_tap_has_a_bus_address_without_claiming_position_execution(self):
        row = self.data['fields']['.song.mod_graphs[].nodes{}.AudioTap.source']
        self.assertEqual(row['status'], 'field_address')
        self.assertEqual(row['targets'], [{'case': 'mod.audio_tap.master',
                                         'pointer': '/audio_tap/source/point/owner/bus'}])
        self.validate()
        row['targets'][0]['pointer'] = '/audio_tap/source/point/position'
        self.rejects('source claims an unqualified target field')

    def test_master_tap_cannot_revert_to_the_closed_field_gap(self):
        self.data['fields']['.song.mod_graphs[].nodes{}.AudioTap.source'] = {
            'status': 'gap', 'code': 'legacy_master_tap', 'reason': 'Stale gap.'}
        self.rejects('expected exact fields')

    def test_approved_midi_selector_requires_both_native_addresses(self):
        row = self.data['fields']['.song.mod_graphs[].nodes{}.MidiCc.channel']
        self.assertEqual(row['status'], 'field_address')
        self.assertEqual({target['pointer'] for target in row['targets']},
                         {'/midi_cc/channel/channel_request', '/midi_cc/channel/omni'})
        row['targets'][0]['pointer'] = '/midi_cc/version'
        self.rejects('source claims an unqualified target field')

    def test_node_witness_cannot_reach_embedded_config_fields(self):
        for source, case, pointer in [
            ('.song.note_graphs[].node_descriptions{}','note.node','/config/humanize/velocity'),
            ('.song.mod_graphs[].node_descriptions{}','mod.node','/config/macro/value'),
        ]:
            with self.subTest(source=source):
                row = self.data['fields'][source]
                row['targets'].append({'case':case,'pointer':pointer})
                self.rejects('field belongs to a delegated component')

    def test_unresolved_definition_and_target_subtrees_are_reserved(self):
        for source, case, pointer in [
            ('.song.mod_graphs[].nodes{}.Module.seed','mod.module.seed','/module/definition/lfo/rate'),
            ('.song.mod_graphs[].nodes{}.Target.combine','mod.target','/target/target/relative'),
        ]:
            with self.subTest(source=source):
                data = copy.deepcopy(self.data)
                self.data['fields'][source]['targets'].append({'case':case,'pointer':pointer})
                self.rejects('source claims an unqualified target field')
                self.data = data

    def test_target_scope_cannot_be_weakened(self):
        self.data['unqualified_targets']['hosted_definition']['scope'] = 'field'
        self.rejects('unqualified target scope differs')

    def test_layout_construction_laws_cannot_be_omitted(self):
        self.data['unqualified_targets'].pop('editor_layout_groups')
        self.rejects('unqualified target laws differ')

    def test_delay_requests_address_raw_scalars_and_cannot_claim_component_version(self):
        for suffix, pointer in [('delay_ticks', '/delay/delay'), ('repeats', '/delay/repeats')]:
            path = '.song.note_graphs[].nodes{}.NoteDelay.' + suffix
            row = self.data['fields'][path]
            self.assertEqual(row['targets'], [{'case': 'note.delay', 'pointer': pointer}])
            self.validate()
            original = copy.deepcopy(self.data)
            row['targets'] = [{'case': 'note.delay', 'pointer': '/delay/version'}]
            self.rejects('source claims an unqualified target field')
            self.data = original

    def test_approved_requests_have_distinct_addresses(self):
        fields = self.data['fields']
        self.assertEqual(fields['.song.note_graphs[].nodes{}.Processor.Arpeggiator.octaves']['targets'],
                         [{'case':'note.arpeggiator.ticks','pointer':'/arpeggiator/octaves'}])
        self.assertEqual(fields['.song.note_graphs[].nodes{}.Processor.Chord.count']['targets'],
                         [{'case':'note.chord.prefix','pointer':'/chord/selection/prefix'}])
        self.validate()

    def test_v1_count_cannot_claim_native_all_intent(self):
        self.data['fields']['.song.note_graphs[].nodes{}.Processor.Chord.count']['targets'] = [
            {'case':'note.chord','pointer':'/chord/selection'}]
        self.rejects('unqualified target field')

    def test_integrated_scope_cannot_regress_to_pending_approval(self):
        self.data['mod_grid_scope'] = 'standalone_definition_only_root_proposal_unapproved'
        self.rejects('unsupported proof scope')

    def test_layout_uses_real_versioned_graph_scope_without_rewriting(self):
        self.data['unqualified_targets']['editor_layout_graph']['targets'][0]['pointer'] = '/graph'
        self.rejects('unqualified target addresses differ')


if __name__ == '__main__':
    unittest.main()
