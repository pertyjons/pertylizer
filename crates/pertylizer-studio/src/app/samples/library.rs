use super::*;
use std::io::Read;
use synth_core_v2::{Cents, DeviceSampleRate, Gain};
use synth_project_v2::{
    assets::PcmShape,
    authoring::operations::{OneZoneMapDraft, PcmSampleImport, SampleImportMetadata},
};
use synth_v1_import::authoring::legacy_sample_assets::{
    LegacyPcmBytes, LegacyWaveBytes, LegacyWaveCapture, LegacyWaveKey, LegacyWaveLimits,
};

impl Editor {
    pub(super) fn import_controls(self: &Rc<Self>, ui: &Runtime) -> Vec<Element> {
        let path = ui.signal(String::new());
        vec![
            Label::new("WAV file path").key("path-label"),
            TextField::new(path.clone()).key("wav-path"),
            self.button(
                "import-wav",
                "Import WAV",
                "Add the WAV file at this path, with a sample map",
                move |e, _| e.import(wav(std::path::Path::new(&path.get()?))?),
            ),
            self.button(
                "add-tone",
                "Add test tone",
                "Add a one-second 440 Hz tone, with a sample map",
                |e, _| e.import(tone()?),
            ),
        ]
    }
    fn import(&self, op: ProjectOperation) -> Result<(), Error> {
        let mut song = self.owner.borrow_mut();
        song.apply(op)?;
        let snap = song.core.snapshot();
        let data = &snap.document().data().sampling;
        self.selection.set(Selection {
            sample: data.samples().last().map(SampleAsset::id),
            map: data.maps().last().map(SampleMap::id),
            zone: None,
            ..self.selection.get()
        });
        Ok(())
    }
}

pub(super) fn settings(
    defaults: SampleDefaults,
    shape: PcmShape,
) -> Result<SampleZoneSettings, Error> {
    Ok(SampleZoneSettings::new(
        KeyRange::new(MidiNote::new(0)?, MidiNote::new(127)?)?,
        VelocityRange::new(SampleVelocity::MIN, SampleVelocity::MAX)?,
        defaults.root_key().unwrap_or(MidiNote::new(60)?),
        ZoneFineTune::try_from(Cents::new(0.)?)?,
        defaults.crop().unwrap_or(SampleRegion::new(
            SampleFrame::new(0),
            SampleFrame::new(shape.frames().as_u64()),
        )?),
        defaults.loop_region(),
        ZoneGain::try_from(Gain::new(1.)?)?,
    )?)
}

fn create(
    pcm: CanonicalAsset,
    name: String,
    origin: SampleOrigin,
    root: MidiNote,
) -> Result<ProjectOperation, Error> {
    let defaults = SampleDefaults::new(Some(root), None, None)?;
    let map = OneZoneMapDraft {
        name: name.clone(),
        selection: ZoneSelection::FirstMatch,
        settings: settings(defaults, pcm.pcm_shape().ok_or("Missing PCM")?)?,
    };
    let metadata = SampleImportMetadata {
        name,
        description: String::new(),
        source: SampleSource::new(origin, None),
        defaults,
    };
    Ok(ProjectOperation::ImportPcmSample(PcmSampleImport::new(
        pcm,
        None,
        metadata,
        Some(map),
    )?))
}

pub(super) fn tone() -> Result<ProjectOperation, Error> {
    let shape = PcmShape::new(
        DeviceSampleRate::DVD_QUALITY.try_into()?,
        1.try_into()?,
        48000.try_into()?,
    );
    let values: Vec<_> = (0..48000_u16)
        .map(|frame| {
            let t = f32::from(frame) / 48000.;
            (std::f32::consts::TAU * 440. * t).sin() * 0.4 * (t * 80.).min(1.) * (1. - t)
        })
        .collect();
    create(
        CanonicalAsset::from_pcm(shape, &values)?,
        "A4 · 440 Hz".into(),
        SampleOrigin::Generated {},
        MidiNote::new(69)?,
    )
}

pub(super) fn wav(path: &std::path::Path) -> Result<ProjectOperation, Error> {
    const LIMIT: usize = 16 * 1024 * 1024;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Enter a WAV path")?;
    if !path.is_file() {
        return Err("Select a regular WAV file".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(u64::try_from(LIMIT)? + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err("WAV exceeds 16 MiB".into());
    }
    // The existing decoder requires a bundle member spelling. Only its PCM
    // leaves this call. Application allocates all native identities.
    let wave = LegacyWaveCapture::decode(
        LegacyWaveKey::parse("samples/1.wav".into())?,
        bytes.into_boxed_slice(),
        LegacyWaveLimits {
            source: LegacyWaveBytes::new(LIMIT),
            pcm: LegacyPcmBytes::new(4 * LIMIT),
        },
    )?;
    let pcm = CanonicalAsset::from_bytes(AssetEncoding::PcmF32LeV1, wave.pcm().bytes().into())?;
    create(
        pcm,
        name.to_owned(),
        SampleOrigin::Imported { path_hint: None },
        MidiNote::new(60)?,
    )
}
