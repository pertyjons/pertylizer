#!/usr/bin/env python3
"""Exact remaining source routes, not conversion or complete value proof."""
from __future__ import annotations
import re
import sys
from pathlib import Path

import check_state_ownership_coverage as coverage
from check_module_parameter_fields import read_json, exact_keys, string
import check_note_mod_graph_fields as graph_fields
import check_module_parameter_fields as module_fields

ROOT = Path(__file__).resolve().parent.parent
MAP = Path('plans/v2/inventories/project-source-fields.json')
POINTER = re.compile(r'^/(?:[a-z_][a-z_0-9]*|[0-2]|\*)(?:/(?:[a-z_][a-z_0-9]*|[0-2]|\*))*$')
OMISSIONS = {'STATE-0008':'ADR-0013','STATE-0061':'ADR-0013','STATE-0063':'ADR-0013',
             'STATE-0064':'ADR-0013','STATE-0032':'ADR-0018','STATE-0034':'STATE-0034','STATE-0035':'STATE-0035'}
MODULES = {'.instruments[].patch.modules[]':'instrument', '.global.master_effects[]':'master',
           '.global.return_bus_effects[].effects[]':'return'}
OWNER_CASES = {
 'STATE-0004':{'editor.focus'},'STATE-0003':{'project.metadata','project.author'},
 'STATE-0009':{'project.defaults'},'STATE-0007':{'master.bus'},'STATE-0012':{'instrument.header'},
 'STATE-0013':{'instrument.header'},'STATE-0015':{'instrument.performance'},
 'STATE-0016':{'instrument.performance'},'STATE-0017':{'instrument.performance'},
 'STATE-0018':{'instrument.performance'},'STATE-0019':{'instrument.channel_mix'},
 'STATE-0020':{'instrument.channel_mix'},'STATE-0021':{'instrument.performance'},
 'STATE-0022':{'instrument.performance'},'STATE-0062':{'instrument.performance'},
 'STATE-0024':{'patch.metadata','patch.author'},'STATE-0025':{'instrument.node'},
 'STATE-0011':{'master.node'},'STATE-0010':{'return.header','return.node'},
 'STATE-0028':{'instrument.node','master.node','return.node'},
 'STATE-0027':{'instrument.layout_node','master.layout_node','return.layout_node'},
 'STATE-0030':{'patch.edge'},'STATE-0031':{'group.header','group.inputs','group.outputs'},
 'STATE-0033':{'instrument.channel_order'},'STATE-0036':{'project.metadata'},
 'STATE-0037':{'transport.defaults','editor.row_grid'},
 'STATE-0038':{'transport.tempo_change','transport.meter_change'},
 'STATE-0039':{'track.header','track.metadata','track.mix','track.send'},
 'STATE-0040':{'pattern.header','note.header','note.glide','note.expression','note.vibrato',
               'note.ornament','editor.note_lane','clip.point'},
 'STATE-0041':{'pattern.placement'},'STATE-0042':{'transport.section'},
 'STATE-0043':{'return.header','return.metadata','return.mix','return.send'},
 'STATE-0045':{'transport.optional_loop','transport.loop'},
}

def component(case):
    return '.'.join(case.split('.')[:2])

def required_gap(path,owner):
    if owner in {'STATE-0001','STATE-0002'}: return 'native_envelope_10d'
    if path=='.active_instrument_id': return 'focus_sentinel_and_fallback'
    if owner=='STATE-0046': return 'legacy_allocation_floor'
    if path=='.instruments[].category': return 'instrument_category_code'
    if path in {'.instruments[].color','.instruments[].patch.color'}: return 'hex_color_intent'
    if path=='.instruments[].sidechain_source_id': return 'sidechain_source_tap'
    if path=='.song.patterns[].notes[].track': return 'per_note_track_disposition'
    if path=='.song.tracks[].mode': return 'constant_track_mode'
    if '.scripts{' in path: return 'script_slot_dispatch'
    if path.startswith('.song.patterns[].automation[].'): return 'pattern_automation_owner_dispatch'
    return None

