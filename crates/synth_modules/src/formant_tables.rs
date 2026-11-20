//! Shared vowel formant tables for the formant-based voice modules.
//!
//! Single source of truth for the A→E→I→O→U formant data used by
//! `voice_synth`, `formant_filter` and `am_formant`. Previously each module
//! carried its own private copy; folding tuning changes (or a new band) into
//! one place keeps the vowels from silently diverging across modules.
//!
//! ## Band layout
//! - Bands 0–2 are the classic F1/F2/F3 vowel formants. Their values are
//!   unchanged from the historical per-module tables, so 3-band consumers
//!   (`formant_filter`, `am_formant`) that read only `[..3]` stay numerically
//!   identical.
//! - Band 3 is the **singer's formant** — a high resonance (~3.3–3.7 kHz) that
//!   adds the "ring"/brilliance trained singers and choirs project with. Only
//!   `voice_synth` reads it (4 bands); the speech/effect modules ignore it.
//!
//! Consumers decide how many bands they use via their own `NUM_BANDS` and index
//! `FORMANT_*[vowel][band]`; the tables are always [`NUM_BANDS`] wide.

pub use synth_core::formant::{FORMANT_BW, FORMANT_FREQ, FORMANT_GAIN, NUM_BANDS, NUM_VOWELS};

/// Map a normalized formant-shift / vocal-tract-length control to a frequency
/// scale factor: 0.0 → 0.5 (octave down, longer tract / darker), 0.5 → 1.0 (no
/// shift), 1.0 → 2.0 (octave up, shorter tract / brighter). Shared by the
/// formant-based voice modules.
#[inline]
#[must_use]
pub fn formant_shift_factor(norm_shift: f32) -> f32 {
    (2.0_f32).powf(2.0 * norm_shift - 1.0)
}

/// Interpolate the formant tables at a normalized vowel position in `0..1`
/// (0 = A … 1 = U), returning `(freqs, bws, gains)` for every band. Folds the
/// `pos`/`idx`/`frac` setup and the per-band linear blend that every
/// formant-based module would otherwise duplicate; the `(pos as usize).min(..)`
/// clamp keeps `idx` and `idx + 1` in range for any input.
#[must_use]
pub fn interpolate_vowel(vowel: f32) -> ([f32; NUM_BANDS], [f32; NUM_BANDS], [f32; NUM_BANDS]) {
    // `vowel` may arrive NaN from an exploded LFO/CV source; `clamp` would pass
    // NaN through, so coerce non-finite input to 0.0 first.
    let vowel = crate::math::sanitize_cv(vowel);
    let pos = vowel.clamp(0.0, 1.0) * (NUM_VOWELS - 1) as f32;
    let idx = (pos as usize).min(NUM_VOWELS - 2);
    let frac = pos - idx as f32;

    let mut freqs = [0.0; NUM_BANDS];
    let mut bws = [0.0; NUM_BANDS];
    let mut gains = [0.0; NUM_BANDS];
    for band in 0..NUM_BANDS {
        freqs[band] = FORMANT_FREQ[idx][band] * (1.0 - frac) + FORMANT_FREQ[idx + 1][band] * frac;
        bws[band] = FORMANT_BW[idx][band] * (1.0 - frac) + FORMANT_BW[idx + 1][band] * frac;
        gains[band] = FORMANT_GAIN[idx][band] * (1.0 - frac) + FORMANT_GAIN[idx + 1][band] * frac;
    }
    (freqs, bws, gains)
}
