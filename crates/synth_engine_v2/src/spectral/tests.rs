use super::*;

#[test]
fn each_supported_transform_matches_direct_fourier_bins_and_round_trips_in_place() {
    for size in FftSizeOption::ALL {
        let n = size.size();
        assert_eq!(n, 1 << n.trailing_zeros());
        assert!(n.trailing_zeros() as usize <= ROOTS.len());
        let original: Vec<_> = (0..n)
            .map(|i| ((i * 19 % 101) as f32 - 50.0) / 50.0)
            .collect();
        let mut real = original.clone();
        let mut imag = vec![0.0; n];
        let measured = allocation_counter::measure(|| {
            assert!(transform(size, Direction::Forward, &mut real, &mut imag));
        });
        assert_eq!(measured.count_total, 0);
        for bin in [0, 1, 37, n / 2 - 1, n / 2, n - 1] {
            let mut expected = (0.0, 0.0);
            for (index, sample) in original.iter().enumerate() {
                let phase = -std::f64::consts::TAU * (bin * index) as f64 / n as f64;
                let (sine, cosine) = phase.sin_cos();
                expected.0 += f64::from(*sample) * cosine;
                expected.1 += f64::from(*sample) * sine;
            }
            assert!((f64::from(real[bin]) - expected.0).abs() < 0.0001);
            assert!((f64::from(imag[bin]) - expected.1).abs() < 0.0001);
        }
        assert!(transform(size, Direction::Inverse, &mut real, &mut imag));
        for i in 0..n {
            assert!((real[i] / n as f32 - original[i]).abs() < 0.000001);
            assert!((imag[i] / n as f32).abs() < 0.000001);
        }
    }
}

#[test]
fn mismatched_planes_are_rejected_before_mutation() {
    let mut real = [1.0; 511];
    let mut imag = [2.0; 512];
    assert!(!transform(
        FftSizeOption::Fft512,
        Direction::Forward,
        &mut real,
        &mut imag
    ));
    assert_eq!(real, [1.0; 511]);
    assert_eq!(imag, [2.0; 512]);
}

#[test]
fn unlocked_pitch_moves_a_resolved_tone_by_the_authored_octave() {
    for size in FftSizeOption::ALL {
        for (ratio, target) in [(0.5, 2), (1.0, 4), (2.0, 8)] {
            let n = size.size();
            let mut re = vec![0.0; n];
            let mut im = vec![0.0; n];
            let mut memory = vec![0.0; 4 * (n / 2 + 1)];
            let processing = Processing::Pitch {
                ratio,
                freeze: false,
            };
            let mut frozen = false;
            for _ in 0..8 {
                re.fill(0.0);
                im.fill(0.0);
                re[4] = 1.0;
                processing.spectrum(&mut re, &mut im, &mut memory, &mut frozen);
                let peak = (0..=n / 2)
                    .max_by(|&a, &b| re[a].hypot(im[a]).total_cmp(&re[b].hypot(im[b])))
                    .unwrap();
                assert_eq!(peak, target);
                assert!((re[peak].hypot(im[peak]) - 1.0).abs() < 1e-6);
                assert_eq!((re[n - peak], im[n - peak]), (re[peak], -im[peak]));
            }
        }
    }
}

#[test]
fn unsmeared_blur_reconstructs_the_input_across_every_window_wrap() {
    use crate::quantities::NormalizedValue;
    for size in FftSizeOption::ALL {
        let n = size.size();
        let processing = Processing::Blur {
            temporal: NormalizedValue::MIN,
            frequency: NormalizedValue::MIN,
            freeze: false,
        };
        let mut history = vec![0.0; processing.history(size)];
        let mut state = StreamState::default();
        let mut audio = vec![0.0; 16 * n];
        for (i, frame) in audio.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            frame[0] = (0.041 * i as f32).sin();
            frame[1] = -1.0;
        }
        let original = audio.clone();
        for block in audio.chunks_mut(126) {
            channel(
                size,
                processing,
                NormalizedValue::MAX,
                &mut state,
                &mut history,
                block,
                0,
            );
        }
        for i in 2 * n..audio.len() / 2 {
            assert_eq!(audio[2 * i + 1], -1.0);
            assert!(
                (audio[2 * i] - original[2 * (i + 1 - n)]).abs() < 0.0003,
                "{size:?} {i}"
            );
        }
    }
}

#[test]
fn nonfinite_input_leaves_future_fft_blocks_finite() {
    use crate::quantities::NormalizedValue;
    let size = FftSizeOption::Fft512;
    for operation in [
        Processing::Blur {
            temporal: NormalizedValue::MIN,
            frequency: NormalizedValue::MIN,
            freeze: false,
        },
        Processing::Pitch {
            ratio: 1.0,
            freeze: false,
        },
    ] {
        let mut history = vec![0.0; operation.history(size)];
        let mut state = StreamState::default();
        let mut audio = vec![0.25; size.size() * 12];
        audio[0] = f32::NAN;
        audio[512] = f32::INFINITY;
        audio[768] = f32::MAX;
        for block in audio.chunks_mut(126) {
            channel(
                size,
                operation,
                NormalizedValue::MAX,
                &mut state,
                &mut history,
                block,
                0,
            );
        }
        assert!(audio.iter().all(|v| v.is_finite()));
        assert!(history.iter().all(|v| v.is_finite()));
        assert!(
            audio[audio.len() / 2..]
                .as_chunks::<2>()
                .0
                .iter()
                .any(|frame| frame[0].abs() > 0.01)
        );
    }
}
