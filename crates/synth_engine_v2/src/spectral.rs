//! In-place complex Fourier transform for the spectral effect kernels.
use crate::inserts::FftSizeOption;

/// Leave headroom for squared FFT magnitudes at the largest supported transform size.
#[inline]
pub(crate) fn spectral_input(sample: f32) -> f32 {
    if sample.abs() <= 4_294_967_296.0 {
        sample
    } else {
        0.0
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Forward,
    Inverse,
}

/// Unnormalized in both directions. Analysis and synthesis share the scale
/// with the overlap-add window. Both planes must match the admitted FFT size.
pub(crate) fn transform(
    size: FftSizeOption,
    direction: Direction,
    real: &mut [f32],
    imag: &mut [f32],
) -> bool {
    let n = size.size();
    if real.len() != n || imag.len() != n {
        return false;
    }

    let shift = usize::BITS - n.trailing_zeros();
    for index in 0..n {
        let reversed = index.reverse_bits() >> shift;
        if index < reversed {
            real.swap(index, reversed);
            imag.swap(index, reversed);
        }
    }

    let mut width = 2;
    for stage in 0..n.trailing_zeros() {
        let (root_re, forward_im) = ROOTS[stage as usize];
        let root_im = match direction {
            Direction::Forward => forward_im,
            Direction::Inverse => -forward_im,
        };
        for (re, im) in real
            .chunks_exact_mut(width)
            .zip(imag.chunks_exact_mut(width))
        {
            let half = width / 2;
            let (mut twiddle_re, mut twiddle_im) = (1.0_f64, 0.0_f64);
            for i in 0..half {
                let j = i + half;
                // A unit twiddle fits binary32. Keep its recurrence in binary64
                // to avoid accumulating angle and gain errors over a long stage.
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "unit-circle coordinates fit f32"
                )]
                let (wr, wi) = (twiddle_re as f32, twiddle_im as f32);
                let tr = wr * re[j] - wi * im[j];
                let ti = wr * im[j] + wi * re[j];
                re[j] = re[i] - tr;
                im[j] = im[i] - ti;
                re[i] += tr;
                im[i] += ti;
                (twiddle_re, twiddle_im) = (
                    twiddle_re * root_re - twiddle_im * root_im,
                    twiddle_re * root_im + twiddle_im * root_re,
                );
            }
        }
        width *= 2;
    }
    true
}

/// exp(-2πi / width) for the radix-two stages from width 2 through 4096.
const ROOTS: [(f64, f64); 12] = [
    (-1.0, 0.0),
    (0.0, -1.0),
    (
        std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ),
    (0.923_879_532_511_286_7, -0.382_683_432_365_089_8),
    (0.980_785_280_403_230_4, -0.19509032201612825),
    (0.995_184_726_672_196_9, -0.098_017_140_329_560_6),
    (0.998_795_456_205_172_4, -0.049067674327418015),
    (0.999_698_818_696_204_2, -0.024541228522912288),
    (0.9999247018391445, -0.012271538285719925),
    (0.999_981_175_282_601_1, -0.006_135_884_649_154_475),
    (0.999_995_293_809_576_2, -0.003_067_956_762_965_976),
    (0.999_998_823_451_701_9, -0.0015339801862847655),
];

