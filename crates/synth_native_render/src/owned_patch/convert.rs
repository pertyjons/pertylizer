//! Converts authored units into engine units.
use super::*;

pub(super) fn amplitude(value: f32) -> Result<Amplitude> {
    checked(Amplitude::new(value))
}

pub(super) fn unit(value: f32) -> Result<NormalizedValue> {
    checked(NormalizedValue::new(value))
}

pub(super) fn pan(value: f32) -> Result<BipolarValue> {
    checked(BipolarValue::new(value))
}

pub(super) fn hz(value: synth_core_v2::Hertz) -> Result<synth_engine_v2::quantities::Hertz> {
    Ok(value)
}

pub(super) fn ms(
    value: synth_core_v2::Milliseconds,
) -> Result<synth_engine_v2::quantities::Milliseconds> {
    Ok(value)
}

pub(super) fn sec(value: synth_core_v2::Seconds) -> Result<synth_engine_v2::quantities::Seconds> {
    Ok(value)
}

pub(super) fn db(value: synth_core_v2::Decibels) -> Result<synth_engine_v2::quantities::Decibels> {
    Ok(value)
}

pub(super) fn ratio(value: synth_core_v2::Ratio) -> Result<synth_engine_v2::quantities::Ratio> {
    Ok(value)
}

pub(super) fn semi(
    value: synth_core_v2::Semitones,
) -> Result<synth_engine_v2::quantities::Semitones> {
    Ok(value)
}

pub(super) fn cents(
    value: synth_core_v2::Cents,
) -> Result<synth_engine_v2::quantities::PitchCents> {
    Ok(value)
}

pub(super) fn gain(value: synth_core_v2::Gain) -> Result<synth_engine_v2::quantities::Gain> {
    Ok(value)
}

pub(super) fn norm(value: synth_core_v2::NormalizedValue) -> Result<NormalizedValue> {
    Ok(value)
}

pub(super) fn bipolar(value: synth_core_v2::BipolarValue) -> Result<BipolarValue> {
    Ok(value)
}

pub(super) fn midi_note(value: u8) -> Result<synth_engine_v2::quantities::MidiNote> {
    checked(synth_engine_v2::quantities::MidiNote::new(value))
}

pub(super) fn namespace(snapshot: &ProjectSnapshot) -> CoreNamespace {
    CoreNamespace::from_bytes(*snapshot.document().data().allocation.namespace().as_bytes())
}
