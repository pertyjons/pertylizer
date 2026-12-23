# Studio Analyze

**Status:** A1–A4 have implementations. A5 is under investigation. Planning baseline `973d45a4`, 2026-12-23. Studio initially showed an
illustrative Analyze view. A1–A5 below describe delivery within the
[Studio view priorities](v2/ROADMAP.md#view-priorities). The
[workspace specification](../crates/pertylizer-studio/workspace-spec.md)
governs session behavior.

## First session

Open Analyze from Patch Editor, play a short note and release it. Inspect the
attack after the sound ends. Pin the spectrum as A, change cutoff and play
again. Compare B against A while listening. Freeze B and zoom into the same
time interval across all plots. Return to Live without losing A.

## Workspace

Use the Patch Editor and Samples tool-window layout. Put **Sources** and
**Captures** on the left, plots in center tabs and an **Inspector** on the
right. Keep source, signal path, mode, reference and data quality visible
when side panels collapse. Allow small scopes, spectra and meters to detach.
A detached tool stays pinned unless the user enables Follow selection.
Keyboard audition, observation target and reference A are independent.

| Mode | What the plots show |
|---|---|
| Live | The selected signal aligned to estimated playback, with Hold last note available after release. |
| Freeze | One immutable interval of recent PCM shared by every plot. Playback and live history continue independently. |
| Render | A reproducible test note with explicit settings, captured off the audio thread. |

| Tab | Displays |
|---|---|
| Overview | Waveform, triggered scope, spectrum, peak and RMS |
| Time | Stereo, L, R, sum and Mid/Side, envelope, transients, pitch confidence and tuned target |
| Spectrum | Log frequency, peak hold, A/B overlay, signed B minus A in dB, harmonics, THD, octave bands and centroid |
| Spectrogram | Time and frequency heatmap with linked readouts |
| Stereo & Levels | Vectorscope, correlation, balance, width, true peak, clips and supported LUFS windows |

Hover reads a position. Selecting a range changes the analysis interval.
Show the FFT window, note-off and loop boundaries when known. Link plots in
seconds or Hz within their respective domains. Preserve gaps for unreliable
pitch and unavailable values for mono stereo metrics or short loudness windows.

## A1 — Live instrument analysis and Hold last note

Start with keyboard audition of one instrument, its channel tap and an
Overview with scope, spectrum and peak/RMS. Include Freeze, Hold last note
and a pinned spectral reference in this first working version.

### Hold last note

- Keep a bounded rolling history of raw PCM on the analysis worker. Start
  with a few seconds as a sizing experiment. Budget by rate, channel count
  and memory, and show how much of a long note remains.
- Track onset, release and the audible tail separately. After a normal end,
  retain the latest valid note interval and label it **Held** with source,
  key, duration and any truncation. Silence after playback must not erase it.
  Do not invent note boundaries on a continuous mix.
- A new note resumes Live automatically. Freeze keeps the viewed interval
  fixed across new notes. Pin A before replacing a held note to keep it for
  comparison. Releasing Freeze returns to the current live or held interval.
- A stop, interrupted take or lost source must be distinguishable from a
  completed note. Keep the original identity on retained data. Never join
  unrelated playback sessions, fill missing frames with invented audio or
  retarget by name. Clear session data on document close.

### Signal and rendering path

1. Arm [audition telemetry](../crates/synth_native_render/src/owned_patch/jobs/audition.rs)
   before rendering. Transfer the consumer, matching plan and observation map
   to the analysis worker. Distinguish a reused playback plan from a new note.
2. Resolve a stable target through the [observation map](../crates/synth_native_render/src/owned_patch/jobs/observation.rs).
   Use one raw reader per physical tap. Drain it once through
   [poll_target_samples](../crates/synth_native_render/src/owned_patch/jobs/observation_hub/meters.rs)
   and share the block across analyzers. Read cached meter values. Prevent a
   competing meter drain or a peak-only subscription from changing the signal.
3. Track render position and queued device frames as in
   [arrangement playback](../crates/pertylizer-studio/src/app/playback/worker/transport.rs).
   Drain promptly even when the display is slow. Align history to estimated
   playout. Mark dropped frames and reset windowed analysis at discontinuities
   and generation changes. Distinguish lost audio data from skipped repaints.
4. Use [native analyzers](../crates/synth_native_render/src/analysis.rs) and a
   shared pert-ui painter for [VizScene](../crates/synth_native_render/src/viz.rs).
   Cache static geometry separately from traces. Publish the latest display
   state separately from playback control messages. Keep analysis, allocation,
   blocking and UI work off the audio callback.
5. Offer L, R, Mid and Side early so opposing channels remain inspectable.
   Store source, key, time interval, channel mode, sample rate, FFT size,
   window, smoothing, gain and floor with A. Flag changed source or pitch.
   Explain incompatible settings and offer recapture. For region averages
   combine power before converting to dB. Mask differences below the usable
   floor. Keep listening gain independent from analysis and export.

### A1 acceptance

- Play a short note, release it and wait beyond the rolling history length.
  The attack remains inspectable. Play another note during Freeze. The frozen
  interval and pinned A stay unchanged. Resume and verify the new note.
- Test long notes, fast retriggers, silence, cancellation and source removal.
  Verify truncation and loss indicators, and no stale result replacing a new one.
- Compare rendered PCM with observation off, active and stalled. Require
  bit-identical output. Force a gap and verify no FFT window crosses it.
- Check an impulse against estimated playout at low and high queue depths.
  Aim for one display frame of alignment. Measure analysis time, painting,
  dropped frames and underruns separately on a dense patch. Try 60 Hz for
  scope and meters and 30 Hz for spectrum as repaint targets.
- Check a known sine, anti-phase stereo, near-zero delta for identical steady
  signals and the expected band change after filtering. Compare painter
  geometry with the scene's SVG output at 1280 × 820, 900 × 600 and 640 × 480.

## A2 — Mixer and transport

Connect pattern and arrangement playback. Reconcile plan replacements,
removed sources and shared channel aliases. Show the real tap and voice
instance. Tracks can share one post-fader channel. The current
[FloatHeadroom route](../crates/synth_native_render/src/owned_patch/route.rs)
measures master after the fader without a limiter. Test both Mixer and
Analyze subscription orders, detached source loss and channel rebinding.
Explore latency-aligned voice versus channel comparison.

## A3 — Render and compare

Capture instrument identity, revision, signal path, played and mapped key,
expected frequency from tuning, velocity, hold, tail and sample rate. Verify
velocity delivery since manual audition uses 127. Render to bounded PCM,
allow cancellation and reject late results by request identity. Support
Play A/B, range audition, WAV export and JSON metrics from the named capture.
Test reversed completion order, changed selection, unsupported patches and
silent renders against the [V1 workflow](../crates/pertylizer/src/gui/analyze.rs).

Add interactive series and annotations with pert-ui-extras Plot and PlotLink
where useful. Studio currently enables only the document feature. Review the
plot feature separately. Share domain values across detached runtimes.

## A4 — Detailed analysis and Samples

Complete the remaining tabs. Check [V1 metrics](../crates/pertylizer/src/audio/analysis/mod.rs)
against fixtures before adapting missing algorithms. Reuse waveform mipmaps
and measure heatmap drawing cost. Support raw sample PCM and explicit map
zone audition. [Sample preview](../crates/pertylizer-studio/src/app/playback/worker.rs)
bypasses engine telemetry and needs its own feed. Test Echoing, loop bounds,
source rates and links back to the selected zone.

## A5 — Cable probe feasibility

Inventory existing voice outputs, channel taps and authored monitors first.
Investigate arbitrary cable probes as a separate engine design. Verify cost,
signal identity and unchanged sound before promising support. Opening Analyze
must never silently insert a monitor into a project.

### A5 discussion draft · 2026-12-23 · baseline 07c97e56

No GUI choice or engine extension is approved yet. Review the interaction
with Per before implementing GUI changes. A5 investigates feasibility.
Standalone windows and module resizing are deferred for A5.
The following delivery order is proposed only.

1. **Existing taps.** Inventory the active ObservationMap for audition and
   transport. Start with one selected voice output or authored audio monitor.
   Resolve aliases to one physical reader. Keep project, graph, node/port,
   voice instance and plan generation distinct. Handle mono and stereo and
   use the tap rate for analysis, duration and playout. Reject unsupported
   shapes explicitly. Invalidate lost or rewired sources and retain the
   original identity on held or frozen data.
2. **Patch and Analyze.** Show a live graph inside a movable, fixed-size
   monitor card with Freeze, display choice and Open in Analyze.
   List monitors in Sources. Share collected data and the 2D painter between
   views. Aim for simultaneous monitors with bounded storage and explicit
   capacity feedback.
3. **Permanent monitor.** Offer V1's Insert Signal Monitor on a compatible
   cable and manual wiring from the module library. Explore inline
   pass-through and parallel branches. Preserve sound, support undo and
   persist only supported authored state. Opening Analyze never edits a
   patch. A module family with presets and a universal card are alternatives.
4. **Temporary probe.** Explore right-click on a cable or module output
   with a small canvas graph and an Analyze action.
   Keep the project unchanged. Investigate arbitrary probes separately
   against ADR-0027 and SOUND-INV-022. Never read arbitrary scratch buffers.
   Investigate explicit conversion to a permanent monitor where supported.
5. **Signal-specific views.** Choose by resolved signal, units and layout,
   with compatible overrides. Audio uses scope, spectrum, spectrogram or
   levels, with stereo correlation and vectorscope for stereo. Controls use
   signed or unsigned traces and values, pitch uses its declared units and
   Hz only with a reference. Gates show transitions, triggers show events.
   Notes could use a piano roll, velocity and event list. Hide irrelevant
   tools. Non-audio capture needs separate feasibility work.
6. **Later comparison.** Compare two points before and after a processor
   using synchronized freeze and zoom, overlaid waveforms, spectral level
   difference and latency where measurable. Distinguish simultaneous
   streams from a pinned A captured earlier.

Exploratory local checks at 48 kHz, 256 frames per render, test profile,
first instrument, note 69, no GUI or device: one voice subscription in
Echoing and subtractive-voice preserved output bits with prompt and stalled
reads. A parallel oscillator SignalMonitor in a separate subtractive-voice
fixture increased declared taps from 10 to 18. Median block render times
were about 90 µs without the branch and 97 µs with the branch and reader.
These temporary experiments do not establish inline equivalence, cost on
dense patches, multi-reader capacity or arbitrary probe safety.

Open choices for Per include a universal card or separate presets and
inline or branch placement. Identify any engine,
identity, persistence, performance or UX constraints before deciding.

### A5 review notes

Investigate the port catalog and graph-dependent signal types first.
A mixer fed by control sources can produce control despite an audio label.
An existing voice output, then a mono monitor, would exercise the capture
path before work on cards. Check pitch, duration and playout at 1×, 2× and
4×, voice stealing and retriggers, and independent Freeze and Hold identity.
Distinguish a fixed voice slot from following the latest note.

Test declared tap limits separately from reader capacity. Check the same
patch in audition and transport. For an explicit edit, test compilation
failure, undo, and output bits with multiple inputs, both inline and on a
branch. Opening and freezing a view should leave the project digest unchanged.
ADR-0027 rules out compiling a different plan just to open a temporary probe.
