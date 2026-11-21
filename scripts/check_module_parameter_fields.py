#!/usr/bin/env python3
"""Check type-qualified STATE-0026 field addresses, not conversion fidelity.

Python checks exact schema/disposition coverage. The synth_project_v2 integration
oracle checks the retained JSON pointers against actual Rust serialization.
"""
from __future__ import annotations

import json
from itertools import combinations
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAP = Path('plans/v2/inventories/module-parameter-fields.json')
CONTEXTS = {
    '.instruments[].patch.modules[]',
    '.global.master_effects[]',
    '.global.return_bus_effects[].effects[]',
}
POINTER = re.compile(r'^/(?:[a-z_][a-z_0-9]*|[0-9]+)(?:/(?:[a-z_][a-z_0-9]*|[0-9]+))*$')
# V1 Delay::set_param(Time) writes both channels; get_params persists the two
# channel values. No other legacy key has a qualified field-address alias here.
ALIASES = {('delay', 'time'): {'time_left': '/time_left', 'time_right': '/time_right'}}


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f'duplicate JSON member: {key}')
        result[key] = value
    return result


def read_json(path):
    return json.loads(path.read_text(), object_pairs_hook=unique_object)


def approved_dispositions(text):
    """Read the exact selected scope table, not a remembered catalogue count."""
    labels = {
        'Migrate capability': 'retained',
        'Replace observation implementation': 'observation',
        'Defer from initial product': 'deferred',
    }
    result = {}
    for label, disposition in labels.items():
        rows = re.findall(r'^\| ' + re.escape(label) + r' \((\d+)\) \| ([^|]+)\|', text, re.M)
        if len(rows) != 1:
            raise ValueError(f'expected one accepted scope row: {label}')
        names = re.findall(r'`([A-Za-z0-9]+)`', rows[0][1])
        if not names and not (disposition == 'deferred' and rows[0][0] == '0' and rows[0][1].strip() == 'None'):
            raise ValueError(f'empty accepted scope row: {label}')
        if len(names) != int(rows[0][0]):
            raise ValueError(f'accepted scope row count differs from listed members: {label}')
        for name in names:
            snake = re.sub(r'(?<!^)(?=[A-Z])', '_', name).lower()
            if snake in result:
                raise ValueError(f'repeated scope member: {name}')
            result[snake] = disposition
    return result


def exact_keys(value, keys, label):
    if not isinstance(value, dict) or set(value) != set(keys):
        raise ValueError(f'{label}: expected exact fields {sorted(keys)}')


def string(value, label):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f'{label}: expected nonempty text')


def pointers(values, label):
    if not isinstance(values, list) or any(not isinstance(p, str) or not POINTER.fullmatch(p) for p in values):
        raise ValueError(f'{label}: invalid canonical JSON pointer list')
    if len(set(values)) != len(values):
        raise ValueError(f'{label}: repeated canonical pointer')


