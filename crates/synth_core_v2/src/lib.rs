//! Shared unit, identity, and count vocabulary for Pertylizer Core V2.
//!
//! Authorized by `ADR-0104` and Stage 0 of the V2 native catalogue completion
//! plan, this crate is the **unit layer** shared by `synth_engine_v2`,
//! `synth_project_v2`, and downstream V2 tooling.
//!
//! # Unit Domain Rules
//!
//! Every type in this crate follows seven invariants:
//!
//! 1. **Checked construction.** Every fallible type constructs through `new`
//!    and `TryFrom`, returning [`UnitError`] naming both the rejecting type and
//!    the exact rejected value. Saturation exists only where it is documented
//!    domain behavior — [`NormalizedValue::saturating`],
//!    [`BipolarValue::saturating`], and [`Velocity::saturating`] — and never
//!    inside `new`.
//! 2. **No unchecked public constructors.** No `new_unchecked` constructor is
//!    exposed outside the crate, and no invariant rests on `debug_assert!`.
//! 3. **Exact value preservation.** Floating-point types store the exact bit
//!    pattern accepted at construction, including the sign of `-0.0`.
//!    Zero-sign canonicalization belongs to `synth_project_v2`'s format layer,
//!    never to the unit layer.
//! 4. **Documented equality and total ordering.** Floating-point types
//!    implement `PartialEq` and `PartialOrd` with IEEE-754 numeric comparison
//!    (`-0.0 == +0.0`, never `NaN`) and expose `total_cmp` (`-0.0 < +0.0`) for
//!    deterministic sorting. Floating-point types deliberately omit `Eq`,
//!    `Ord`, and `Hash` so they cannot be used as identities or map keys.
//! 5. **Contract-driven width and arithmetic.** Width follows the V2 contract
//!    (`Bpm` uses `f64` with ADR-0049's finite-period check; `DeviceSampleRate`
//!    uses `u32`; `SampleCount` uses `usize`). Only pure, domain-preserving
//!    unit conversions and checked/saturating arithmetic live here; no
//!    operation can fabricate a non-finite or out-of-domain value.
//! 6. **Boundary purity.** This crate contains no `serde`, no DSP kernels, no
//!    catalogue choice enums, no V1 vocabulary, no tuning tables or 12-TET
//!    note-to-frequency conversions (`ADR-0025`), and no `unsafe` code.
//! 7. **Minimal dependency closure.** `thiserror` is the sole normal
//!    dependency, keeping the crate inside the EVD-0016 system-library-free
//!    closure.
//!
//! # Included Types
//!
//! | Type | Representation | Domain |
//! |---|---|---|
//! | [`Hertz`] | `f32` | Finite, signed |
//! | [`Seconds`] | `f32` | Finite, `>= 0.0` |
//! | [`Milliseconds`] | `f32` | Finite, `>= 0.0` |
//! | [`Gain`] | `f32` | Finite, signed |
//! | [`Decibels`] | `f32` | Finite, signed |
//! | [`Cents`] | `f32` | Finite, signed |
//! | [`Semitones`] | `f32` | Finite, signed |
//! | [`Ratio`] | `f32` | Finite, `> 0.0` |
//! | [`NormalizedValue`] | `f32` | Finite, `[0.0, 1.0]` (`new` + `saturating`) |
//! | [`BipolarValue`] | `f32` | Finite, `[-1.0, 1.0]` (`new` + `saturating`) |
//! | [`SampleRate`] | `f32` | Finite, `> 0.0` |
//! | [`DeviceSampleRate`] | `u32` | `> 0` (`MAX_SUPPORTED = 192_000`) |
//! | [`Bpm`] | `f64` | Finite, `> 0.0`, finite `60.0 / bpm` period |
//! | [`MidiNote`] | `u8` | `0..=127` |
//! | [`MidiChannel`] | `u8` | `1..=16` |
//! | [`MidiCcNumber`] | `u8` | `0..=127` |
//! | [`Velocity`] | `f32` | Finite, `[0.0, 1.0]` (`new` + `saturating`) |
//! | [`SampleCount`] | `usize` | `0..=usize::MAX` |

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod amplitude;
mod error;
mod frequency;
mod midi;
mod normalized;
mod pitch;
mod samples;
mod time;

