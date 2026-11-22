# Four-project native offline comparison

Reproduce all rows from the repository root with
`python3 -B scripts/compare_native_corpus.py`. The driver checks the manifest
hashes, uses the shipped V1 render and compare commands, and compiles each
converted project in the single-instrument native development host at 44.1 kHz.
It saves the seedless conversion separately, explicitly chooses seed 42 for the
playable V3 copy, reads that envelope from disk, and compares every reopened
float sample by bits. The native render compensates for one priming quantum.
A failed comparison, missing control or refused project leaves its artifacts
in the printed run directory. File publication IDs are fresh on every run.
The engine baseline is commit `5f04c427`. The comparison driver and native
test host are versioned alongside this record. Each new measurements file
records the checkout revision, working tree status, digests of the Python driver
and Rust test host, and FFmpeg version. The recorded run is `native-corpus-udr7vh2w`. V1 receipts and the source manifest identify the input bytes.

## Subtractive voice

The [EVD-0013 thresholds](../../plans/v2/evidence/phase-02/EVD-0013-minimal-patch-equivalence.md)
set the pitch, envelope and band tolerances. The source here is the actual
four-note saw patch. Each isolated note retains its original score position.
The following frame counts distinguish score time, scheduled gate and audible
output. The V1 gate-on column is the inferred 256-frame dispatch block. The driver
requires the first audible sample to be exactly two frames later for these notes. First
audible means the first sample exceeding 0.0001 of the isolated peak.
The V2 scheduled events are read from the admitted exact stream.

| MIDI key | Score onset | V1 gate-on / first audible | V2 gate-on / first audible | V1 / V2 release gate |
|---|---:|---:|---:|---:|
| 57 | 0 | 0 / 2 | 0 / 2 | 16384 / 16538 |
| 60 | 22050 | 22016 / 22018 | 22050 / 22051 | 38400 / 38588 |
| 64 | 44100 | 44032 / 44034 | 44100 / 44101 | 60416 / 60638 |
| 69 | 66150 | 66048 / 66050 | 66150 / 66151 | 82688 / 82688 |

Extending each isolated note by 240 ticks identifies the first sample affected
by release. V1's four observed differences are block-aligned. In V2 each
observed difference is one frame after the independently read schedule edge. For key 69, rounding down the score time
82687.5 to a block boundary would have placed V1's release one block too early.

| Manifest criterion | Outcome | Observation |
|---|---|---|
| CORPUS-0001-P1, pitch | Pass | Positive zero crossings interpolated 200–333 ms after each gate give less than 0.002 cents difference for every key, within the 1-cent limit. Both arms produce 220.00, 261.63, 329.63 and 440.00 Hz to two decimals. |
| CORPUS-0001-P2, envelope | Pass for the musical landmarks | With the carrier removed by the constant-gain control, both engines reach the attack peak in the 10 ms window, decay to sustain in the 210 ms window and sustain at 0.6000 for all four keys. Measured sustain RMS differs by less than 0.00002 dB. Release ends at 230 vs 240 ms from each engine's own gate, within the 10 ms timing tolerance. |
| CORPUS-0001-P3, spectral balance | Open | The whole render differs by +2.032 dB at 40–80 Hz, above the 1 dB limit. The reference band is 59.80 dB below the strongest reference band and therefore inside the 60 dB coverage rule. All other covered bands are within 1 dB. |
| CORPUS-0001-C1, sample-accurate onset | Intended change observed | All four scheduled V2 note-ons equal their score positions. V1's later three dispatch blocks start 34, 68 and 102 frames before those positions. |
| CORPUS-0001-C2, envelope curve | Intended release difference observed | Across the first 250 ms after each arm's own release V2 carries 1.08–1.17 dB more energy. Key 64 crosses 50% of peak at 30 vs 50 ms after release. The threshold crossing measures the path of the release curve at sustain 0.6. |

The original EVD-0013 all-fields envelope screen still flags the 20 ms
difference on key 60 (390 vs 410 ms from each onset). Those elapsed times also
include different gate lengths. EVD-0013 distinguishes that 50% crossing from
a musical landmark. The raw 10 ms RMS decay estimator misses two keys and
returns 310 and 230 ms on the others. To separate carrier ripple from gain,
divide held-note windows by those of the same note with a unity envelope.
The decay endpoint is the first post-peak window within 0.5% of its measured
sustain plateau. This independent control resolves all four endpoints.

