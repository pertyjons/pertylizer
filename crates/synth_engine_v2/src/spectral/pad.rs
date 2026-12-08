use super::{Direction, FftSizeOption, transform};
pub(crate) const PAD_SIZE: usize = 4096;
pub(crate) const PAD_HISTORY: usize = 2 * PAD_SIZE;

/// Construct a real periodic table with the authored Gaussian harmonic bandwidth.
/// Both Fourier planes are charged at admission and reused for the life of the voice.
pub(crate) fn prepare_pad(
    settings: crate::voice::PadSynthSettings,
    rate: crate::quantities::SampleRate,
    buffer: &mut [f32],
) -> bool {
    if buffer.len() != PAD_HISTORY {
        return false;
    }
    let (real, imag) = buffer.split_at_mut(PAD_SIZE);
    real.fill(0.0);
    imag.fill(0.0);
    let base = f64::from(settings.base_freq.as_f32());
    let seed = (base * 1000.0) as u32;
    let hash =
        |n: u32| f64::from(n.wrapping_mul(2654435761).wrapping_add(seed)) / f64::from(u32::MAX);
    let bw = (2.0_f64).powf((25.0 + 175.0 * f64::from(settings.bandwidth.as_f32())) / 1200.0) - 1.0;
    for harmonic in 1..=64 {
        let hz = base
            * f64::from(harmonic)
            * (1.0 + f64::from(settings.detune.as_f32()) * 0.005 * (2.0 * hash(harmonic) - 1.0));
        let center = hz * PAD_SIZE as f64 / f64::from(rate.as_f32());
        let width = bw * center;
        if width < 0.01 {
            continue;
        }
        let sigma = width / (2.0 * std::f64::consts::LN_2).sqrt();
        let spread = (4.0 * sigma).ceil();
        let lo = (center.round() - spread).max(1.0) as usize;
        let hi = (center.round() + spread).min((PAD_SIZE / 2 - 1) as f64) as usize;
        let magnitude = 1.0 / f64::from(harmonic).powf(f64::from(settings.tilt.as_f32()));
        if let Some(neighbors) = real.get_mut(lo..=hi) {
            for (offset, sample) in neighbors.iter_mut().enumerate() {
                let distance = (lo + offset) as f64 - center;
                *sample +=
                    (magnitude * (-distance * distance / (2.0 * sigma * sigma)).exp()) as f32;
            }
        }
    }
    for bin in 1..PAD_SIZE / 2 {
        let magnitude = real[bin];
        if magnitude < 1e-8 {
            real[bin] = 0.0;
            continue;
        }
        let (sin, cos) = (hash(bin as u32) * std::f64::consts::TAU).sin_cos();
        real[bin] = magnitude * cos as f32 * 0.5;
        imag[bin] = magnitude * sin as f32 * 0.5;
        real[PAD_SIZE - bin] = real[bin];
        imag[PAD_SIZE - bin] = -imag[bin];
    }
    if !transform(FftSizeOption::Fft4096, Direction::Inverse, real, imag) {
        return false;
    }
    let peak = real.iter().fold(0.0_f32, |p, x| p.max(x.abs()));
    if peak > 1e-6 {
        for x in real {
            *x /= peak;
        }
    }
    true
}