pub use amplitude::{Decibels, Gain, Ratio};
pub use error::UnitError;
pub use frequency::{DeviceSampleRate, Hertz, SampleRate};
pub use midi::{MidiCcNumber, MidiChannel, MidiNote, Velocity};
pub use normalized::{BipolarValue, NormalizedValue};
pub use pitch::{Cents, Semitones};
pub use samples::SampleCount;
pub use time::{Bpm, Milliseconds, Seconds};

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    const NEG_ZERO_BITS: u32 = (-0.0_f32).to_bits();
    const POS_ZERO_BITS: u32 = 0.0_f32.to_bits();

    fn assert_value_traits<
        T: Copy + Send + Sync + std::fmt::Debug + std::fmt::Display + 'static,
    >() {
    }

    #[test]
    fn all_eighteen_types_and_error_are_copy_send_sync_display() {
        assert_value_traits::<Hertz>();
        assert_value_traits::<Seconds>();
        assert_value_traits::<Milliseconds>();
        assert_value_traits::<Gain>();
        assert_value_traits::<Decibels>();
        assert_value_traits::<Cents>();
        assert_value_traits::<Semitones>();
        assert_value_traits::<Ratio>();
        assert_value_traits::<NormalizedValue>();
        assert_value_traits::<BipolarValue>();
        assert_value_traits::<SampleRate>();
        assert_value_traits::<DeviceSampleRate>();
        assert_value_traits::<Bpm>();
        assert_value_traits::<MidiNote>();
        assert_value_traits::<MidiChannel>();
        assert_value_traits::<MidiCcNumber>();
        assert_value_traits::<Velocity>();
        assert_value_traits::<SampleCount>();
        assert_value_traits::<UnitError>();
    }

    #[test]
    fn hertz_domain_exact_zero_arithmetic_and_errors() {
        for valid in [-20_000.0_f32, -0.0, 0.0, 440.0, f32::MAX, f32::MIN] {
            let hz = Hertz::new(valid).expect("finite frequency");
            assert_eq!(hz.as_f32().to_bits(), valid.to_bits());
            assert_eq!(
                Hertz::try_from(valid).unwrap().as_f32().to_bits(),
                valid.to_bits()
            );
        }

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = Hertz::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotFinite { unit: "Hertz", .. }));
            let msg = err.to_string();
            assert!(msg.contains("Hertz"), "{msg}");
            assert!(msg.contains(&bad.to_string()), "{msg}");
        }

        let neg_zero = Hertz::new(-0.0).unwrap();
        let pos_zero = Hertz::ZERO;
        assert_eq!(neg_zero, pos_zero);
        assert_eq!(neg_zero.total_cmp(&pos_zero), Ordering::Less);
        assert_eq!((-pos_zero).as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!((-neg_zero).as_f32().to_bits(), POS_ZERO_BITS);

        assert_eq!(
            Hertz::A4.checked_add(Hertz::ONE),
            Ok(Hertz::new(441.0).unwrap())
        );
        assert_eq!(Hertz::A4.checked_sub(Hertz::A4), Ok(Hertz::ZERO));
        assert!(matches!(
            Hertz::new(f32::MAX).unwrap().checked_add(Hertz::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite { unit: "Hertz", value }) if value.is_infinite()
        ));
        assert!(matches!(
            Hertz::new(f32::MIN).unwrap().checked_sub(Hertz::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite { unit: "Hertz", value }) if value.is_infinite()
        ));
        assert_eq!(Hertz::A4.to_string(), "440 Hz");
    }

    #[test]
    fn sample_rate_domain_properties_and_errors() {
        for valid in [
            f32::MIN_POSITIVE,
            1.0,
            44_100.0,
            48_000.0,
            192_000.0,
            f32::MAX,
        ] {
            let rate = SampleRate::new(valid).expect("positive finite rate");
            assert_eq!(rate.as_f32().to_bits(), valid.to_bits());
            assert_eq!(SampleRate::try_from(valid), Ok(rate));
        }

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = SampleRate::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotFinite {
                    unit: "SampleRate",
                    ..
                }
            ));
            assert!(err.to_string().contains("SampleRate"));
        }

        for bad in [-48_000.0_f32, -0.0, 0.0] {
            let err = SampleRate::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotPositive {
                    unit: "SampleRate",
                    ..
                }
            ));
            assert!(err.to_string().contains("SampleRate"));
        }

        assert_eq!(
            SampleRate::DVD_QUALITY.nyquist(),
            Hertz::new(24_000.0).unwrap()
        );
        assert!(
            SampleRate::new(f32::from_bits(1))
                .unwrap()
                .nyquist()
                .as_f32()
                .is_finite()
        );
        let period = SampleRate::new(1000.0).unwrap().period().unwrap();
        assert_eq!(period, Seconds::new(0.001).unwrap());
        // Subnormal positive rate whose reciprocal overflows f32 must refuse cleanly.
        let tiny = SampleRate::new(f32::from_bits(1)).unwrap();
        assert!(matches!(
            tiny.period(),
            Err(UnitError::NotFinite { unit: "Seconds", value }) if value.is_infinite()
        ));
        assert_eq!(
            SampleRate::CD_QUALITY.total_cmp(&SampleRate::DVD_QUALITY),
            Ordering::Less
        );
        assert_eq!(SampleRate::DVD_QUALITY.to_string(), "48000 Hz");
    }

    #[test]
    fn device_sample_rate_domain_and_conversions() {
        let err = DeviceSampleRate::new(0).unwrap_err();
        assert_eq!(
            err,
            UnitError::ZeroInteger {
                unit: "DeviceSampleRate"
            }
        );
        assert!(err.to_string().contains("DeviceSampleRate"));
        assert!(err.to_string().contains('0'));
        assert!(DeviceSampleRate::try_from(0).is_err());

        for valid in [
            1_u32,
            8_000,
            44_100,
            48_000,
            96_000,
            192_000,
            384_000,
            u32::MAX,
        ] {
            let rate = DeviceSampleRate::new(valid).expect("positive u32 rate");
            assert_eq!(rate.as_u32(), valid);
            assert_eq!(u32::from(rate), valid);
            assert_eq!(DeviceSampleRate::try_from(valid), Ok(rate));
            assert_eq!(rate.as_f64(), f64::from(valid));
            assert!(rate.to_sample_rate().as_f32().is_finite());
            assert!(rate.to_sample_rate().as_f32() > 0.0);
        }

        assert_eq!(DeviceSampleRate::CD_QUALITY.as_u32(), 44_100);
        assert_eq!(DeviceSampleRate::DVD_QUALITY.as_u32(), 48_000);
        assert_eq!(DeviceSampleRate::STUDIO_QUALITY.as_u32(), 96_000);
        assert_eq!(DeviceSampleRate::MAX_SUPPORTED.as_u32(), 192_000);
        assert_eq!(
            DeviceSampleRate::MAX_SUPPORTED.to_sample_rate(),
            SampleRate::MAX_SUPPORTED
        );
        assert_eq!(DeviceSampleRate::DVD_QUALITY.to_string(), "48000 Hz");
    }

    #[test]
    fn seconds_and_milliseconds_domain_conversions_and_exact_zero() {
        let neg_zero_s = Seconds::new(-0.0).unwrap();
        assert_eq!(neg_zero_s.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_s, Seconds::ZERO);
        assert_eq!(neg_zero_s.total_cmp(&Seconds::ZERO), Ordering::Less);
        assert_eq!(
            neg_zero_s.to_milliseconds().unwrap().as_f32().to_bits(),
            NEG_ZERO_BITS
        );

        let neg_zero_ms = Milliseconds::new(-0.0).unwrap();
        assert_eq!(neg_zero_ms.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_ms, Milliseconds::ZERO);
        assert_eq!(neg_zero_ms.total_cmp(&Milliseconds::ZERO), Ordering::Less);
        assert_eq!(neg_zero_ms.to_seconds().as_f32().to_bits(), NEG_ZERO_BITS);

        assert_eq!(
            Seconds::ONE.to_milliseconds(),
            Ok(Milliseconds::new(1000.0).unwrap())
        );
        assert_eq!(
            Milliseconds::try_from(Seconds::ONE),
            Ok(Milliseconds::new(1000.0).unwrap())
        );
        assert_eq!(
            Seconds::from(Milliseconds::new(250.0).unwrap()),
            Seconds::new(0.25).unwrap()
        );
        assert_eq!(
            Seconds::from_milliseconds(Milliseconds::new(500.0).unwrap()),
            Seconds::new(0.5).unwrap()
        );

        // Overflowing seconds -> milliseconds refuses instead of returning infinity.
        assert!(matches!(
            Seconds::new(f32::MAX).unwrap().to_milliseconds(),
            Err(UnitError::NotFinite { unit: "Milliseconds", value }) if value.is_infinite()
        ));
        assert!(matches!(
            Seconds::new(f32::MAX)
                .unwrap()
                .checked_add(Seconds::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite {
                unit: "Seconds",
                ..
            })
        ));
        assert!(matches!(
            Milliseconds::new(f32::MAX)
                .unwrap()
                .checked_add(Milliseconds::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite {
                unit: "Milliseconds",
                ..
            })
        ));

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(matches!(
                Seconds::new(bad),
                Err(UnitError::NotFinite {
                    unit: "Seconds",
                    ..
                })
            ));
            assert!(matches!(
                Milliseconds::new(bad),
                Err(UnitError::NotFinite {
                    unit: "Milliseconds",
                    ..
                })
            ));
        }

        let err_s = Seconds::new(-0.001).unwrap_err();
        assert!(matches!(
            err_s,
            UnitError::Negative {
                unit: "Seconds",
                ..
            }
        ));
        assert!(err_s.to_string().contains("Seconds"));
        assert!(err_s.to_string().contains("-0.001"));

        let err_ms = Milliseconds::new(-1.0).unwrap_err();
        assert!(matches!(
            err_ms,
            UnitError::Negative {
                unit: "Milliseconds",
                ..
            }
        ));
        assert!(err_ms.to_string().contains("Milliseconds"));
        assert!(err_ms.to_string().contains("-1"));

        assert_eq!(Seconds::ONE.to_string(), "1 s");
        assert_eq!(Milliseconds::new(12.5).unwrap().to_string(), "12.5 ms");
    }

    #[test]
    fn bpm_enforces_f64_domain_and_adr0049_finite_period() {
        assert_eq!(Bpm::DEFAULT.as_f64(), 120.0);
        assert_eq!(Bpm::DEFAULT.beat_period_seconds(), 0.5);
        assert_eq!(Bpm::try_from(120.0), Ok(Bpm::DEFAULT));

        for valid in [1e-300_f64, 20.0, 120.0, 300.0, f64::MAX] {
            let bpm = Bpm::new(valid).expect("valid bpm");
            assert_eq!(bpm.as_f64().to_bits(), valid.to_bits());
            assert!(bpm.beat_period_seconds().is_finite());
            assert!(bpm.beat_period_seconds() > 0.0);
        }

        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let err = Bpm::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotFiniteF64 { unit: "Bpm", .. }));
            assert!(err.to_string().contains("Bpm"));
        }

        for bad in [-120.0_f64, -0.0, 0.0] {
            let err = Bpm::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotPositiveF64 { unit: "Bpm", .. }));
            assert!(err.to_string().contains("Bpm"));
        }

        // ADR-0049: both normal values below 60.0 / f64::MAX (e.g. 3.0e-308) and
        // subnormals (e.g. 1e-308) overflow 60.0 / bpm to infinity and must refuse.
        for tiny_bpm in [3.0e-308_f64, 1e-308_f64] {
            assert!(tiny_bpm > 0.0 && tiny_bpm.is_finite());
            assert!(!(60.0 / tiny_bpm).is_finite());
            let err = Bpm::new(tiny_bpm).unwrap_err();
            assert_eq!(err, UnitError::NonFiniteBeatPeriod { bpm: tiny_bpm });
            let msg = err.to_string();
            assert!(msg.contains("Bpm"), "{msg}");
            assert!(msg.contains(&tiny_bpm.to_string()), "{msg}");
        }

        assert_eq!(
            Bpm::new(90.0).unwrap().total_cmp(&Bpm::DEFAULT),
            Ordering::Less
        );
        assert_eq!(Bpm::DEFAULT.to_string(), "120 BPM");
    }

    #[test]
    fn gain_decibels_and_ratio_domains_and_errors() {
        // Gain
        let neg_zero_g = Gain::new(-0.0).unwrap();
        assert_eq!(neg_zero_g.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_g.total_cmp(&Gain::SILENT), Ordering::Less);
        assert_eq!((-Gain::UNITY), Gain::new(-1.0).unwrap());
        assert_eq!(
            Gain::new(2.0)
                .unwrap()
                .checked_mul(Gain::new(-0.5).unwrap()),
            Ok(Gain::new(-1.0).unwrap())
        );
        assert!(matches!(
            Gain::new(f32::MAX)
                .unwrap()
                .checked_mul(Gain::new(2.0).unwrap()),
            Err(UnitError::NotFinite { unit: "Gain", .. })
        ));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = Gain::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotFinite { unit: "Gain", .. }));
            assert!(err.to_string().contains("Gain"));
        }
        assert_eq!(Gain::UNITY.to_string(), "x1");

        // Decibels (rejects -inf unlike V1)
        let neg_zero_db = Decibels::new(-0.0).unwrap();
        assert_eq!(neg_zero_db.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_db.total_cmp(&Decibels::ZERO), Ordering::Less);
        assert_eq!((-Decibels::new(6.0).unwrap()), Decibels::new(-6.0).unwrap());
        assert_eq!(
            Decibels::new(-6.0)
                .unwrap()
                .checked_add(Decibels::new(6.0).unwrap()),
            Ok(Decibels::ZERO)
        );
        assert_eq!(
            Decibels::new(3.0)
                .unwrap()
                .checked_sub(Decibels::new(9.0).unwrap()),
            Ok(Decibels::new(-6.0).unwrap())
        );
        assert!(matches!(
            Decibels::new(f32::MAX)
                .unwrap()
                .checked_add(Decibels::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite {
                unit: "Decibels",
                ..
            })
        ));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = Decibels::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotFinite {
                    unit: "Decibels",
                    ..
                }
            ));
            assert!(err.to_string().contains("Decibels"));
        }
        assert_eq!(Decibels::new(-6.0).unwrap().to_string(), "-6 dB");

        // Ratio (strictly positive)
        assert_eq!(Ratio::try_from(4.0), Ok(Ratio::new(4.0).unwrap()));
        assert_eq!(
            Ratio::UNITY.total_cmp(&Ratio::new(2.0).unwrap()),
            Ordering::Less
        );
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = Ratio::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotFinite { unit: "Ratio", .. }));
            assert!(err.to_string().contains("Ratio"));
        }
        for bad in [-2.0_f32, -0.0, 0.0] {
            let err = Ratio::new(bad).unwrap_err();
            assert!(matches!(err, UnitError::NotPositive { unit: "Ratio", .. }));
            assert!(err.to_string().contains("Ratio"));
        }
        assert_eq!(Ratio::new(4.0).unwrap().to_string(), "4:1");
    }

    #[test]
    fn cents_and_semitones_domain_conversions_and_exact_zero() {
        let neg_zero_c = Cents::new(-0.0).unwrap();
        assert_eq!(neg_zero_c.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_c.total_cmp(&Cents::ZERO), Ordering::Less);
        assert_eq!(neg_zero_c.to_semitones().as_f32().to_bits(), NEG_ZERO_BITS);

        let neg_zero_st = Semitones::new(-0.0).unwrap();
        assert_eq!(neg_zero_st.as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(neg_zero_st.total_cmp(&Semitones::ZERO), Ordering::Less);
        assert_eq!(
            neg_zero_st.to_cents().unwrap().as_f32().to_bits(),
            NEG_ZERO_BITS
        );

        assert_eq!(Cents::OCTAVE.to_semitones(), Semitones::OCTAVE);
        assert_eq!(
            Semitones::from(Cents::SEMITONE),
            Semitones::new(1.0).unwrap()
        );
        assert_eq!(Semitones::OCTAVE.to_cents(), Ok(Cents::OCTAVE));
        assert_eq!(Cents::try_from(Semitones::OCTAVE), Ok(Cents::OCTAVE));
        assert_eq!(-Cents::SEMITONE, Cents::new(-100.0).unwrap());
        assert_eq!(-Semitones::OCTAVE, Semitones::new(-12.0).unwrap());

        assert_eq!(
            Cents::SEMITONE.checked_add(Cents::SEMITONE),
            Ok(Cents::new(200.0).unwrap())
        );
        assert_eq!(
            Semitones::OCTAVE.checked_sub(Semitones::new(5.0).unwrap()),
            Ok(Semitones::new(7.0).unwrap())
        );

        assert!(matches!(
            Semitones::new(f32::MAX).unwrap().to_cents(),
            Err(UnitError::NotFinite { unit: "Cents", value }) if value.is_infinite()
        ));
        assert!(matches!(
            Cents::new(f32::MAX)
                .unwrap()
                .checked_add(Cents::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite { unit: "Cents", .. })
        ));
        assert!(matches!(
            Semitones::new(f32::MAX)
                .unwrap()
                .checked_add(Semitones::new(f32::MAX).unwrap()),
            Err(UnitError::NotFinite {
                unit: "Semitones",
                ..
            })
        ));

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert!(matches!(
                Cents::new(bad),
                Err(UnitError::NotFinite { unit: "Cents", .. })
            ));
            assert!(matches!(
                Semitones::new(bad),
                Err(UnitError::NotFinite {
                    unit: "Semitones",
                    ..
                })
            ));
        }

        assert_eq!(Cents::SEMITONE.to_string(), "100 cents");
        assert_eq!(Semitones::OCTAVE.to_string(), "12 st");
    }

    #[test]
    fn normalized_and_bipolar_checked_saturating_and_conversions() {
        // NormalizedValue checked
        for valid in [-0.0_f32, 0.0, 0.25, 0.5, 1.0] {
            let n = NormalizedValue::new(valid).expect("valid normalized");
            assert_eq!(n.as_f32().to_bits(), valid.to_bits());
            assert_eq!(
                NormalizedValue::try_from(valid).unwrap().as_f32().to_bits(),
                valid.to_bits()
            );
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = NormalizedValue::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotFinite {
                    unit: "NormalizedValue",
                    ..
                }
            ));
            assert!(err.to_string().contains("NormalizedValue"));
        }
        for bad in [-0.0001_f32, -1.0, 1.0001, 5.0] {
            let err = NormalizedValue::new(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutsideRange {
                    unit: "NormalizedValue",
                    value: bad,
                    min: 0.0,
                    max: 1.0
                }
            );
            assert!(err.to_string().contains("NormalizedValue"));
        }

        // NormalizedValue saturating
        assert_eq!(
            NormalizedValue::saturating(f32::NAN).as_f32().to_bits(),
            POS_ZERO_BITS
        );
        assert_eq!(
            NormalizedValue::saturating(f32::NEG_INFINITY),
            NormalizedValue::MIN
        );
        assert_eq!(NormalizedValue::saturating(-0.5), NormalizedValue::MIN);
        assert_eq!(NormalizedValue::saturating(1.5), NormalizedValue::MAX);
        assert_eq!(
            NormalizedValue::saturating(f32::INFINITY),
            NormalizedValue::MAX
        );
        assert_eq!(
            NormalizedValue::saturating(-0.0).as_f32().to_bits(),
            NEG_ZERO_BITS
        );
        assert_eq!(NormalizedValue::saturating(0.5), NormalizedValue::CENTER);

        // NormalizedValue conversions & ordering
        assert_eq!(NormalizedValue::MIN.to_bipolar(), BipolarValue::MIN);
        assert_eq!(NormalizedValue::CENTER.to_bipolar(), BipolarValue::ZERO);
        assert_eq!(NormalizedValue::MAX.to_bipolar(), BipolarValue::MAX);
        assert_eq!(NormalizedValue::MIN.invert(), NormalizedValue::MAX);
        assert_eq!(NormalizedValue::MAX.invert(), NormalizedValue::MIN);
        assert_eq!(
            NormalizedValue::new(-0.0)
                .unwrap()
                .total_cmp(&NormalizedValue::ZERO),
            Ordering::Less
        );
        assert_eq!(NormalizedValue::CENTER.to_string(), "0.5");

        // BipolarValue checked
        for valid in [-1.0_f32, -0.5, -0.0, 0.0, 0.5, 1.0] {
            let b = BipolarValue::new(valid).expect("valid bipolar");
            assert_eq!(b.as_f32().to_bits(), valid.to_bits());
            assert_eq!(
                BipolarValue::try_from(valid).unwrap().as_f32().to_bits(),
                valid.to_bits()
            );
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = BipolarValue::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotFinite {
                    unit: "BipolarValue",
                    ..
                }
            ));
            assert!(err.to_string().contains("BipolarValue"));
        }
        for bad in [-1.0001_f32, -5.0, 1.0001, 5.0] {
            let err = BipolarValue::new(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutsideRange {
                    unit: "BipolarValue",
                    value: bad,
                    min: -1.0,
                    max: 1.0
                }
            );
            assert!(err.to_string().contains("BipolarValue"));
        }

        // BipolarValue saturating
        assert_eq!(
            BipolarValue::saturating(f32::NAN).as_f32().to_bits(),
            POS_ZERO_BITS
        );
        assert_eq!(
            BipolarValue::saturating(f32::NEG_INFINITY),
            BipolarValue::MIN
        );
        assert_eq!(BipolarValue::saturating(-2.0), BipolarValue::MIN);
        assert_eq!(BipolarValue::saturating(2.0), BipolarValue::MAX);
        assert_eq!(BipolarValue::saturating(f32::INFINITY), BipolarValue::MAX);
        assert_eq!(
            BipolarValue::saturating(-0.0).as_f32().to_bits(),
            NEG_ZERO_BITS
        );
        assert_eq!(
            BipolarValue::saturating(-0.25),
            BipolarValue::new(-0.25).unwrap()
        );

        // BipolarValue conversions, Neg & ordering
        assert_eq!(BipolarValue::MIN.to_normalized(), NormalizedValue::MIN);
        assert_eq!(BipolarValue::ZERO.to_normalized(), NormalizedValue::CENTER);
        assert_eq!(BipolarValue::MAX.to_normalized(), NormalizedValue::MAX);
        assert_eq!(-BipolarValue::MAX, BipolarValue::MIN);
        assert_eq!((-BipolarValue::ZERO).as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(
            BipolarValue::new(-0.0)
                .unwrap()
                .total_cmp(&BipolarValue::ZERO),
            Ordering::Less
        );
        assert_eq!(BipolarValue::MIN.to_string(), "-1");
    }

    #[test]
    fn midi_identities_and_velocity_domains_and_errors() {
        // MidiNote
        for n in 0..=127_u8 {
            let note = MidiNote::new(n).expect("valid 7-bit note");
            assert_eq!(note.as_u8(), n);
            assert_eq!(u8::from(note), n);
            assert_eq!(note.as_index(), usize::from(n));
            assert_eq!(MidiNote::try_from(n), Ok(note));
        }
        for n in 128..=255_u8 {
            let err = MidiNote::new(n).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutOfRangeU8 {
                    unit: "MidiNote",
                    value: n,
                    min: 0,
                    max: 127
                }
            );
            assert!(err.to_string().contains("MidiNote"));
            assert!(err.to_string().contains(&n.to_string()));
        }
        assert_eq!(MidiNote::MIN.octave(), -1);
        assert_eq!(MidiNote::A0.as_u8(), 21);
        assert_eq!(MidiNote::A0.octave(), 0);
        assert_eq!(MidiNote::A0.pitch_class(), 9);
        assert_eq!(MidiNote::C4.as_u8(), 60);
        assert_eq!(MidiNote::C4.octave(), 4);
        assert_eq!(MidiNote::C4.pitch_class(), 0);
        assert_eq!(MidiNote::A4.as_u8(), 69);
        assert_eq!(MidiNote::A4.pitch_class(), 9);
        assert_eq!(MidiNote::C8.as_u8(), 108);
        assert_eq!(MidiNote::C8.octave(), 8);
        assert_eq!(MidiNote::C8.pitch_class(), 0);
        assert_eq!(MidiNote::MAX.octave(), 9);
        assert_eq!(MidiNote::A4.to_string(), "note 69");

        // MidiChannel
        for ch in 1..=16_u8 {
            let channel = MidiChannel::new(ch).expect("valid MIDI channel");
            assert_eq!(channel.as_u8(), ch);
            assert_eq!(u8::from(channel), ch);
            assert_eq!(channel.as_zero_based(), ch - 1);
            assert_eq!(channel.as_index(), usize::from(ch - 1));
            assert_eq!(MidiChannel::from_zero_based(ch - 1), Ok(channel));
            assert_eq!(MidiChannel::try_from(ch), Ok(channel));
        }
        for bad in [0_u8, 17, 255] {
            let err = MidiChannel::new(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutOfRangeU8 {
                    unit: "MidiChannel",
                    value: bad,
                    min: 1,
                    max: 16
                }
            );
            assert!(err.to_string().contains("MidiChannel"));
            assert!(err.to_string().contains(&bad.to_string()));
        }
        for bad in [16_u8, 17, 255] {
            let err = MidiChannel::from_zero_based(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutOfRangeU8 {
                    unit: "MidiChannel",
                    value: bad,
                    min: 0,
                    max: 15
                }
            );
        }
        assert_eq!(MidiChannel::CH1.to_string(), "Ch 1");
        assert_eq!(MidiChannel::DRUMS.as_u8(), 10);

        // MidiCcNumber
        for cc in 0..=127_u8 {
            let num = MidiCcNumber::new(cc).expect("valid 7-bit CC");
            assert_eq!(num.as_u8(), cc);
            assert_eq!(u8::from(num), cc);
            assert_eq!(num.as_index(), usize::from(cc));
            assert_eq!(MidiCcNumber::try_from(cc), Ok(num));
        }
        for bad in 128..=255_u8 {
            let err = MidiCcNumber::new(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutOfRangeU8 {
                    unit: "MidiCcNumber",
                    value: bad,
                    min: 0,
                    max: 127
                }
            );
            assert!(err.to_string().contains("MidiCcNumber"));
        }
        assert_eq!(MidiCcNumber::MOD_WHEEL.as_u8(), 1);
        assert_eq!(MidiCcNumber::MOD_WHEEL.to_string(), "CC 1");

        // Velocity
        for valid in [-0.0_f32, 0.0, 0.5, 1.0] {
            let v = Velocity::new(valid).expect("valid velocity");
            assert_eq!(v.as_f32().to_bits(), valid.to_bits());
            assert_eq!(
                Velocity::try_from(valid).unwrap().as_f32().to_bits(),
                valid.to_bits()
            );
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let err = Velocity::new(bad).unwrap_err();
            assert!(matches!(
                err,
                UnitError::NotFinite {
                    unit: "Velocity",
                    ..
                }
            ));
            assert!(err.to_string().contains("Velocity"));
        }
        for bad in [-0.01_f32, 1.01, 2.0] {
            let err = Velocity::new(bad).unwrap_err();
            assert_eq!(
                err,
                UnitError::OutsideRange {
                    unit: "Velocity",
                    value: bad,
                    min: 0.0,
                    max: 1.0
                }
            );
            assert!(err.to_string().contains("Velocity"));
        }
        assert_eq!(
            Velocity::saturating(f32::NAN).as_f32().to_bits(),
            POS_ZERO_BITS
        );
        assert_eq!(Velocity::saturating(f32::NEG_INFINITY), Velocity::SILENT);
        assert_eq!(Velocity::saturating(-0.2), Velocity::SILENT);
        assert_eq!(Velocity::saturating(1.2), Velocity::FULL);
        assert_eq!(Velocity::saturating(f32::INFINITY), Velocity::FULL);
        assert_eq!(Velocity::saturating(-0.0).as_f32().to_bits(), NEG_ZERO_BITS);
        assert_eq!(Velocity::from_midi_u7(0), Ok(Velocity::SILENT));
        assert_eq!(Velocity::from_midi_u7(127), Ok(Velocity::FULL));
        assert_eq!(Velocity::from_midi_u7(64).unwrap().to_midi_u7(), 64);
        assert_eq!(Velocity::new(-0.0).unwrap().to_midi_u7(), 0);
        assert_eq!(
            Velocity::from_midi_u7(128),
            Err(UnitError::OutOfRangeU8 {
                unit: "Velocity",
                value: 128,
                min: 0,
                max: 127
            })
        );
        assert_eq!(
            Velocity::new(-0.0).unwrap().total_cmp(&Velocity::SILENT),
            Ordering::Less
        );
        assert_eq!(Velocity::FULL.to_string(), "1");
    }

    #[test]
    fn sample_count_domain_and_arithmetic() {
        assert!(SampleCount::ZERO.is_zero());
        assert_eq!(SampleCount::ZERO.as_usize(), 0);

        let count = SampleCount::new(512);
        assert!(!count.is_zero());
        assert_eq!(count.as_usize(), 512);
        assert_eq!(usize::from(count), 512);
        assert_eq!(SampleCount::from(512), count);

        assert_eq!(
            count.checked_add(SampleCount::new(128)),
            Some(SampleCount::new(640))
        );
        assert_eq!(
            SampleCount::new(usize::MAX).checked_add(SampleCount::new(1)),
            None
        );
        assert_eq!(
            SampleCount::new(usize::MAX).saturating_add(SampleCount::new(1)),
            SampleCount::new(usize::MAX)
        );
        assert_eq!(
            count.checked_sub(SampleCount::new(128)),
            Some(SampleCount::new(384))
        );
        assert_eq!(SampleCount::ZERO.checked_sub(SampleCount::new(1)), None);
        assert_eq!(
            SampleCount::ZERO.saturating_sub(SampleCount::new(1)),
            SampleCount::ZERO
        );
        assert_eq!(count.to_string(), "512 samples");
    }
}
