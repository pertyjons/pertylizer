# Root Script slot aliases

Status: method accepted for implementation by the bounded independent
[design review](reviews/phase-10d-script-slot-alias-design-review.txt); not phase
exit or independent implementation acceptance.

The current-loader control accepts every String key whose Rust u8 parse is one,
including "01" and "+1". ModuleState.scripts is a BTreeMap. Session.apply_patch
visits it in sorted key order, attempts each program, keeps the prior program on
compile failure, and applies saved parameters after all attempts. Successful
set_script remaps surviving knob values by name; changing a declaration default
does not reset a surviving knob. A removed and reintroduced knob gets a new
source default. These claims must be checked against actual Session and module
controls, not inferred from the converter.

## Proposed conversion

- Census all numeric-one source entries before selecting native source. Reserve
  the sorted union of all parsed declarations and valid saved knob keys. Compiler
  ordinals and display labels never supply native identity.
- Retain the last successfully compiled entry as the native source and binding
  selector input. Failed later entries have explicit invalid-program omissions
  and their exact text remains in the source report. If no entry compiles, retain
  the last String entry as non-executable authoring text. Missing or malformed
  strings keep their existing default/leaf diagnostics.
- Replay successful declaration remaps in order off-thread with the pinned
  ScriptParams law. Preserve finite surviving source defaults that differ from
  the selected declaration default as explicit logical native values. Their
  source origin is the program that introduced that surviving value, not a
  fabricated saved knob leaf. A removed/reintroduced name resets its source
  default but retains its one fresh native reservation within this conversion.
- Restore saved keys after this replay with the existing active-descriptor alias
  lookup and native-value policy. A valid later saved value shadows carried
  defaults; a foreign SampleId does not write. Invalid/nonfinite saved active
  values use the already declared native sparse default policy, with diagnostics.
- Successful replaced source entries are source-shadowed, not source-ignored.
  Failed nonselected programs are invalid-program omissions. The selected invalid
  fallback stays authored native text with compilation/execution diagnostics.
  Explicitly report alias spelling normalization and default remap differences.
- Keep one native Script state, complete source/report retention and the existing
  Control/AudioStereo structural domains. Do not persist bytecode or replay state.

## Falsifier and stopping rule

For each kind, compare successful-then-failed and failed-then-successful aliases,
default changes, reordered declarations, removal/reintroduction, saved aliases and
foreign SampleIds against actual V1 loading and module getters. Native source
must equal V1's last successfully installed source when one exists; finite
surviving default values must agree before saved requests. With no successful
source, native text must equal the final authored String and no active program
may be invented. All candidates and their disposition must remain inspectable in
the report. A different chosen program, stale/remapped knob identity, wrong
carryover/reset, silent discarded text or invented scalar blocks acceptance.
Optional implementation detail does not. Root-level publication, all other 10D
work, full gates and independent uncommitted implementation review remain due.