/// Symmetric Hann windows and their four-hop synthesis normalization.
/// Built into read-only data. Instances only own writable stream history.
struct Hann<const N: usize> {
    samples: [f32; N],
    scale: f32,
}
const fn hann<const N: usize>(cos_step: f64, sin_step: f64) -> Hann<N> {
    let mut samples = [0.0; N];
    let (mut x, mut y) = (1.0, 0.0);
    let mut i = 0;
    while i < N {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "Hann window values are in [0,1]"
        )]
        {
            samples[i] = (0.5 * (1.0 - x)) as f32;
        }
        (x, y) = (x * cos_step - y * sin_step, y * cos_step + x * sin_step);
        i += 1;
    }
    let mut peak = 0.0_f32;
    i = 0;
    while i < N / 4 {
        let mut sum = 0.0;
        let mut h = 0;
        while h < 4 {
            let value = samples[i + h * (N / 4)];
            sum += value * value;
            h += 1;
        }
        peak = peak.max(sum);
        i += 1;
    }
    Hann {
        samples,
        scale: 1.0 / (N as f32 * peak),
    }
}
static HANN_512: Hann<512> = hann(0.9999244068454518, 0.012295551828667399);
static HANN_1024: Hann<1024> = hann(0.9999811384617625, 0.0061418825059790854);
static HANN_2048: Hann<2048> = hann(0.9999952892103223, 0.003069455515838622);
static HANN_4096: Hann<4096> = hann(0.9999988228770051, 0.001534354784326925);
fn window(size: FftSizeOption) -> (&'static [f32], f32) {
    match size {
        FftSizeOption::Fft512 => (&HANN_512.samples, HANN_512.scale),
        FftSizeOption::Fft1024 => (&HANN_1024.samples, HANN_1024.scale),
        FftSizeOption::Fft2048 => (&HANN_2048.samples, HANN_2048.scale),
        FftSizeOption::Fft4096 => (&HANN_4096.samples, HANN_4096.scale),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StreamState {
    cursor: usize,
    frozen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Processing {
    Blur {
        temporal: crate::quantities::NormalizedValue,
        frequency: crate::quantities::NormalizedValue,
        freeze: bool,
    },
    Pitch {
        ratio: f32,
        freeze: bool,
    },
}

impl Processing {
    /// Mono history includes an input ring, an output accumulator,
    /// two FFT planes, and effect-specific spectral memories.
    pub(crate) fn history(self, size: FftSizeOption) -> usize {
        let n = size.size();
        4 * n
            + (n / 2 + 1)
                * match self {
                    Self::Blur { .. } => 1,
                    Self::Pitch { .. } => 4,
                }
    }
    fn spectrum(self, re: &mut [f32], im: &mut [f32], memory: &mut [f32], frozen: &mut bool) {
        let bins = re.len() / 2 + 1;
        match self {
            Self::Blur {
                temporal,
                frequency,
                freeze,
            } => {
                let temporal = temporal.as_f32();
                for k in 0..bins {
                    if !freeze {
                        memory[k] = (1.0 - temporal) * re[k].hypot(im[k]) + temporal * memory[k];
                    }
                }
                let radius = (frequency.as_f32() * 64.0) as usize;
                for k in 0..bins {
                    let low = k.saturating_sub(radius);
                    let high = (k + radius + 1).min(bins);
                    let mut magnitude = 0.0;
                    for value in &memory[low..high] {
                        magnitude += value;
                    }
                    magnitude /= (high - low) as f32;
                    let (sin, cos) = im[k].atan2(re[k]).sin_cos();
                    re[k] = magnitude * cos;
                    im[k] = magnitude * sin;
                }
            }
            Self::Pitch { ratio, freeze } => {
                let (prev, tail) = memory.split_at_mut(bins);
                let (accum, tail) = tail.split_at_mut(bins);
                let (mag, phase) = tail.split_at_mut(bins);
                if freeze {
                    if *frozen {
                        re[..bins].copy_from_slice(mag);
                        im[..bins].copy_from_slice(phase);
                    } else {
                        mag.copy_from_slice(&re[..bins]);
                        phase.copy_from_slice(&im[..bins]);
                        *frozen = true;
                    }
                } else {
                    for k in 0..bins {
                        mag[k] = re[k].hypot(im[k]);
                        phase[k] = im[k].atan2(re[k]);
                    }
                    re[..bins].fill(0.0);
                    im[..bins].fill(0.0);
                    let step = std::f32::consts::FRAC_PI_2;
                    for k in 0..bins {
                        let mut deviation = (phase[k] - prev[k] - step * k as f32)
                            .rem_euclid(std::f32::consts::TAU);
                        if deviation > std::f32::consts::PI {
                            deviation -= std::f32::consts::TAU;
                        }
                        let dest = ((k as f32 + deviation / step) * ratio) as usize;
                        if dest < bins {
                            let angle = accum[dest] + step * dest as f32 + deviation * ratio;
                            accum[dest] = angle.rem_euclid(std::f32::consts::TAU);
                            let (sin, cos) = accum[dest].sin_cos();
                            re[dest] += mag[k] * cos;
                            im[dest] += mag[k] * sin;
                        }
                        prev[k] = phase[k];
                    }
                }
            }
        }
        im[0] = 0.0;
        im[bins - 1] = 0.0;
        for k in 1..bins - 1 {
            let mirror = re.len() - k;
            re[mirror] = re[k];
            im[mirror] = -im[k];
        }
    }
}

/// Process one interleaved channel in place after dry samples are copied into
/// the output. Layout and scratch sizes are fixed during admission.
pub(crate) fn channel(
    size: FftSizeOption,
    processing: Processing,
    mix: crate::quantities::NormalizedValue,
    state: &mut StreamState,
    history: &mut [f32],
    audio: &mut [f32],
    channel: usize,
) {
    let n = size.size();
    if history.len() != processing.history(size) || channel > 1 {
        return;
    }
    let (ring, tail) = history.split_at_mut(n);
    let (overlap, tail) = tail.split_at_mut(n);
    let (real, tail) = tail.split_at_mut(n);
    let (imag, memory) = tail.split_at_mut(n);
    let (window, scale) = window(size);
    for frame in audio.as_chunks_mut::<2>().0 {
        let dry = spectral_input(frame[channel]);
        ring[state.cursor] = dry;
        state.cursor = (state.cursor + 1) % n;
        if state.cursor.is_multiple_of(n / 4) {
            for j in 0..n {
                real[j] = ring[(state.cursor + j) % n] * window[j];
            }
            imag.fill(0.0);
            if !transform(size, Direction::Forward, real, imag) {
                return;
            }
            processing.spectrum(real, imag, memory, &mut state.frozen);
            if !transform(size, Direction::Inverse, real, imag) {
                return;
            }
            for j in 0..n {
                overlap[(state.cursor + j) % n] += real[j] * window[j] * scale;
            }
        }
        let wet = overlap[state.cursor];
        overlap[state.cursor] = 0.0;
        frame[channel] = dry * (1.0 - mix.as_f32()) + wet * mix.as_f32();
    }
}

impl crate::inserts::SpectralBlurSettings {
    pub(crate) fn processing(self) -> Processing {
        Processing::Blur {
            temporal: self.blur_time,
            frequency: self.blur_freq,
            freeze: self.freeze,
        }
    }
}
impl crate::inserts::PhaseVocoderSettings {
    pub(crate) fn processing(self) -> Processing {
        Processing::Pitch {
            ratio: 2.0_f32.powf(self.pitch_shift.as_f32() / 12.0),
            freeze: self.freeze,
        }
    }
}

/// Input ring, zero-padded real and imaginary Fourier planes, and prefix energy.
pub(crate) const TRACKER_HISTORY: usize = 2048 + 4096 * 2 + 2049;

/// Wiener–Khinchin linear autocorrelation. Zero padding prevents wraparound and
/// prefix energies normalize each candidate over its own overlapping samples.
pub(crate) fn track(
    settings: crate::voice::PitchTrackerSettings,
    rate: crate::quantities::SampleRate,
    state: &mut crate::voice::PitchTrackerState,
    history: &mut [f32],
) {
    const N: usize = 2048;
    if history.len() != TRACKER_HISTORY {
        return;
    }
    let (ring, tail) = history.split_at_mut(N);
    let (real, tail) = tail.split_at_mut(2 * N);
    let (imag, energy) = tail.split_at_mut(2 * N);
    let minimum = (rate.as_f32() / settings.max_freq.as_f32()) as usize;
    let maximum = (rate.as_f32() / settings.min_freq.as_f32()).min(1024.0) as usize;
    if minimum >= maximum {
        return;
    }
    energy[0] = 0.0;
    for i in 0..N {
        let v = ring[(state.cursor + i) % N];
        real[i] = v;
        energy[i + 1] = energy[i] + v * v;
    }
    if energy[N] < 1e-8 {
        return;
    }
    real[N..].fill(0.0);
    imag.fill(0.0);
    if !transform(FftSizeOption::Fft4096, Direction::Forward, real, imag) {
        return;
    }
    for i in 0..real.len() {
        real[i] = real[i] * real[i] + imag[i] * imag[i];
    }
    imag.fill(0.0);
    if !transform(FftSizeOption::Fft4096, Direction::Inverse, real, imag) {
        return;
    }
    fn correlation(lag: usize, energy: &[f32], real: &[f32]) -> f32 {
        let denominator = (energy[N - lag] * (energy[N] - energy[lag]))
            .max(0.0)
            .sqrt();
        if denominator > 1e-10 {
            real[lag] / 4096.0 / denominator
        } else {
            0.0
        }
    }
    let mut best = 0.0;
    let mut peak = 0;
    for lag in minimum..=maximum {
        let value = correlation(lag, energy, real);
        if value > best {
            best = value;
            peak = lag;
        }
    }
    if peak > 0 {
        let mut shift = 0.0;
        if peak > minimum && peak < maximum {
            let previous = correlation(peak - 1, energy, real);
            let next = correlation(peak + 1, energy, real);
            let divisor = previous - 2.0 * best + next;
            if divisor.abs() > 1e-10 {
                shift = 0.5 * (previous - next) / divisor;
            }
        }
        let lag = peak as f32 + shift;
        if lag > 0.0 {
            state.frequency = rate.as_f32() / lag;
        }
    }
    let k = (0.5 + N as f32 * state.frequency / rate.as_f32()) as usize;
    let coeff = 2.0 * (std::f32::consts::TAU * k as f32 / N as f32).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for &sample in ring.iter() {
        let v = sample + coeff * a - b;
        b = a;
        a = v;
    }
    let mag = (a * a + b * b - coeff * a * b).max(0.0).sqrt() / N as f32;
    let confidence =
        (best.clamp(0.0, 1.0) * (mag / (energy[N].sqrt() + 1e-10)).clamp(0.0, 1.0)).sqrt();
    state.gate = confidence > settings.sensitivity.as_f32();
}
mod pad;
pub(crate) use pad::{PAD_HISTORY, PAD_SIZE, prepare_pad};
#[cfg(test)]
mod tests;
