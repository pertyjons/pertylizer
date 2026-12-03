# Native corpus follow-up

Run `python3 -B scripts/compare_native_corpus.py`, then pass the directory
containing its final measurements file to
`python3 -B scripts/probe_native_corpus.py <baseline-directory>`. The new
directory contains the source variants, V1 and V2 WAVs where admitted,
conversion reports, native schedules, refusals, edit artifacts and a JSON
measurement report. The frozen source projects and manifest are unchanged.

## Subtractive attack

The four rows use the comparator's 4096-frame Hann windows at the original
2048-frame hop. Each window contains the onset in at least one engine. The
percentage is its group's signed contribution to the excess power across
the entire original render. Other columns are V2/V1 ratios in dB.

| Key | Share | Original | Previous + current played in sequence | Current alone | Current aligned | Filter bypassed, alone | Unity envelope, alone |
|---|---:|---:|---:|---:|---:|---:|---:|
| 57 | 3.37% | +4.16 | first note | +4.16 | +4.16 | +4.05 | 0.00 |
| 60 | 75.31% | +2.41 | +2.41 | −4.52 | −4.58 | −0.35 | −2.45 |
| 64 | −10.16% | −1.22 | −1.22 | +0.15 | −0.12 | +2.14 | −3.46 |
| 69 | 31.88% | +4.12 | −1.43 | −5.25 | −5.14 | −0.17 | −5.72 |

Alignment shifts the isolated V2 waveform until its first audible sample
coincides with V1's, keeping the original FFT grid. It changes these isolated
ratios by at most 0.27 dB. The first note has no earlier tail and no gate
offset. Only one window covers its attack at frame zero, where the Hann
weight is zero. Its near-zero unity-control ratio applies to that window.
The unity control replaces the attack with a hard gate edge. At key 60
its V1 band power is over 500 times the original isolated note's. It
measures sensitivity to replacing the envelope and cannot separate envelope
shape from the changed edge spectrum. At the second
onset the isolated difference even has the opposite sign to the sequence.
Summing the two independent solo WAVs gives −4.51 dB there. The fourth
onset additionally depends on state established before the immediately
preceding note. The raw per-arm energies, including each previous solo, are
in the report. These controls distinguish attacks, preceding audio and
sequence history without assigning a unique implementation fault. Bypassing
the filter across the entire sequence raises the difference to +6.73 dB.
Setting the envelope to unity reverses it to −13.24 dB. The original remains at +2.03 dB against the 1 dB limit.

Moving the isolated first note to beat 0.5 puts its gate at frame 11008 in
V1 and 11025 in V2. Center one 4096-sample Hann window on each engine's
gate and sum squared DFT amplitudes for bins 4–7. The analysis control
multiplies each engine's unity-envelope audio by the same 20 ms raised-cosine
attack. The figures below are unnormalized band energies in that window.

| MIDI key | Filter | Authored V1 / V2 | Common attack V1 / V2 |
|---|---|---:|---:|
| 57 | enabled | 1.05765 / 0.89187 | 0.012292 / 0.012290 |
| 57 | bypassed | 0.91143 / 1.00411 | 0.012992 / 0.012992 |
| 60 | enabled | 0.26162 / 0.06769 | 0.002778 / 0.002776 |
| 60 | bypassed | 0.09315 / 0.04506 | 0.002871 / 0.002871 |

At MIDI 60 the filtered attack after silence, after a shortened preceding
note, and after the original preceding note gives V1 energies of 0.26162,
0.26162 and 0.26145. V2 gives 0.06769, 0.06771 and 0.38619. The shortened
previous note alone has digital silence around the second gate. State and
overlap affect the original result, and the common external curve brings the
isolated carriers within 0.004 dB. The whole-sequence +2.03 dB excess remains
open. These controls do not isolate a unique DSP defect.

## Allocation and transition level

The compiled identity table takes the lowest free index. A release frees
that index for assignment while its audio envelope can still be decaying.
An attack tied with a release therefore reuses that lower lane even with
higher unused lanes. This selection rule is independent of remaining
release energy. The reconstructed lane and older solo have different
subsequent inputs, so their difference cannot isolate the cut tail alone.
The held-note steal path delays the incoming attack while fading the victim. See `identity/table.rs`, `identity/hot.rs` and the
compiled stamping rules in `schedule.rs` under `crates/synth_engine_v2/src`.

Move all durations one tick earlier, leave them tied, or move them one tick
later. Under four voices V2 drops respectively zero, zero and four releases
after a steal. Eight voices drop zero in every case. The four/eight signal
difference is digital silence, digital silence and −2.80 dB relative to the
four-voice signal in V2. V1 measures about −0.50 dB in all three cases.

