# Phase 10A Mod Grid MIDI request proposal

Status: explicitly approved by the user on 2026-10-26 and applied to the active
worktree. The [integration record](phase-10a-approved-request-formats.md)
supersedes the preapproval status in the private verification receipts below.
The six earlier approved breaks remain integrated.

## Approved concrete change

The [prepared patch](reviews/phase-10a-mod-midi-request-proposal.patch) adds a
required version-2 MIDI CC component and changes only Mod Grid channel storage
to retain the complete saved zero-based u8 request. Example:

```json
{"midi_cc":{"version":2,"cc":127,"channel":{"channel_request":255}}}
```

Omni becomes a versioned component too:

```json
{"midi_cc":{"version":2,"cc":127,"channel":{"omni":{}}}}
```

The previous unversioned component and one-based channel shape reject clearly;
there is no migration. Other instrument channel selectors and all six previously
approved model contracts keep their meaning. The unfinished Project prototype
stays unversioned; the changed component carries its own required version.

The Rust change adds ModMidiCcVersion, ModMidiChannelRequest and the closed
ModMidiChannelSelection. ModGridConfig::MidiCc gains its required version and
uses the new selection. Repository-local construction, copy, schema and field
witnesses are updated in the patch. No dependency, manifest, unsafe, shipping
route or runtime lowerer changes.

## Why the previous field lost a saved value

V1 MidiCcNode stores None or Some(raw u8). Its actual MidiCcState reads a channel
using min(raw, 15), so requests 16 through 255 are defined and select the last
cell. The previous V2 prototype stored Omni or an already resolved one-based channel
1 through 16. It could not distinguish those saved requests. A clamp into that field would
replace authored data, including dormant data, without an approved decision.

| Authored request | Derived one-based channel |
|---|---|
| None | Omni |
| 0 | 1 |
| 15 | 16 |
| 16 | 16 |
| 255 | 16 |

The request newtype retains its raw integer. Only the named effective read
applies the documented V1 saturation law. Serializing and copying never store
the derived channel instead. The existing Phase 9 runtime lowering refusal for
saved indices above 15 is untouched; storage qualification does not enable that
runtime capability.

## Falsifier and independent witnesses

Any raw request failing round-trip, two requests collapsing in saved output,
a mismatch against the actual V1 cell read, old input gaining a new meaning,
unknown/missing/null/noninteger/out-of-range data accepted, or changed instrument
channel meaning blocks acceptance. Optional future detail does not.

Four new model tests pass for all 256 requests, complete checked Mod Grid
serialization, distinct omni, version and malformed-input rejection. The actual
V1 MIDI CC state test in the existing application conformance consumer passes
for all 256 requests and omni. The isolated complete published-root fixture retains
request 255 and passes its seven ownership, identity, copy and independent
namespace controls. The component field checker and its 39 Python tests pass.
The standalone MIDI proposal retained seventeen component gaps. The combined
approved Delay change reduces that count to fifteen; neither count proves the
root source converter.

The fresh design consultation and implementation read found no defects under
the standing same-family branch-only waiver. The reader's optional Python run
could not create one temporary directory inside its read-only sandbox; the
ordinary external run and complete gate pass all 39 controls. All 45 complete
private repository/conformance commands pass with no warnings or errors. The
[verification record](reviews/phase-10a-mod-midi-request-proposal-quality-results.json)
retains commands, source/log hashes, the exact patch and preservation controls.
The final source/evidence receipt review found no defects and verified all
229 Rust inputs, log receipts, exact patch reconstruction and active baseline
preservation. Main/release review requirements are
unchanged.

## Integration boundary

The approved model is integrated and still refuses a nonempty legacy Mod Grid
pool. This clean versioned model break does not by itself complete Mod Grid
source conversion, descriptor/port and target resolution, tap timing, S007/P07,
or the whole ownership/value exit.
Those remain part of the original 10A goal. No master checkbox is promoted.

## Why separate approval is required

[AGENTS.md](../../AGENTS.md#project-phase-and-compatibility) requires that
"breaking an existing API, persisted format, manifest, wire contract, or
protocol requires the user's explicit approval for that break."
The [six earlier approvals](phase-10a-approved-model-breaks.md) cover their named
contracts. This changes a different MIDI CC component's persisted shape and Rust
field type. The user specifically approved this break on 2026-10-26 together with the
separate Note Delay proposal. Those six prior approvals need no reconfirmation.
