# Phase 10A saved note request value trace

Status: bounded source/value evidence, 2026-10-25. This does not close the
exhaustive ownership or reference exit.

## Falsifier and exact scope

For V1 Arpeggiator.octaves and Chord.count, losing any raw u8 request, replacing
it by its effective count, dropping an inactive Chord interval, reconstructing
a different omitted default, admitting an invalid V1 request token or changing
the configuration during publication, reload or independent copying falsifies
this trace. Wrong source-to-target assignment also blocks acceptance.

These two request leaves occur in STATE-0044 pooled graphs and the STATE-0040
processor vocabulary. This trace qualifies the shared configuration conversion
and native publication/copy path. It does not prove every pool/rack source join,
topology, event timing, source ordering, random fidelity or full project opening.

## Actual sources and canonical destinations

| Source | Canonical destination | Retention and effective law |
|---|---|---|
| `.song.note_graphs[].nodes{}.Processor.Arpeggiator.octaves` | `NoteGridConfig::Arpeggiator.octaves: ArpOctaveRequest` | Store raw u8 unchanged, including 0 and 255. Only the effective playback view clamps to 1..4. |
| `.song.note_graphs[].nodes{}.Processor.Chord.count` | `NoteGridConfig::Chord.selection: ChordSelection::Prefix(ChordPrefixCount)` | Preserve raw u8 as an explicit request and retain all eight ordered signed intervals. The effective prefix caps at the actual bank length, matching V1's accessor. Native All intent is separate. |

The source structs and real Serde defaults are in
`crates/synth_sequencer/src/note_processor.rs`. The closed source reader and
converter are `authoring/saved_note_config/{source,projection}.rs` in
`synth_project_v2`. Their source receipts distinguish explicit retained or
interpreted values from omitted defaults. The approved types are in
`crates/synth_project_v2/src/note_grid.rs`; their six-scope
[authorization](phase-10a-approved-model-breaks.md) is already received.

## Executed joins

`crates/synth_project_v2/tests/note_request_source_values.rs` reads actual V1
`NoteModuleConfig` for every u8 request on each leaf. It independently materializes
the real V1 Serde result, converts that complete serialization and compares it
with conversion of the sparse original source. This tests actual constructor/
Serde default reconstruction without making a descriptor table its oracle.

For Chord the bank has eight distinct signed values. Every request retains the
entire bank and its raw Prefix; the effective native interval sequence equals
the actual V1 Chord.intervals() sequence. Arp retains every raw request and its
separate 1..4 view. Both receipts retain the explicit raw text and projected
request. Omitted octave/count inputs separately check real defaults 1 and 3,
absence of invented raw text and Defaulted disposition.

Every case prepares a real canonical pattern rack, commits through the actual
revision owner, reloads the strict public canonical JSON boundary and copies
the published document into a fresh namespace with the actual independent-copy
service. The stored configuration remains equal at each step, and the old
capture/source owner remains unchanged. Invalid negative, over-u8, fractional,
exponent, null, boolean, string and container tokens fail both the actual V1
reader and the source converter with a field-qualified diagnostic. A wider
native Prefix domain does not widen accepted V1 count input.

## Address-register reconciliation

The [Note/Mod component register](inventories/note-mod-graph-fields.json) now
addresses these two leaves directly: 104 source paths, 87 addresses, 17 named
gaps. Its proof remains serialized component addresses only. Value evidence is
the separate joined test above; the counts are not a completion percentage.

The component Rust witness reads the register unchanged. It no longer rewrites
the layout graph pointer or carries hidden proposal-only reservations. Approved
layout v2 fields and native Chord All intent have explicit target reservations;
the actual Prefix witness supplies the V1 count address. The Core dependency
boundary names the new test explicitly and still rejects V1 in normal/build
dependencies under all features and targets. The register identifies
the integrated root while retaining its component proof scope. Mutation controls
refuse old graph pointers, stale unapproved scope, count-as-strum, count-as-All
and an unjustified stronger root/conversion claim.

Delay raw requests, MIDI selector, hosted descriptor, target, input ordinal,
source identity/port, layout partition and other previously named obligations
remain open. Group-color approval does not erase the separate text/spelling/
invalid-Some conversion question. Focus/cursor component gaps require their own
existing source-evidence reconciliation, not inferred promotion here.

## Delivery and stopping rule

Review these exact source joins, address changes and conclusions against the
current implementation. Run the complete repository gate for the source-ingress
change and the checker mutation controls. A false value claim or missing source
join blocks acceptance; optional implementation detail does not. The existing
fresh-context same-family branch-only review waiver applies while a qualifying
different-family reader is unavailable. It cannot qualify merge or release.
No new API/serialized break, unsafe code or shipping consumer is introduced.
The full [10A trace](phase-10a-exit-evidence-trace.md) remains binding.


## Recorded result

The [quality record](reviews/phase-10a-note-request-value-quality-results.json)
retains all 41 passing commands on frozen Rust/evidence inputs, exact source
hashes, the bounded source review and dependency-control reread. Both reads
report no consequential defect under the documented branch-only waiver. The
first full attempt correctly rejected the unnamed V1 oracle consumer; the exact
allowlist repair retains all normal/build exclusions and the complete gate was
rerun. Only the repaired full run qualifies this result. No master checkbox
changes: six remain checked and two open, with full Work/S007/P07 still binding.
