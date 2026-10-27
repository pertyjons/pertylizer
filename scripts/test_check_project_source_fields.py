#!/usr/bin/env python3
"""Mutation controls for exact project-source routing, not conversion."""
import copy
import sys
import unittest
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
import check_project_source_fields as check

class ProjectFieldsTest(unittest.TestCase):
    def setUp(self):
        self.data=check.read_json(check.ROOT/check.MAP)
        self.schema=check.read_json(check.ROOT/'schemas/project.schema.json')
        self.ledger=(check.ROOT/'plans/v2/inventories/state-ownership.md').read_text()
        self.graphs=check.read_json(check.ROOT/'plans/v2/inventories/note-mod-graph-fields.json')
        self.modules=check.read_json(check.ROOT/'plans/v2/inventories/module-parameter-fields.json')
    def validate(self):return check.validate(self.data,self.schema,self.ledger,self.graphs,self.modules)
    def rejects(self,text):
        with self.assertRaisesRegex(ValueError,text):self.validate()
    def test_current_source_partition(self):
        total,counts=self.validate();self.assertEqual(total,sum(counts.values()))
    def test_missing_and_extra_paths_fail(self):
        self.data['fields'].pop('.song.name');self.rejects('coverage mismatch')
        self.data['fields']['.invented']={};self.rejects('coverage mismatch')
    def test_new_actual_source_field_needs_a_route(self):
        self.schema['properties']['new_authored_value']={'type':'integer'}
        self.ledger=self.ledger.replace('| `.file_type` | STATE-0001 |','| `.file_type` | STATE-0001 |\n| `.new_authored_value` | STATE-0003 |')
        self.rejects('coverage mismatch')
    def test_scope_strengthening_fails(self):
        self.data['proof']='faithful_conversion';self.rejects('unsupported proof scope')
    def test_boolean_version_does_not_alias_one(self):
        self.data['format_version']=True;self.rejects('unsupported proof scope')
    def test_partition_cannot_hide_an_owner(self):
        self.data['excluded_owners'].append('STATE-0040');self.rejects('source partition changed')
    def test_wrong_owner_fails(self):
        self.data['fields']['.song.name']['owner']='STATE-0003';self.rejects('wrong source owner')
    def test_unapproved_omission_fails(self):
        self.data['fields']['.global.octave_offset']['authority']='new_decision';self.rejects('unapproved omission')
    def test_runtime_omission_cannot_become_a_field(self):
        self.data['fields']['.song.tracks[].solo']={'owner':'STATE-0063','status':'field_address','targets':[],'constraint':'Hide solo.'}
        self.rejects('expected exact fields')
    def test_gap_cannot_be_silently_promoted(self):
        self.data['fields']['.song.tracks[].mode']['code']='removed';self.rejects('unresolved mapping must remain')
    def test_automation_points_cannot_bypass_unresolved_owner_dispatch(self):
        path='.song.patterns[].automation[].points[].tick'
        self.data['fields'][path]={'owner':'STATE-0040','status':'field_address','targets':[{'case':'clip.point.step','pointer':'/at'}],'constraint':'Ignore owner.'}
        self.rejects('expected exact fields')
    def test_relative_track_union_is_not_labelled_entirely_fixed(self):
        self.data['fields']['.song.patterns[].automation[].target.Track.track']['code']='fixed_pattern_automation_target'
        self.rejects('unresolved mapping must remain pattern_automation_owner_dispatch')
    def test_focus_ambiguity_cannot_be_promoted_to_an_address(self):
        self.data['fields']['.active_instrument_id']={'owner':'STATE-0004','status':'field_address','targets':[{'case':'editor.focus','pointer':'/focused_instrument'}],'constraint':'Assume zero absent.'}
        self.rejects('expected exact fields')
    def test_group_color_has_a_real_nullable_component_address(self):
        row=self.data['fields']['.instruments[].patch.groups[].color']
        self.assertEqual(row['status'],'field_address')
        self.assertEqual(row['targets'],[{'case':'group.header','pointer':'/color'}])
        self.validate()
    def test_group_color_cannot_revert_to_an_unqualified_generic_gap(self):
        self.data['fields']['.instruments[].patch.groups[].color']={'owner':'STATE-0031','status':'gap','code':'group_color_intent','reason':'Hide implemented conversion.'}
        self.rejects('expected exact fields')
    def test_scalar_cannot_be_hidden_as_generic_gap(self):
        self.data['fields']['.song.name']={'owner':'STATE-0036','status':'gap','code':'unknown','reason':'Hide field.'}
        self.rejects('expected exact fields')
    def test_rack_route_must_keep_the_exact_shared_source_field(self):
        self.data['fields']['.song.patterns[].processors[].Chord.count']['reference']='.song.note_graphs[].nodes{}.Processor.Chord.strum'
        self.rejects('processor source route differs')
    def test_missing_graph_reference_fails(self):
        self.graphs['fields'].pop('.song.note_graphs[].nodes{}.Processor.Chord.count')
        self.rejects('processor source route differs')
    def test_module_disposition_reference_is_closed(self):
        self.data['fields']['.global.master_effects[].type']['reference']='imagined.json'
        self.rejects('module disposition route differs')
    def test_wrong_target_family_fails(self):
        self.data['fields']['.song.name']['targets'][0]['case']='instrument.header'
        self.rejects('wrong target family')
    def test_master_module_cannot_use_instrument_scope(self):
        self.data['fields']['.global.master_effects[].description']['targets'][0]['case']='instrument.node'
        self.rejects('wrong module context')
    def test_vector_needs_all_elements(self):
        self.data['fields']['.instruments[].patch.groups[].members[]']['targets'][0]['pointer']='/members/0'
        self.rejects('array cardinality differs')
    def test_scalar_cannot_point_to_vector_elements(self):
        self.data['fields']['.instruments[].name']['targets'][0]['pointer']='/names/*'
        self.rejects('array cardinality differs')
    def test_wrong_fixed_rgb_role_fails(self):
        self.data['fields']['.song.sections[].color.red']['targets'][0]['pointer']='/color/1'
        self.rejects('not a fixed RGB role')
    def test_positional_identity_target_fails(self):
        self.data['fields']['.instruments[].id']['targets'][0]['pointer']='/nodes/0/id'
        self.rejects('not a fixed RGB role')
    def test_duplicate_target_fails(self):
        row=self.data['fields']['.song.name'];row['targets'].append(copy.deepcopy(row['targets'][0]))
        self.rejects('duplicate target')
    def test_shared_field_claim_fails(self):
        self.data['fields']['.instruments[].description']['targets'][0]['pointer']='/name'
        self.rejects('multiple source claims')
    def test_required_return_identity_join_cannot_change(self):
        self.data['fields']['.global.return_bus_effects[].id']['targets'][0]['pointer']='/name'
        self.rejects('return-bus identity join differs')
    def test_empty_constraint_fails(self):
        self.data['fields']['.song.name']['constraint']='';self.rejects('expected nonempty text')

if __name__=='__main__':unittest.main()
