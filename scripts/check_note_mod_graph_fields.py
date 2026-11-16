#!/usr/bin/env python3
"""Check STATE-0044 source coverage and component-address declarations.

The Rust integration oracle checks actual serialization. Neither check qualifies
value conversion or source admission. Approved model fields are addressed directly.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

import check_state_ownership_coverage as coverage
from check_module_parameter_fields import read_json, exact_keys, string

ROOT = Path(__file__).resolve().parent.parent
MAP = Path('plans/v2/inventories/note-mod-graph-fields.json')
POINTER = re.compile(r'^/(?:[a-z_][a-z_0-9]*|[0-3]|\*)(?:/(?:[a-z_][a-z_0-9]*|[0-3]|\*))*$')
NOTE_KINDS = {
    'Processor.ScaleQuantize': 'scale_quantize', 'Processor.Chord': 'chord',
    'Processor.Arpeggiator': 'arpeggiator', 'Processor.Humanize': 'humanize',
    'Euclidean': 'euclidean', 'ProbabilityGate': 'probability_gate',
    'NoteLfo': 'note_lfo', 'StepLfo': 'step_lfo', 'NoteEnvelope': 'envelope',
    'NoteScriptTransform': 'script', 'NoteDelay': 'delay', 'Ratchet': 'ratchet',
}
MOD_KINDS = {'Module': 'module', 'Macro': 'macro', 'Transport': 'transport',
             'MidiCc': 'midi_cc', 'AudioTap': 'audio_tap', 'Target': 'target'}

# These are source identity joins, not aliases between authored parameter values.
ALIASES = {
    (kind + '.node', '/id'): {
        f'.song.{kind}_graphs[].nodes{{key}}',
        f'.song.{kind}_graphs[].node_descriptions{{key}}',
    }
    for kind in ('note', 'mod')
}
UNQUALIFIED = {
    'hosted_definition': {('mod.module.seed', '/module/definition'), ('mod.module.null', '/module/definition')},
    'legacy_mod_target': {('mod.target', '/target/target')},
    'editor_layout_groups': {('editor.layout', '/groups')},
    'editor_layout_viewport': {('editor.layout', '/viewport')},
    'midi_component_version': {('mod.midi_cc.channel', '/midi_cc/version'), ('mod.midi_cc.omni', '/midi_cc/version')},
    'note_input_resolution': {('note.edge', '/input/control'), ('note.edge.notes', '/input')},
    'track_tap_position': {('mod.audio_tap.track', '/audio_tap/source/track_source_channel/position')},
    'master_tap_position': {('mod.audio_tap.master', '/audio_tap/source/point/position')},
    'note_terminal': {('note.graph.null', '/output'), ('note.graph.node_terminal', '/output/node')},
    'note_edge_identity': {('note.edge', '/id')},
    'mod_edge_identity': {('mod.edge', '/id')},
    'editor_layout_identity': {('editor.layout', '/id')},
    'editor_layout_graph': {('editor.layout', '/scope/graph')},
    'note_graph_alpha': {('note.graph.color', '/color/3')},
    'native_chord_all_selection': {('note.chord', '/chord/selection')},
    'editor_layout_scope_metadata': {('editor.layout', '/version'), ('editor.layout', '/scope/kind'), ('editor.layout.instrument', '/scope/instrument')},
    'mod_graph_alpha': {('mod.graph.color', '/color/3')},
    'note_delay_component_version': {('note.delay', '/delay/version')},
    'mod_grid_component_version': {(f'mod.graph.{suffix}', '/version') for suffix in ('null', 'color', 'assigned')},
}

SUBTREES = {'hosted_definition', 'legacy_mod_target'}
DELEGATED = {
    'note.node': {'/config'}, 'mod.node': {'/config'},
    'note.graph': {'/nodes', '/edges'}, 'mod.graph': {'/nodes', '/edges'},
    'editor.layout': {'/nodes'},
}


def below(pointer, prefix):
    return pointer == prefix or pointer.startswith(prefix + '/')


def component(case):
    return '.'.join(case.split('.')[:2])


def check_owners(owners):
    for address, expected in ALIASES.items():
        if owners.get(address) != expected:
            raise ValueError(f'identity join owners differ: {address}')
    for address, sources in owners.items():
        if len(sources) > 1 and sources != ALIASES.get(address):
            raise ValueError(f'multiple source fields claim one target: {address}')



def family(path):
    if path.startswith('.song.note_graphs[]'):
        kind = 'note'
    elif path.startswith('.song.mod_graphs[]'):
        kind = 'mod'
    else:
        raise ValueError(f'unknown source graph context: {path}')
    if '.nodes{}.' in path:
        config = path.split('.nodes{}.', 1)[1]
        kinds = NOTE_KINDS if kind == 'note' else MOD_KINDS
        for name, target in kinds.items():
            if config.startswith(name + '.'):
                return kind + '.' + target
        raise ValueError(f'unknown graph component: {path}')
    if '.connections[]' in path:
        return kind + '.edge'
    if '.node_positions' in path:
        return kind + '.layout_node'
    if '.node_descriptions' in path or path.endswith('.nodes{key}'):
        return kind + '.node'
    return kind + '.graph'


def required_gap(path):
    note = '.song.note_graphs[]'
    mod = '.song.mod_graphs[].nodes{}.'
    if path == note + '.connections[].to_input':
        return 'note_input_ordinal'
    if path in {mod + 'Module.' + field for field in ('module_type', 'params{key}', 'params{}')}:
        return 'hosted_descriptor_mapping'
    if path.startswith(mod + 'Target.target.'):
        return 'legacy_target_resolution'
    return None


def validate(data, schema, ledger):
    exact_keys(data, {'format_version', 'source_surface', 'owner', 'source_schema',
                     'proof', 'mod_grid_scope', 'limits', 'fields', 'unqualified_targets'}, 'graph field map')
    expected = {'format_version': 1, 'source_surface': 'generated_schema_only',
                'owner': 'STATE-0044', 'source_schema': 'schemas/project.schema.json',
                'proof': 'serialized_field_addresses_only',
                'mod_grid_scope': 'component_addresses_root_integrated'}
    for name, value in expected.items():
        if type(data[name]) is not type(value) or data[name] != value:
            raise ValueError(f'unsupported proof scope: {name}')
    if not isinstance(data['limits'], list) or not data['limits']:
        raise ValueError('missing proof limits')
    for limit in data['limits']:
        string(limit, 'proof limit')
    rules = coverage.parse_table(ledger, coverage.MAP_HEADING)
    paths = {p for p in coverage.leaf_paths(schema)
             if (hit := coverage.claim(p, rules)) and hit[1] == 'STATE-0044'}
    fields = data['fields']
    if not isinstance(fields, dict) or set(fields) != paths:
        raise ValueError(f'source coverage mismatch: missing={sorted(paths-set(fields)) if isinstance(fields, dict) else sorted(paths)}, extra={sorted(set(fields)-paths) if isinstance(fields, dict) else []}')
    laws = data['unqualified_targets']
    if not isinstance(laws, dict) or set(laws) != set(UNQUALIFIED):
        raise ValueError('unqualified target laws differ')
    reserved = set()
    reserved_subtrees = set()
    for code, law in laws.items():
        exact_keys(law, {'reason', 'targets', 'scope'}, code)
        if law['scope'] != ('subtree' if code in SUBTREES else 'field'):
            raise ValueError('unqualified target scope differs')
        string(law['reason'], code + ' reason')
        if not isinstance(law['targets'], list):
            raise ValueError('missing unqualified targets')
        actual = set()
        for target in law['targets']:
            exact_keys(target, {'case', 'pointer'}, code + ' target')
            pair = (target['case'], target['pointer'])
            if pair in actual:
                raise ValueError('duplicate unqualified target')
            actual.add(pair)
        if actual != UNQUALIFIED[code]:
            raise ValueError(f'unqualified target addresses differ: {code}')
        sink = reserved_subtrees if code in SUBTREES else reserved
        sink.update((component(case), pointer) for case, pointer in actual)
    owners = {}
    addressed = gaps = 0
    for path, entry in fields.items():
        gap = required_gap(path)
        if gap:
            exact_keys(entry, {'status', 'code', 'reason'}, path)
            if entry['status'] != 'gap' or entry['code'] != gap:
                raise ValueError(f'{path}: unresolved mapping must remain {gap}')
            string(entry['reason'], path + ' gap reason')
            gaps += 1
            continue
        exact_keys(entry, {'status', 'targets', 'constraint'}, path)
        if entry['status'] != 'field_address':
            raise ValueError(f'{path}: unsupported disposition')
        string(entry['constraint'], path + ' constraint')
        targets = entry['targets']
        if not isinstance(targets, list) or not targets:
            raise ValueError(f'{path}: missing addresses')
        seen = set()
        for target in targets:
            exact_keys(target, {'case', 'pointer'}, path + ' target')
            case, pointer = target['case'], target['pointer']
            if not isinstance(case, str) or not (case == family(path) or case.startswith(family(path) + '.')):
                raise ValueError(f'{path}: wrong component family')
            if not isinstance(pointer, str) or not POINTER.fullmatch(pointer):
                raise ValueError(f'{path}: invalid pointer')
            if path.endswith('[]') and not pointer.endswith('/*'):
                raise ValueError(f'{path}: all array elements require a wildcard')
            for part in pointer.split('/')[1:]:
                if part.isdigit():
                    channel = {'r': '0', 'g': '1', 'b': '2'}.get(path.rsplit('.', 1)[-1])
                    if '.color.' not in path or pointer != '/color/' + str(channel) or not case.endswith('.graph.color'):
                        raise ValueError(f'{path}: positional selector is not a fixed RGB role')
            if '*' in pointer.split('/') and not path.endswith('[]'):
                raise ValueError(f'{path}: wildcard has no source element role')
            logical = (component(case), pointer)
            if any(below(pointer, prefix) for prefix in DELEGATED.get(component(case), set())):
                raise ValueError(f'{path}: field belongs to a delegated component')
            if logical in reserved or any(component(case) == kind and below(pointer, prefix)
                                          for kind, prefix in reserved_subtrees):
                raise ValueError(f'{path}: source claims an unqualified target field')
            owners.setdefault(logical, set()).add(path)
            pair = (case, pointer)
            if pair in seen:
                raise ValueError(f'{path}: duplicate target')
            seen.add(pair)
        addressed += 1
    check_owners(owners)
    return len(paths), addressed, gaps


def main():
    try:
        counts = validate(read_json(ROOT / MAP), read_json(ROOT / 'schemas/project.schema.json'),
                          (ROOT / 'plans/v2/inventories/state-ownership.md').read_text())
    except (OSError, ValueError, KeyError, TypeError) as error:
        print(f'FAIL: Note/Mod graph fields: {error}', file=sys.stderr)
        return 1
    print(f'Note/Mod graph field coverage passed: {counts[0]} source paths, {counts[1]} addressed paths, {counts[2]} explicit gaps; field addresses only.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