def check(schema, mapping, dispositions):
    exact_keys(mapping, ['scope', 'source_schema', 'source_definition', 'contexts', 'qualification', 'modules', 'source_surface', 'known_source_gaps'], 'map')
    string(mapping['scope'], 'scope')
    if (mapping['source_schema'], mapping['source_definition'], mapping['qualification']) != (
        'schemas/project.schema.json', 'ModuleState', 'field_addresses_only'
    ):
        raise ValueError('map must declare the exact source and field-address-only qualification')
    if mapping['source_surface'] != 'generated_schema_only':
        raise ValueError('source surface must not claim the complete persisted V1 surface')
    gaps = mapping['known_source_gaps']
    if not isinstance(gaps, dict) or set(gaps) != {'script', 'audio_script'}:
        raise ValueError('dynamic Script schema gaps must remain explicit')
    for kind, gap in gaps.items():
        exact_keys(gap, ['pattern', 'value_target', 'identity_target', 'source', 'save_source', 'note'], kind)
        for value in gap.values():
            string(value, kind)
        pointers([gap['value_target'], gap['identity_target']], kind)
    contexts = mapping['contexts']
    if not isinstance(contexts, list) or len(contexts) != len(CONTEXTS) or set(contexts) != CONTEXTS:
        raise ValueError('map must cover all three saved module locations exactly once')
    branches = {}
    for branch in schema['$defs']['ModuleState']['oneOf']:
        properties = branch['properties']
        kind = properties['type']['const']
        if kind in branches:
            raise ValueError(f'duplicate schema type discriminator: {kind}')
        parameters = properties['parameters']
        if parameters['additionalProperties'] is not False:
            raise ValueError(f'{kind}: source parameter schema is not closed')
        branches[kind] = set(parameters['properties'])
    if set(branches) != set(dispositions):
        raise ValueError('schema module kinds differ from the selected 0B-07 scope')
    modules = mapping['modules']
    if not isinstance(modules, dict) or set(modules) != set(branches):
        raise ValueError('mapped module kinds differ from schema discriminators')
    for kind, keys in branches.items():
        entry = modules[kind]
        disposition = dispositions[kind]
        fields = ['disposition', 'decision', 'parameters']
        fields += ['v2_variant', 'generated_fields', 'outside_static_keys'] if disposition in {'retained', 'observation'} else (['note'] if disposition == 'deferred' else [])
        exact_keys(entry, fields, kind)
        if entry['disposition'] != disposition:
            raise ValueError(f'{kind}: disposition differs from selected 0B-07 scope')
        expected_decision = '0B-07; ADR-0027' if disposition == 'observation' else '0B-07'
        if entry['decision'] != expected_decision:
            raise ValueError(f'{kind}: missing exact disposition authority')
        params = entry['parameters']
        if disposition == 'deferred':
            if not isinstance(params, list) or len(params) != len(set(params)) or set(params) != keys:
                raise ValueError(f'{kind}: deferred keys differ from schema')
            string(entry['note'], kind)
            continue
        if not isinstance(params, dict) or set(params) != keys:
            raise ValueError(f'{kind}: parameter keys differ from schema')
        string(entry['v2_variant'], kind)
        pointers(entry['generated_fields'], f'{kind}.generated_fields')
        pointers(entry['outside_static_keys'], f'{kind}.outside_static_keys')
        owners = {}
        for key, field in params.items():
            label = f'{kind}.{key}'
            exact_keys(field, ['role', 'targets', 'note'], label)
            if field['role'] not in {'value', 'reference', 'alias'}:
                raise ValueError(f'{label}: unknown parameter role')
            string(field['note'], label)
            pointers(field['targets'], label)
            if not field['targets']:
                raise ValueError(f'{label}: retained parameter has no canonical address')
            alias = ALIASES.get((kind, key))
            if field['role'] == 'alias':
                if alias is None or set(field['targets']) != set(alias.values()):
                    raise ValueError(f'{label}: unqualified alias or alias target')
                for value_key, target in alias.items():
                    value = params.get(value_key, {})
                    if value.get('role') != 'value' or value.get('targets') != [target]:
                        raise ValueError(f'{label}: alias lacks its exact value owner {value_key}')
            elif alias is not None:
                raise ValueError(f'{label}: qualified legacy alias must keep its alias role')
            for target in field['targets']:
                owners.setdefault(target, []).append((key, field['role']))
        for target, uses in owners.items():
            if len([key for key, role in uses if role != 'alias']) > 1:
                raise ValueError(f'{kind}{target}: unrelated parameters claim the same field')
        if (set(owners) & (set(entry['generated_fields']) | set(entry['outside_static_keys']))) or (set(entry['generated_fields']) & set(entry['outside_static_keys'])):
            raise ValueError(f'{kind}: source value also claimed as a generated field')
        ranges = [*owners, *entry['generated_fields'], *entry['outside_static_keys']]
        for left, right in combinations(ranges, 2):
            if left.startswith(right + '/') or right.startswith(left + '/'):
                raise ValueError(f'{kind}: overlapping canonical pointer claims: {left}, {right}')
    return len(branches), sum(len(keys) for keys in branches.values())


def main():
    try:
        kinds, parameters = check(
            read_json(ROOT / 'schemas/project.schema.json'),
            read_json(ROOT / MAP),
            approved_dispositions((ROOT / 'plans/v2/phase-00b-decisions.md').read_text()),
        )
    except (ValueError, KeyError, TypeError) as error:
        print(f'Module parameter field coverage failed: {error}', file=sys.stderr)
        return 1
    print(f'Module parameter field coverage passed: {kinds} module types, {parameters} type-qualified keys in three saved locations; field addresses only, conversion remains unqualified.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
