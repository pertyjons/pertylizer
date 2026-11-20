# Native sample-map editor component boundary

Status: qualified native GUI component under explicit review waivers and full/
composed gates. This accepts no sampler runtime behavior or whole Phase 10A exit.

## Source and authority

`authoring::sample_map_editor` borrows a captured ProjectSnapshot and its canonical
SampleMap. Every row is the existing SampleZone, with SampleId, SampleZoneId and
SampleZoneSettings intact. No mutable GUI map copy or prepared DSP data exists.
A node inspector follows SamplerDefinition.map into this map-level editor. Shared
maps intentionally retain their existing pooled identity across node users.

Transient context contains open lifetime, project namespace and map ID. The
session also remembers the last presented revision. A selected zone follows its
ID across reorder; a removed zone, missing map or changed context clears it.
A selection token from an older presented revision fails even if the caller
supplies that older snapshot. Equal map/zone ordinals in another open lifetime
never select an object in the current view.

Selection and edit requests have private context/revision fields and are not
serializable. Append carries existing sample/settings but no new zone ID;
Application must allocate one. SetZone carries explicit sample plus settings so
binding edits retain zone identity without an implicit crop clamp. Remove and
MoveBefore use zone IDs, including an optional same-map before target. Moving a
zone before itself is refused. Producers check zone/sample membership, ordering
and region bounds against the captured PCM. Whole-root validation, allocation
custody and publication remain privileged Application work.

The waveform object retains only the selected immutable CanonicalAssetLease and
zone data. A changed PCM binding under the same SampleId/zone yields current
content on the next view. No lease, selection, geometry or cache is added to the
canonical document or EditorMetadata. The model contains no engine/GUI dependency.

## Actual widget witness

The independent `sample_map_editor_probe` uses Project and egui as normal
dependencies. The public `show` function runs real selectable rows and Add zone,
Move up and Remove buttons against the borrowed view. Pointer events execute
these controls; a privileged test host consumes the resulting opaque intent,
allocates fresh IDs and uses the actual prepare/commit owner to publish.

The same widget and projection types render one zone, append a second and render
two. The sampler node's graph/common map reference and nonempty layout metadata
remain identical. Selection stays on its ID through reorder and becomes absent
when that zone is removed. Another test changes the root between click and
publication and requires real revision rejection with unchanged content/revision.
The preview reads current canonical PCM and clips visual amplitude only; asset
bytes are never clamped. This is a component witness, not a native application
or a shipping SampleSelect migration. The later explicit FirstMatch test bridge
now renders multiple zones; see the
[current exit trace](../phase-10a-exit-evidence-trace.md). This component record
does not qualify a shipping consumer or the complete saved-source lifecycle.

Five additional public normal-dependency tests execute in the existing
serialization probe. It retains its separate no-GUI dependency closure. They
cover one/two/empty maps, missing/foreign zones and samples, wrong order targets,
source-region bounds, old frames, another open lifetime with equal IDs,
map changes/removal, binding refresh and a single lease outliving all captures.

## Dependency and execution controls

The crate-boundary harness requires all five projection witness names and all
three actual widget witness names. It checks the GUI probe's normal dependency
graph positively for egui/Project/Core, excludes engines, application, window
backends and audio devices, and matches every resolved version to the workspace.
Both independent consumers run with locked/offline manifests and separate target
folders outside crates. They each receive rustfmt, execution and required-name
checks. The shared runner preserves these checks for the old no-GUI probe.

Quality CI and the documented complete gate add GUI-probe Clippy with denied
warnings and locked Rust 1.100 checks. Its lockfile is seeded from the workspace
and resolved without upgrades; a development offline fresh resolution picked
newer cached versions, which the graph guard rejected. The corrected graph uses
only the workspace package versions. No shipping manifest or dependency changes.

## Qualification and stopping rule

The design and pure-projection reads report no blocking defect under explicit
fresh-context same-family waivers; Claude quota and Gemini client/authentication
failures prevented qualifying readers. The final read found no consequential defect in the actual widget, privileged
test host, fixture graph/CI controls and shared runner. No waiver can
qualify merge to main or release. All 31 Main commands and eleven focused checks in each of four model
compositions pass, with frozen source and exact restoration in both patch orders.
The [verification record](../reviews/phase-10a-sample-editor-quality-results.json)
retains 72/75/88/85/93 Rust hashes and 51 other inputs per composition. No pending
contract proposal is approved or applied by this work.

A wrong-lifetime selection, silent positional fallback, stale-state mutation,
unchecked sample/frame bound, GUI publication authority, unexecuted widget,
unqualified dependency version or false full-sampler conclusion blocks acceptance.
Optional implementation detail does not. The full sampler exit remains open on
frame-positioned selection/context/ordering/seek, policy/refusals and complete
Project-to-Core integration; the rest of Phase 10A remains binding too.