For each pitch, the 250–350 ms interval after its own gate lies inside sustain.
Removing the filter and wiring the oscillator directly to the same amplifier
measures the pre-filter control. At 40–80 Hz the actual-level V1/V2 differences
are within 0.005 dB before the filter and 0.023 dB after it. RMS-matching each
window gives differences below 0.007 and 0.023 dB, respectively. These bands
read roughly −100 to −132 dBFS in sustain. The lowest fundamental is
220 Hz, above the measured band. The matched windows bound leakage; they cannot independently
qualify the filter response at 40–80 Hz.

A separate calculation reproduces the whole-render 40–80 Hz difference within
0.01 dB using the comparator's four occupied DFT bins, 4096-sample Hann window
and 2048-sample hop. Both arms use identical window boundaries. Windows
containing either arm's onset account for 100.39% of the signed excess power;
windows containing a release edge account for −0.50%. Smaller contributions
sum to the balance. This localizes the excess in time. An onset window can
contain a previous voice's tail, so it does not identify one DSP kernel as the cause.
All figures are available under `notes`, `low_band` and the original case's
`compare.json`.

## Four-voice allocation

The original eight notes last 1920 ticks at intervals of 480 ticks. The oldest
note ends on the same tick as the fifth attack. V2 admits the release first
and records zero later note-offs dropped because of a steal. Two derived sources separate this tie
from a held voice and a releasing voice. The overlap control extends durations
to 2160 ticks. The releasing control also shortens the first note to 1800 ticks.

Each pitch control raises just one key by a semitone. Comparing it with its
own baseline yields the first and last changed left-channel sample. These are
audible bounds; oscillator phase can affect later use of the same voice. The
native scheduler independently reports the number of releases after a steal.

| Input | Native note-offs after a steal | Result for the four incoming keys 67, 72, 76, 79 |
|---|---:|---|
| Original | 0 | Incoming pitches first affect frames 44101, 55125, 66151 and 77176. The incoming attack can reuse a just-released lane immediately. |
| Overlap | 4 | The last changed frames of previous keys 48, 55, 60 and 64 are 44227, 55252, 66277 and 77302, respectively. Each equals incoming score onset + 127. Under the 128-frame fade the new starts are due at 44228, 55253, 66278 and 77303; the incoming pitch probes first differ 2–3 samples later. |
| Releasing | 3 | The first incoming pitch affects frame 44101; the other three retain the delayed overlap timings. The first releasing voice frees its native note identity before the next attack. |

V1 gives the same four last-changed victim frames in all three inputs:
44159, 55167, 66175 and 77183 for keys 48, 55, 60 and 64. The incoming pitches
first affect 44289, 55298, 66306 and 77314. In native playback the pitch perturbations for the four original earlier notes
and the first releasing-control note persist through frame 141119. Their last
changed samples alone cannot identify where a victim's sound ends.

The four-lane reconstruction below distinguishes physical reuse from a held
note stolen by the scheduler. In both engines the unique pairing on every
input is 48→67, 55→72, 60→76 and 64→79. The best residuals are below −145 dB
relative to the reference; all alternatives are above −13 dB. V2 therefore
reuses the same four lanes on the original even though the tied releases
produce no dropped note-offs. Raising the original ceiling to eight gives
identical native left-channel samples, while the V1 difference signal is
only 0.50 dB below the four-voice render. With free voices available, V2
still reuses a just-released lane at the tie and cuts its release tail. V1's
eight-voice render audibly preserves a different transition. This is a
playback difference on the original arrangement.

**CORPUS-0002-P1 and P2 pass on the overlap control.** The four-voice
render matches the four-lane reconstruction. Raising the ceiling to eight
changes the signal in both engines (residual −0.22 dB in V1 and −2.58 dB
in V2 relative to the four-voice render). The native plan changes from
four to eight instances and later note-offs dropped after a steal fall
from four to zero. Original and overlap WAVs each repeat byte for byte
in separate processes for each engine. This repeats the identified victim
order on the input that actually steals. The original V2 tie gives no
audible ceiling counterfactual on its own. **P3 remains open.**
Across the 10 ms RMS windows in the 50 ms before and after each of the four
incoming score positions, the signed V2 differences range from −4.74 to
+2.37 dB. V1's incoming pitch probes first change 139–189 frames after the
score positions, so these windows include both timing and envelope differences. The manifest gives no numerical tolerance for that envelope claim.

