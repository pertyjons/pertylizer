# Native catalogue closure review

The audit covered stages 0–11 of the [catalogue plan](../native-catalogue-completion.md).
Stage 0 establishes the V2 dependency boundary. Stage 1 accounts for the
register. Stages 2–10 supply the oscillator, filter, envelope, amplifier,
modulator, generator, routing and insert laws. Stage 11 applies instrument
settings across the compiled and live rendering paths. The initial audit reproduced the timing and unison failures below and found
an incorrect MSEG playback claim in Studio. Subsequent independent reviews
examined allocation across targets, overload recovery and receipt attribution.

| Closure question | Evidence |
| --- | --- |
| Does a mid-quantum steal reset voice modulation at the same base frame at 1×, 2× and 4×? | The initial probe obtained 658, 649 and 644.5. The corrected render prepass passes `steal_resets_the_free_running_lfo_at_the_same_base_frame_at_every_rate`. |
| Does releasing a superseded unison key silence the active stack? | The original render fell silent. `releasing_a_superseded_unison_key_preserves_the_active_stack` now matches the held-key control sample for sample. |
| Can two playable nodes bypass one instrument's allocation? | `two_playable_nodes_share_one_instrument_phrase` checks keyed legato and direct exact admission. The exclusive identity-only live owner refuses articulated input before taking ownership. |
| Can an overload erase the held note's filter velocity? | `filter_overload_preserves_the_held_notes_velocity` forces recovery and compares the next sample with a fresh filter at the same velocity. |
| Do compiler diagnostics survive the preset probe? | Both authored aliases compile to the oldest-eligible rule. The v2 receipt records the original instrument and authored choice. Unhosted templates reject instrument-owned claims. |

Agy and Claude independently reviewed the repairs, including release-group
atomicity, delayed queue capacity, preparation storage bounds, event-origin
indices and release-velocity timing. The Studio MSEG help matches the native
curve. The repository checks cover workspace tests, mixed-mode feature
configurations, the evidence simulator and the eight-way JSON feature matrix.
Studio's separate suite passed 91 tests with three ignored.

The field probe covers 548 executable fields. The ten observer settings have
a separate owner. The pinned host qualifies 44 of 68 presets and all 12
templates. The [preset method](../phase-10d-preset-runtime-method.md) and
[template method](../phase-10d-template-runtime-method.md) describe the
evidence and its limits. Shipping integration remains with Phase 10D.