The working screen uses ±1 dB in every 10 ms RMS window within 50 ms of
each transition. This gives a directly testable local level tolerance in
the same dB units as the previous comparison. It is a proposed screen,
not a manifest amendment. On the original, the range relative to score time
is −4.74 to +2.37 dB. Anchoring each arm on the first sample changed by the
incoming pitch probe gives −4.11 to +4.25 dB, with a failure at every
transition. Pitch-tag onset is an observable proxy for the incoming voice.
The report retains before/after windows and solo-versus-paired RMS and timing
for all four lanes. A solo's last nonzero sample bounds its uninterrupted
tail. It cannot identify the final acoustic contribution of that voice in a
coupled render. On the held-note overlap control the incoming-anchored
range is −3.13 to +3.53 dB; all four transitions again exceed the screen.

In the four one-lane tied pairs, a zero-velocity incoming note renders
digital silence alone. Subtracting its paired render from the previous solo
measures the displaced waveform. Over the first 50 ms from the score tick
the RMS of that difference is −22.34, −22.95, −23.25 and −23.60 dBFS in
V2. V1 gives −22.56, −23.14, −23.37 and −23.72 dBFS. Subtracting both the
ordinary incoming solo and the surviving tail control from the audible pair
leaves −21.29, −29.33, −20.37 and −21.46 dBFS in V2. That residual includes
the incoming oscillator's state history. The displaced waveform alone cannot
explain the full transitions.

## Modulation

The controls use one voice and the same key twice. Moving attack two from
1 s to 1.125 s separates phase restart from continued running by one quarter
of the 2 Hz cycle. Compare spectral-centroid traces 80–280 ms into attack
two against attack one and against attack one shifted by 125 ms. RMS
distances use semitones of centroid frequency. In the shifted arrangement
V1 measures 0.75 against the restart reference and 16.57 against continued
running. The initial V2 implementation measured 17.07 and 0.03 respectively.
With assignment reset enabled in the development host, V2 measures 0.08
and 17.04. The aligned control favors
the restart reference in both engines because two complete cycles elapse.
At zero depth both distances are below 0.03 semitones. The released and
reassigned voice now satisfies P2. A 48 kHz engine test holds another voice
throughout reassignment and compares its phase against an uninterrupted control.

The longer held note gives the following centroid extrema and mean peak
intervals. Complete excursions above the measured midrange supply the peaks.
The 2048-sample analysis windows have 21.53 Hz bin spacing and a 23.22 ms hop.
Centroids are weighted averages and can fall between bins.

| Slot amount | Compiled depth | V1 range (Hz) | V2 range (Hz) | V1 / V2 period (s) |
|---|---:|---:|---:|---:|
| 0 | 0 semitones | 482–484 | 482–484 | no sweep |
| 0.35 | 16.8 semitones | 264–915 | 263–912 | 0.497 / 0.502 |
| 0.7 | 33.6 semitones | 158–1681 | 156–1666 | 0.499 / 0.503 |

Both active depths satisfy this investigation’s proposed screen of one hop from 0.5 s and one
semitone between corresponding centroid extrema. Both the active and zero-depth shifted projects give
bit-identical native stereo output under fixed 256, fixed 64 and repeating
1/37/128/255/13-frame callbacks, supporting C1 for these partitions.
P1 meets the working screen; the repository has no independently accepted
excursion tolerance. Individual peaks are resolved to a hop. Averaging
five or six intervals quantizes the means in steps of about 4–5 ms. The
third decimal cannot establish a rate difference between engines. One hop
on the mean allows a period error of 4.64%. The largest measured error
is 3.1 ms.

## Insert state and authoring

The original and dry projects use the windows specified in EVD-0004.

| Seconds | V1 wet dBFS | V2 wet dBFS | V1 dry dBFS | V2 dry dBFS |
|---|---:|---:|---:|---:|
| 0.60–0.95 | −26.25 | −25.49 | silence | silence |
| 1.20–1.45 | −14.79 | −14.01 | −64.55 | −55.76 |
| 1.70–1.95 | −29.00 | −28.09 | silence | silence |
| 2.45–2.70 | −49.87 | −48.96 | silence | silence |
| 3.20–3.45 | −70.72 | −69.80 | silence | silence |

V1 reproduces the reference landmarks. V2 retains the gap and late repeats,
0.76–0.91 dB louder in these windows. The last three wet windows fall by
about 20.9 dB per 0.75 seconds in both arms. The dry V2 tail in the
1.20–1.45 s window is 8.80 dB stronger than V1.

The final dry note alone gives −64.55 and −55.88 dBFS in the fixed
1.20–1.45 s window, a difference of 8.67 dB. Extending its gate locates
the first changed sample at frame 49408 in V1 and 49614 in V2. V2 schedules
release at 49613. Even over the first 10 ms from each release, V2 remains
about 3.1 dB louder. The isolated note reproduces most of the original
8.80 dB difference without either insert.