## Mod matrix

Slot 1 retains the triangle LFO at 2 Hz (`lfo-1.out`, native node 20) and the
standard filter cutoff (`flt-1.cutoff`, node 19). The lowered depth is 33.6
semitones at amount 0.7 and zero in the otherwise identical control.
The two native renders first differ at frame 1. Their difference RMS is
4.15 dB below the saved render's RMS. The saved render survives reopen by bits.

FFmpeg's 2048-sample Hann spectral-centroid windows have a 1024-sample hop
(23.2 ms). Across the interiors of the two held notes the V2 centroid ranges
from 168–1812 Hz with the slot active and 483–543 Hz at zero depth. V1 gives
162–1817 Hz and 482–544 Hz on the same controls. The two
centroid maxima in each held note are 0.488 s apart in V2 and 0.511 s apart in
V1, within one hop of the authored 0.5 s period. The full traces are in
`measurements.json`, and `schedule.json` identifies the lowered route.
A depth of zero that preserved the large sweep would falsify this route test.
CORPUS-0003-P1 is supported at the 23.2 ms resolution for period; the full
excursion criterion remains open without an independently declared tolerance.
P2 remains open because the attacks are exactly two LFO cycles apart and
therefore cannot distinguish a phase reset. C1's block-size independence
requires different host partitions and remains untested here.

## Instrument inserts

The V1 settings declare `dst-1` (soft clip) followed by `dly-1` (mono delay).
Conversion places them at nodes 21 and 22 of the instrument channel's insert
graph, outside the voice graph. The reversed control retains the two nodes and
sets channel insert order to 22, 21. Reversal raises whole-render RMS by
5.97 dB in V1 and 6.19 dB in V2. Reopened V2 audio matches in both orders.

To distinguish channel processing from independent voice effects, render the
opening dyad together and sum its two single-note controls. Residual RMS
relative to the dyad is −147.00 dB in V1 and −146.79 dB in V2 with an empty
chain. With distortion alone it is −3.07 and −2.75 dB, and with delay alone
−35.21 and −34.52 dB. Both effects introduce interaction between the two
notes above the dry summation floor. The `post_sum` rows and the two order
control reports retain the underlying measurements.

CORPUS-0005-P1 and P2 pass the dyad controls: either residual collapsing to
the corresponding dry summation floor would falsify shared processing. P4
passes the authored-order control: preserving the node IDs, reversing the
order in the native channel and hearing a change are all required. The P3 tail-presence control requires nonzero wet output after the two-second
transport stop with an exactly silent dry control. Both arms meet it, with
wet RMS 0.00626 in V1 and 0.00686 in V2 (+0.80 dB). The manifest's
individual decay landmarks remain unqualified. C1's incomplete-order refusal is outside
this comparison of two complete orders.

## Conversion reports

Each source and each control retains its full `conversion.json`, including
source paths and dispositions. Counts below apply to unmodified projects.

| Project | Exact | Normalized | Omitted | Unqualified |
|---|---:|---:|---:|---:|
| Subtractive voice | 130 | 109 | 19 | 13 |
| Polyphonic voice stealing | 165 | 126 | 23 | 13 |
| Mod matrix | 122 | 189 | 17 | 16 |
| Instrument inserts | 138 | 113 | 18 | 15 |

## Four-lane reconstruction method

For allocation, render each earlier key paired with each possible incoming key
on a single voice. Score all 24 one-to-one assignments by subtracting the four
aligned lane signals from the original left channel. Accept a physical pairing
only if its residual is below −100 dB relative to the reference and the nearest
alternative is at least 20 dB higher. The dry dyad null establishes that finite
precision can support this separation. Eight-voice controls test whether
the ceiling affects the original and overlap arrangements. Both are rendered
a second time in fresh processes at the authored ceiling.
