//! Field-level `serde` adapters for `synth_core_v2` integer unit/identity types.
//!
//! `synth_core_v2` intentionally carries no `serde` dependency (ADR-0104 clause 1).
//! These helpers preserve the exact JSON wire format and validation domain of every
//! native field in `synth_project_v2`.

pub(crate) mod midi_note {
    use serde::{Deserialize, Deserializer, Serializer, de};
    use synth_core_v2::MidiNote;

    pub(crate) fn serialize<S: Serializer>(
        value: &MidiNote,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(value.as_u8())
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<MidiNote, D::Error> {
        let raw = u8::deserialize(deserializer)?;
        MidiNote::new(raw).map_err(de::Error::custom)
    }
}

pub(crate) mod opt_midi_note {
    use serde::{Deserialize, Deserializer, Serializer, de};
    use synth_core_v2::MidiNote;

    pub(crate) fn serialize<S: Serializer>(
        value: &Option<MidiNote>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(note) => serializer.serialize_some(&note.as_u8()),
            None => serializer.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<MidiNote>, D::Error> {
        Option::<u8>::deserialize(deserializer)?
            .map(|raw| MidiNote::new(raw).map_err(de::Error::custom))
            .transpose()
    }
}

pub(crate) mod midi_channel {
    use serde::{Deserialize, Deserializer, Serializer, de};
    use synth_core_v2::MidiChannel;

    pub(crate) fn serialize<S: Serializer>(
        value: &MidiChannel,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(value.as_u8())
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<MidiChannel, D::Error> {
        let raw = u8::deserialize(deserializer)?;
        MidiChannel::new(raw).map_err(de::Error::custom)
    }
}

pub(crate) mod midi_cc {
    use serde::{Deserialize, Deserializer, Serializer, de};
    use synth_core_v2::MidiCcNumber;

    pub(crate) fn serialize<S: Serializer>(
        value: &MidiCcNumber,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(value.as_u8())
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<MidiCcNumber, D::Error> {
        let raw = u8::deserialize(deserializer)?;
        MidiCcNumber::new(raw).map_err(de::Error::custom)
    }
}
