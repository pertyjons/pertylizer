//! Studio retains the render capture and its output journal across document changes.
use super::*;
use synth_core_v2::DeviceSampleRate;
use synth_native_render::owned_patch::jobs::{NativeJobs, admit_wav};
use synth_project_v2::{
    authoring::jobs::{JobBytes, JobCount, JobId, JobLimits, JobObservation, WorkCount},
    automation::SongTick,
};

impl Document {
    pub fn render_wav(
        &self,
        destination: &Path,
        expected: ExpectedRevision,
        rate: DeviceSampleRate,
        end: SongTick,
    ) -> Result<JobId, Error> {
        let path = SavePath::try_from(std::path::absolute(destination)?)?;
        let mut files = self.workspace.files.borrow_mut();
        let lease = files.reserve_job_export(&self.id, path)?;
        let mut retained = self.workspace.renders.borrow_mut();
        if retained.is_none() {
            *retained = Some(NativeJobs::new(
                JobLimits {
                    records: JobCount::new(1),
                    queued: JobCount::new(1),
                    workers: JobCount::new(1),
                    captured_bytes: JobBytes::new(512 << 20),
                    result_bytes: JobBytes::new(256 << 20),
                    items_per_job: WorkCount::new(1),
                    frames_per_job: WorkCount::new(24_000_000),
                    artifacts_per_job: JobCount::new(1),
                    path_bytes: JobBytes::new(4096),
                },
                &[],
            )?);
        }
        let jobs = retained.as_mut().ok_or("WAV job registry unavailable")?;
        let id = admit_wav(
            jobs,
            files.application(&self.id)?,
            expected,
            &lease,
            rate,
            end,
        )?;
        self.workspace.render_output.replace(Some(lease));
        jobs.dispatch()?;
        Ok(id)
    }
}
impl Workspace {
    pub fn set_feedback(&self, feedback: pert_ui::Signal<String>) {
        self.feedback.replace(Some(feedback));
    }
    pub fn can_quit(&self) -> Result<bool, Error> {
        let mut retained = self.renders.borrow_mut();
        let Some(jobs) = retained.as_mut() else {
            return Ok(true);
        };
        jobs.poll()?;
        if !jobs.list()?.is_empty() {
            if let Some(signal) = &*self.feedback.borrow() {
                signal.set("A WAV job is retained. Inspect, cancel or acknowledge it in the File menu before quitting.".into())?;
            }
            return Ok(false);
        }
        Ok(matches!(
            jobs.close()?,
            synth_project_v2::authoring::jobs::CloseResult::Ready
        ))
    }
    pub fn render_status(&self) -> Result<JobObservation, Error> {
        let mut retained = self.renders.borrow_mut();
        let jobs = retained.as_mut().ok_or("No WAV job")?;
        jobs.poll()?;
        jobs.list()?.pop().ok_or_else(|| "No WAV job".into())
    }
    pub fn cancel_render(&self) -> Result<String, Error> {
        let observation = self.render_status()?;
        let mut retained = self.renders.borrow_mut();
        let jobs = retained.as_mut().ok_or("No WAV job")?;
        Ok(format!(
            "WAV cancellation: {:?}",
            jobs.cancel(observation.id)?
        ))
    }
    pub fn resolve_render(&self) -> Result<String, Error> {
        use synth_project_v2::authoring::jobs::{CustodyDisposition, Resolution, TemporaryOutcome};
        let observation = self.render_status()?;
        let token = observation.token.ok_or("WAV job still running")?;
        let pending = observation
            .temporaries
            .iter()
            .filter(|temp| {
                !matches!(
                    temp.outcome,
                    TemporaryOutcome::Removed | TemporaryOutcome::NotCreated
                ) && !observation
                    .resolutions
                    .iter()
                    .any(|entry| entry.temporary == temp.path)
            })
            .map(|temp| Resolution {
                temporary: temp.path.clone(),
                disposition: CustodyDisposition::Removed,
            })
            .collect();
        let unknown = observation
            .publications
            .iter()
            .any(|output| output.has_unknown_outcome());
        let mut retained = self.renders.borrow_mut();
        let jobs = retained.as_mut().ok_or("No WAV job")?;
        let _resolution = jobs.resolve(token, pending, unknown)?;
        Ok("Recorded acknowledgement. A remaining temporary file must be removed before its custody can be released.".into())
    }
    pub fn render_report(&self) -> Result<String, Error> {
        let observation = self.render_status()?;
        let mut message = describe(&observation);
        if observation.joined {
            let retained = self.renders.borrow();
            let result = retained
                .as_ref()
                .ok_or("No WAV job")?
                .result(observation.id)?;
            if let Some(payload) = result.payload
                && let synth_native_render::owned_patch::jobs::NativeJobResult::Audio(audio) =
                    payload.as_ref()
            {
                message.push_str(&format!(
                    " · renderer {:?} · rate {} Hz · qualifications {:?}",
                    audio.renderer,
                    audio.shape.rate().as_device_rate().as_u32(),
                    audio.qualifications
                ));
            }
        }
        Ok(message)
    }
    pub fn forget_render(&self) -> Result<String, Error> {
        let observation = self.render_status()?;
        let token = observation.token.ok_or("WAV job still running")?;
        let mut retained = self.renders.borrow_mut();
        let jobs = retained.as_mut().ok_or("No WAV job")?;
        jobs.forget(token)?;
        self.render_output.take();
        Ok("Released WAV job and output reservation".into())
    }
}
pub(crate) fn describe(observation: &JobObservation) -> String {
    use synth_project_v2::authoring::jobs::{JobState, PublicationDurability, PublicationOutcome};
    let mut label = format!("WAV {:?}", observation.state);
    if matches!(observation.state, JobState::Failed | JobState::Cancelled) {
        for fact in &observation.publications {
            if fact.outcome == PublicationOutcome::Published {
                let sync = match &fact.durability {
                    Some(PublicationDurability::Synced) => "synced",
                    Some(PublicationDurability::Failed(_)) => "sync failed",
                    _ => "sync unconfirmed",
                };
                label.push_str(&format!(" · Published {} ({sync})", fact.path.display()));
            }
        }
    }
    format!(
        "{label} · {:?} · progress {:?} · diagnostics {:?} · outputs {:?} · temporary files {:?}",
        observation.input,
        observation.progress,
        observation.diagnostics,
        observation.publications,
        observation.temporaries
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};
    use synth_project_v2::authoring::jobs::JobState;

    #[test]
    fn studio_exports_the_same_native_capture_at_two_rates_and_preserves_existing_outputs()
    -> Result<(), Error> {
        let directory = tempfile::tempdir()?;
        let source = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
        let song = crate::song::Song::open_native(&source)?;
        let revision = song.core.snapshot().revision();
        for rate in [DeviceSampleRate::CD_QUALITY, DeviceSampleRate::DVD_QUALITY] {
            let path = directory.path().join(format!("{}.wav", rate.as_u32()));
            for attempt in 0..2 {
                let _id =
                    song.core
                        .render_wav(&path, revision.expected(), rate, SongTick::new(960))?;
                assert!(!song.core.workspace.can_quit()?);
                let deadline = Instant::now() + Duration::from_secs(30);
                let observed = loop {
                    let observed = song.core.workspace.render_status()?;
                    if observed.joined {
                        break observed;
                    }
                    assert!(Instant::now() < deadline);
                    std::thread::sleep(Duration::from_millis(5));
                };
                if attempt == 0 {
                    assert_eq!(
                        observed.state,
                        JobState::Succeeded,
                        "{:?}",
                        observed.diagnostics
                    );
                    let bytes = std::fs::read(&path)?;
                    assert_eq!(&bytes[..4], b"RIFF");
                    assert_eq!(&bytes[8..12], b"WAVE");
                    assert_eq!(u32::from_le_bytes(bytes[24..28].try_into()?), rate.as_u32());
                    let start = bytes
                        .windows(4)
                        .position(|w| w == b"data")
                        .ok_or("Missing WAV data")?
                        + 8;
                    assert!(
                        bytes[start..]
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .any(|sample| f32::from_le_bytes(*sample).abs() > 0.0001)
                    );
                    std::fs::write(&path, b"External replacement")?;
                } else {
                    assert_eq!(observed.state, JobState::Failed);
                    assert_eq!(std::fs::read(&path)?, b"External replacement");
                }
                song.core.workspace.forget_render()?;
            }
        }
        assert_eq!(revision, song.core.snapshot().revision());
        Ok(())
    }
}