A native graph edit omitting the delay fails candidate validation before
compilation. Its diagnostic now includes the graph and missing node ID.
Applying the complete reversed order through the application service,
then undoing it, produces the same WAV bytes as the independent reversed and
original controls. Both application revisions are separately saved, read back,
validated, compiled and checked against the in-memory audio. An incomplete V1
order explicitly appends the missing delay during conversion under
`v1_embedded_patch_settings_and_order_v1`. The resulting audio is byte-identical
to the complete-order WAV in each engine. C1's compilation-refusal wording
does not hold for converted V1 input. Native edits receive the intended refusal
earlier, during candidate validation (graph 9, missing delay node 22).

## Tempo map

The converted six-note project renders. MIDI keys 60, 62, 64, 65, 67 and 69
occur on consecutive quarter notes. The exact native schedule is 0, 25725,
44100, 58800, 73500 and 95550 frames. Each isolated V2 onset first exceeds
0.0001 of its peak one sample later. Integrating the native linear-period
ramp from 90 to 180 BPM over the first two beats gives those first three
positions; the following intervals are 14700, 14700 and 22050 frames.
V1's isolated onsets are 1, 23809, 40705, 55297, 70145 and 92161. The
conversion explicitly reports the ramp interpretation. The elapsed offset
persists after the ramp: the last four V2 onsets are 3356–3504 frames
(76–79 ms) later. P1 passes for unequal spacing and the later tempo step.
P2 passes for the association of the six score ticks with their ordered
pitches. The local attacks in the full render coincide with the isolated
onsets; interpolated positive crossings 20–70 ms into each full-render
attack recover each authored pitch within one cent in both engines.
C1 classifies exact in-ramp V1 timing as unsupported. The converter records
the ramp as unqualified and chooses linear period for native playback. The
post-ramp offset is a timing difference outside C1: absolute post-ramp V1
sample parity fails even though note order and subsequent tempo are preserved.

Removing ramp interpolation gives V1 inter-onset intervals of 29184,
29440, 14848, 14592 and 22016 frames. V2 gives 29400, 29400, 14700,
14700 and 22050. Removing only the final tempo change instead gives V1
intervals of 23808, 16896, 14592, 14848 and 14592, against V2's 25725,
18375, 14700, 14700 and 14700. The step-only absolute timing difference
stays within 216 frames. The ramp-only control already differs by 3396
frames at the third attack. Each onset in the complete control also occurs
at the solo onset for the corresponding note.

## Two tracks on one instrument

V1's original dual-track signal equals the sum of the two solo placements
to −146.77 dB relative RMS. The half-gain solo is 6.02 dB quieter. Native
conversion succeeds but compilation refuses track 11 because the authored
tracks have different shared-instance controls. Removing either placement
alone keeps both track definitions and gives the same refusal.

Setting both gains to unity isolates allocation. With eight voices the
dual-track render equals the sum of the solo renders exactly in each engine.
With one voice the residual rises to +7.35 dB relative in V1 and +8.34 dB
in V2: the tracks contend for the same voice capacity. This supports shared
allocation with matching controls. The original unequal-gain V2 case remains
blocked. The unmodified conversion reports retain 129 exact, 116 normalized,
19 omitted and 16 unqualified entries for this project, and 153, 121, 21
and 14 respectively for the tempo map.

Reversing the source track declarations preserves the V1 PCM at one and
eight voices. Applying distortion to the shared instrument changes the
half-gain solo ratio from −6.02 dB dry to −0.99 dB wet. Subtracting half
of the unity wet solo from the half-gain wet solo leaves −15.51 dBFS.
Subtracting both wet solos from the wet pair leaves −8.83 dBFS. V1 resolves
the voice's track, applies its static gain, sums the voices, then processes
the instrument effects. These nonlinear controls distinguish that ordering
from separate wet solos and a fader after the common insert.

**Decision deferred (2026-11-23).** The proposed track-gain field in V2's
note-on protocol is on hold. Revisit it once the intended V2 behavior is
defined: where track volume acts relative to shared instrument effects and
whether moving the control affects notes already sounding. Matching V1's
static gain alone is insufficient reason to extend the protocol.

## Keyboard-panned stereo voice

The unmodified CORPUS-0006 project renders 110250 stereo frames at 44100 Hz
in each engine. In the 100–300 ms sustain window after each note starts,
left/right energy ratios are +4.598 dB (MIDI 36), 0.000 dB (60) and
−4.598 dB (84) in both renders. The native regression test
`keyboard_panner_routes_each_note_to_the_authored_stereo_inputs` checks these
windows after full project conversion.

Swapping the two destination cables swaps every output sample in each engine.
Connecting only the left or only the right input copies that side to both
channels. With both sides present, adding a third cable from the amplifier to
the common input leaves the output identical to the original in each engine. The follow-up driver checks
all four cable variants sample by sample and records the measured ratios under
`keyboard_balance_db` in `measurements.json`.