def validate(data,schema,ledger,graphs,modules):
    exact_keys(data,{'format_version','source_surface','proof','excluded_owners','limits','fields'},'project field register')
    if type(data['format_version']) is not int or data['format_version']!=1 or data['source_surface']!='generated_schema_only' or data['proof']!='component_addresses_and_explicit_routes_only':
        raise ValueError('unsupported proof scope')
    if data['excluded_owners']!=['STATE-0026','STATE-0044']:
        raise ValueError('source partition changed')
    if not isinstance(data['limits'],list) or not data['limits']: raise ValueError('missing proof limits')
    for limit in data['limits']: string(limit,'proof limit')
    rules=coverage.parse_table(ledger,coverage.MAP_HEADING)
    expected={p:coverage.claim(p,rules)[1] for p in coverage.leaf_paths(schema)
              if coverage.claim(p,rules)[1] not in data['excluded_owners']}
    fields=data['fields']
    if not isinstance(fields,dict) or set(fields)!=set(expected): raise ValueError('remaining source coverage mismatch')
    counts={};owners={}
    for path,row in fields.items():
        owner=expected[path]
        if row.get('owner')!=owner: raise ValueError(f'{path}: wrong source owner')
        status=row.get('status');counts[status]=counts.get(status,0)+1
        if owner in OMISSIONS:
            exact_keys(row,{'owner','status','authority','reason'},path)
            if status!='omission' or row['authority']!=OMISSIONS[owner]: raise ValueError('unapproved omission')
            if coverage.ledger_rows(ledger)[owner][7].strip() not in {'Removed','Runtime session','User settings'}:
                raise ValueError('omission contradicts current ledger')
            string(row['reason'],path+' disposition');continue
        gap=required_gap(path,owner)
        if gap:
            exact_keys(row,{'owner','status','code','reason'},path)
            if status!='gap' or row['code']!=gap: raise ValueError(f'{path}: unresolved mapping must remain {gap}')
            string(row['reason'],path+' gap');continue
        if path.startswith('.song.patterns[].processors[].'):
            exact_keys(row,{'owner','status','reference','constraint'},path)
            reference=path.replace('.song.patterns[].processors[].','.song.note_graphs[].nodes{}.Processor.')
            if status!='graph_field_route' or row['reference']!=reference or reference not in graphs['fields']:
                raise ValueError('processor source route differs')
            string(row['constraint'],path+' route constraint');continue
        if path in {p+'.type' for p in MODULES}:
            exact_keys(row,{'owner','status','reference','constraint'},path)
            if status!='module_variant_route' or row['reference']!='module-parameter-fields.json' or not modules['modules']:
                raise ValueError('module disposition route differs')
            string(row['constraint'],path+' route constraint');continue
        exact_keys(row,{'owner','status','targets','constraint'},path)
        if status!='field_address': raise ValueError('unknown disposition or undeclared gap')
        string(row['constraint'],path+' constraint')
        if not isinstance(row['targets'],list) or not row['targets']: raise ValueError('missing targets')
        seen=set()
        for target in row['targets']:
            exact_keys(target,{'case','pointer'},path)
            case,pointer=target['case'],target['pointer']
            if not isinstance(case,str) or component(case) not in OWNER_CASES.get(owner,set()): raise ValueError('wrong target family')
            for base,context in MODULES.items():
                if path.startswith(base+'.') and component(case)!=context+('.layout_node' if '.position.' in path else '.node'):
                    raise ValueError('wrong module context')
            if not isinstance(pointer,str) or not POINTER.fullmatch(pointer): raise ValueError('invalid pointer')
            if path.endswith('[]') != pointer.endswith('/*'): raise ValueError('array cardinality differs')
            for part in pointer.split('/')[1:]:
                if part.isdigit():
                    role={'r':'0','g':'1','b':'2','red':'0','green':'1','blue':'2'}.get(path.rsplit('.',1)[-1])
                    if '.color.' not in path or pointer!='/color/'+str(role): raise ValueError('not a fixed RGB role')
            pair=(case,pointer)
            if pair in seen: raise ValueError('duplicate target')
            seen.add(pair);owners.setdefault((component(case),pointer),set()).add(path)
    allowed={'.global.return_bus_effects[].id','.song.return_busses[].id'}
    for (kind,pointer),sources in owners.items():
        if len(sources)>1 and not (kind=='return.header' and pointer=='/id' and sources==allowed): raise ValueError('multiple source claims on one target')
    if owners.get(('return.header','/id'))!=allowed: raise ValueError('return-bus identity join differs')
    return len(expected),counts

def main():
    try:
        graphs=read_json(ROOT/graph_fields.MAP);schema=read_json(ROOT/'schemas/project.schema.json');ledger=(ROOT/'plans/v2/inventories/state-ownership.md').read_text()
        graph_fields.validate(graphs,schema,ledger)
        modules=read_json(ROOT/'plans/v2/inventories/module-parameter-fields.json')
        module_fields.check(schema,modules,module_fields.approved_dispositions((ROOT/'plans/v2/phase-00b-decisions.md').read_text()))
        size,counts=validate(read_json(ROOT/MAP),schema,ledger,graphs,modules)
    except (OSError,ValueError,TypeError,KeyError) as error:
        print(f'FAIL: project source fields: {error}',file=sys.stderr);return 1
    print(f'Project-source coverage passed: {size} explicit paths; {counts}; component addresses/routes only.')
    return 0

if __name__=='__main__': raise SystemExit(main())
