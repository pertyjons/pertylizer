"""Mutate the real schema/map so a matching total cannot hide a missing field."""
import copy
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_module_parameter_fields as check  # noqa: E402


class ParameterFieldControls(unittest.TestCase):
    def setUp(self):
        self.schema = check.read_json(check.ROOT / 'schemas/project.schema.json')
        self.mapping = check.read_json(check.ROOT / check.MAP)
        self.dispositions = check.approved_dispositions(
            (check.ROOT / 'plans/v2/phase-00b-decisions.md').read_text())

    def run_check(self):
        return check.check(self.schema, self.mapping, self.dispositions)

    def test_repository_passes(self):
        kinds, keys = self.run_check()
        self.assertEqual(kinds, len(self.dispositions))
        self.assertGreater(keys, kinds)

    def test_added_source_key_fails(self):
        self.schema['$defs']['ModuleState']['oneOf'][0]['properties']['parameters']['properties']['new_control'] = {'type': 'number'}
        with self.assertRaisesRegex(ValueError, 'parameter keys differ'):
            self.run_check()

    def test_deleted_source_key_fails(self):
        del self.schema['$defs']['ModuleState']['oneOf'][0]['properties']['parameters']['properties']['frequency']
        with self.assertRaisesRegex(ValueError, 'parameter keys differ'):
            self.run_check()

    def test_missing_and_extra_discriminators_fail(self):
        for mutate in [lambda m: m.pop('noise'), lambda m: m.update({'invented': m['noise']})]:
            with self.subTest(mutate=mutate):
                before = copy.deepcopy(self.mapping)
                mutate(self.mapping['modules'])
                with self.assertRaisesRegex(ValueError, 'module kinds differ'):
                    self.run_check()
                self.mapping = before

    def test_duplicate_schema_discriminator_fails(self):
        branches = self.schema['$defs']['ModuleState']['oneOf']
        branches.append(copy.deepcopy(branches[0]))
        with self.assertRaisesRegex(ValueError, 'duplicate schema type'):
            self.run_check()

    def test_duplicate_json_member_fails(self):
        with self.assertRaisesRegex(ValueError, 'duplicate JSON member'):
            json.loads('{"noise":{},"noise":{}}', object_pairs_hook=check.unique_object)

    def test_unapproved_disposition_fails(self):
        self.mapping['modules']['spectral_blur']['disposition'] = 'deferred'
        with self.assertRaisesRegex(ValueError, 'disposition differs'):
            self.run_check()

    def test_new_schema_kind_requires_a_scope_decision(self):
        branch = copy.deepcopy(self.schema['$defs']['ModuleState']['oneOf'][0])
        branch['properties']['type']['const'] = 'invented'
        self.schema['$defs']['ModuleState']['oneOf'].append(branch)
        with self.assertRaisesRegex(ValueError, 'selected 0B-07 scope'):
            self.run_check()

    def test_bad_or_missing_retained_addresses_fail(self):
        for targets in [[], ['not-a-pointer'], ['/level', '/level']]:
            with self.subTest(targets=targets):
                self.mapping['modules']['noise']['parameters']['level']['targets'] = targets
                with self.assertRaises(ValueError):
                    self.run_check()

    def test_two_unrelated_source_values_cannot_share_one_target(self):
        self.mapping['modules']['noise']['parameters']['type']['targets'] = ['/level']
        with self.assertRaisesRegex(ValueError, 'same field'):
            self.run_check()

    def test_generated_field_cannot_hide_a_source_value(self):
        self.mapping['modules']['noise']['generated_fields'] = ['/level']
        with self.assertRaisesRegex(ValueError, 'source value'):
            self.run_check()

    def test_missing_observation_or_retained_key_fails(self):
        self.mapping['modules']['oscilloscope']['parameters'].pop('freeze')
        with self.assertRaisesRegex(ValueError, 'parameter keys differ'):
            self.run_check()
        self.setUp()
        self.mapping['modules']['spectral_blur']['parameters'].pop('freeze')
        with self.assertRaisesRegex(ValueError, 'parameter keys differ'):
            self.run_check()

    def test_broad_or_mislabelled_qualification_fails(self):
        self.mapping['qualification'] = 'conversion_complete'
        with self.assertRaisesRegex(ValueError, 'field-address-only'):
            self.run_check()

    def test_closed_map_rejects_unexplained_field(self):
        self.mapping['modules']['noise']['runtime_buffer'] = []
        with self.assertRaisesRegex(ValueError, 'exact fields'):
            self.run_check()

    def test_open_source_parameter_schema_fails(self):
        self.schema['$defs']['ModuleState']['oneOf'][0]['properties']['parameters']['additionalProperties'] = True
        with self.assertRaisesRegex(ValueError, 'not closed'):
            self.run_check()

    def test_dynamic_script_gaps_cannot_disappear(self):
        self.mapping['known_source_gaps'].pop('audio_script')
        with self.assertRaisesRegex(ValueError, 'dynamic Script schema gaps'):
            self.run_check()

    def test_schema_coverage_cannot_claim_the_complete_saved_surface(self):
        self.mapping['source_surface'] = 'all_persisted_values'
        with self.assertRaisesRegex(ValueError, 'complete persisted V1 surface'):
            self.run_check()

    def test_arbitrary_alias_cannot_evade_duplicate_claim_control(self):
        self.mapping['modules']['delay']['parameters']['tone']['role'] = 'alias'
        self.mapping['modules']['delay']['parameters']['tone']['targets'] = ['/mix']
        with self.assertRaisesRegex(ValueError, 'unqualified alias'):
            self.run_check()

    def test_delay_alias_cannot_change_its_exact_targets(self):
        for targets in [['/mix'], ['/time_left']]:
            self.mapping['modules']['delay']['parameters']['time']['targets'] = targets
            with self.subTest(targets=targets), self.assertRaisesRegex(ValueError, 'unqualified alias'):
                self.run_check()

    def test_alias_requires_its_two_exact_value_owners(self):
        self.mapping['modules']['delay']['parameters']['time_right']['targets'] = ['/time_left']
        with self.assertRaisesRegex(ValueError, 'alias lacks its exact value owner'):
            self.run_check()

    def test_legacy_alias_cannot_be_relabelled_as_an_independent_value(self):
        self.mapping['modules']['delay']['parameters']['time']['role'] = 'value'
        with self.assertRaisesRegex(ValueError, 'must keep its alias role'):
            self.run_check()

    def test_accepted_scope_row_count_must_match_its_members(self):
        text = (check.ROOT / 'plans/v2/phase-00b-decisions.md').read_text()
        text = text.replace('| Migrate capability (', '| Migrate capability (999')
        with self.assertRaisesRegex(ValueError, 'scope row count differs'):
            check.approved_dispositions(text)

    def test_container_pointer_cannot_double_claim_nested_parameter_fields(self):
        for kind, key, container in [('mod_matrix', 'grid_size', '/slots'),
                                     ('mseg', 'time_scale', '/segments'),
                                     ('mixer', 'master', '/input_levels')]:
            original = copy.deepcopy(self.mapping)
            self.mapping['modules'][kind]['parameters'][key]['targets'] = [container]
            with self.subTest(kind=kind), self.assertRaisesRegex(ValueError, 'overlapping canonical pointer'):
                self.run_check()
            self.mapping = original

    def test_exclusion_and_generated_subtrees_cannot_hide_owned_fields(self):
        for group in ['generated_fields', 'outside_static_keys']:
            original = copy.deepcopy(self.mapping)
            self.mapping['modules']['mod_matrix'][group].append('/slots')
            with self.subTest(group=group), self.assertRaisesRegex(ValueError, 'overlapping canonical pointer'):
                self.run_check()
            self.mapping = original


if __name__ == '__main__':
    unittest.main()
