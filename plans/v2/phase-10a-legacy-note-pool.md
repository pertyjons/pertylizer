# Phase 10A captured Note Grid pool topology

Status: bounded source capture and topology delivery verified. This prerequisite does not close any
Phase 10A exit criterion. Whole Work and P07 obligations remain active.

## Falsifier and source boundary

After [configuration reconstruction](phase-10a-legacy-note-config.md), capture the
actual Song.note_graphs array and reconstruct its authored graph metadata,
local node identities, drawn connections and effective V1 terminal. A different
terminal from actual NoteGraph.rebuild_derived/stream_output_node, lost inert
node, silently ignored unknown field, ambiguous normalized identity, accepted
invalid edge or owned next collection entry before its capacity check falsifies
this component. A false claim or unfillable contract hole blocks acceptance.
Optional implementation detail does not.

The non-serializable SavedLegacyNotePool API owns exact input text, including
outer whitespace, and exact graph/configuration text. Its typed byte budget is
checked before ownership. Nested graph objects borrow raw containers; bounded
visitors retain only borrowed values until graph/node/edge limits pass. Node
maps and metadata maps reject duplicate normalized u32 keys, including differently
spelled keys for the same identity. Per-graph and aggregate node/edge capacities
are caller-owned capture policy, not runtime or physical heap qualification.
Graph IDs are unique in the pool; local node IDs may repeat across graphs.

Required graph id/name and actual defaults are checked through closed objects.
Colors map RGB to opaque RGBA. Descriptions, absent positions and present canvas
coordinates survive; coordinates use actual source f32 reconstruction. Orphan
node descriptions/positions refuse. The configuration adapter retains existing
Main Chord/Arp refusals and source/raw/default receipts. No pending serialized
proposal changes or approval is inferred.

## Effective terminal and semantic ports

Validate actual V1 drawn-edge rules: existing endpoints, valid stream/value
interfaces, one stream consumer, one writer per addressed input and acyclic
all-signal edges. V1 selects the longest NoteStream chain; ties retain the
smallest SOURCE terminal ID. Compute that before any native ID allocation.
Disconnected nodes remain authored data, and no stream-emitting terminal means
untouched source notes. Graph order and connection order do not become identity.

ProbabilityGate source control index zero maps to semantic threshold; Script
indices zero through three map to in1 through in4. Connections retain their
original u8 to_input, its defaulted flag and source occurrence index separately
from the semantic input. V1 ignores to_input for NoteStream; preserve that raw
value without giving it execution or persistent identity meaning.

This validates drawn source topology only. Native non-edge dependencies, Script
compilation and resource admission must run during subsequent preparation. An
uncompiled Script remains authored source here; this capture is no execution
permission, native validated root, revision publication or audio qualification.

## Delivery and remaining work

The authored design consultation found no consequential defects in output
selection or the source/native boundary. The first code read found a map-key
ownership-before-capacity defect. A key seed now refuses a full map before
requesting key decoding; an escaped oversized-key control checks that ordering.
The focused reread accepted the repair after inspecting actual Serde dispatch.
Reviews use a fresh same-family branch-only waiver: Claude quota remains
unavailable and Gemini client/auth is not available. The waiver cannot qualify
merge or release. The final fresh semantic evidence read found no consequential defects in the
selected logs, frozen hashes, counts, exact tree reversal/reapplication or
bounded conclusions; its receipt is in the quality record.

## Recorded checks

The [quality record](reviews/phase-10a-note-pool-quality-results.json) selects all37
complete-repository-plus-consumer commands from one uninterrupted post-repair
run. All pass without warnings on identical158 modified/untracked Rust inputs
and82 other recorded inputs. The application oracle has139 passing tests,
including six new actual V1 pool controls; the isolated plain consumer has27,
and Core without default features has548 passing tests and one ignored test.
The existing sampler bridge remains25 tests; this step adds no audio control.
The documentation unit suite has52 passing tests.

Both isolated proposal trees pass eight checks each. The [whole-tree proof](reviews/phase-10a-note-pool-patch-application-results.json)
records exact forward/reverse/reapplication from the1808-file pre-record base;
the editor variant has1809 files and the all-proposals variant1816. Original six
proposals and both existing Rust integration supplements remain byte-identical,
unapplied to Main. No new integration supplement is needed for this capture API.

Pre-repair development checks are excluded. The first check used a nonexistent
PortKey constructor, corrected to its existing checked conversion. The first
gate driver was stopped for the capacity repair after its Cargo child was
observed terminal; no active compiler was interrupted. Its exit137 and partial
logs remain recorded. A NUL-delimited baseline correction recovered an omitted
Unicode filename only after its bytes matched the preceding full-tree proof;
the asset was unchanged. All1804 starting files remain, with changes limited to
the declared component and delivery records. No index, commit or branch action.

The next integration must allocate fresh graph/node/edge/layout IDs from the
original owner's private candidate, attach layouts, bind pattern/note references
and preserve or explicitly refuse shadowed retired racks. It must run native
analysis/compiler admission and publish one checked snapshot. Actual saved-pool
audio, copy/reload, stale/foreign/failure atomicity and private proposal composition
remain required. Existing timeline refusals remain until that integration.
