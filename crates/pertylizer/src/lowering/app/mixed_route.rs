//! Feature-gated entry points; the ordinary V2 route keeps its compiled-only policy.
use super::*;
use crate::lowering::mixed::LiveBinding;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum SoftwareSource {
    ComputerKeyboard,
    OnScreenKeyboard,
}
impl SoftwareSource {
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::ComputerKeyboard => 0,
            Self::OnScreenKeyboard => 1,
        }
    }
}

impl SongSwitch {
    #[cfg(test)]
    pub(crate) fn pause_mixed_monitor_reads_for_test(&mut self, paused: bool) {
        self.mixed
            .as_mut()
            .expect("active mixed test owner")
            .pause_monitor_reads_for_test(paused);
    }
    #[cfg(test)]
    pub(crate) fn mixed_load_pressure(&self) -> Option<crate::lowering::mixed::MixedLoadPressure> {
        self.mixed.as_ref().map(|mixed| mixed.load_pressure())
    }
    pub const fn last_mixed_retirement(&self) -> Option<MixedRetirement> {
        self.last_mixed_retirement
    }
    #[cfg(test)]
    pub(crate) fn mixed_reset_pending_for_test(&self) -> bool {
        self.mixed
            .as_ref()
            .is_some_and(|mixed| mixed.reset_pending_for_test())
    }
    #[cfg(test)]
    pub(crate) fn mixed_stopped_position_for_test(
        &self,
    ) -> Option<synth_engine_v2::time::PlanPosition> {
        self.mixed
            .as_ref()
            .and_then(|mixed| mixed.stopped_position_for_test())
    }
    #[cfg(test)]
    pub(crate) fn mixed_anchor_time_for_test(&self) -> Option<synth_engine_v2::time::SampleTime> {
        self.mixed
            .as_ref()
            .map(|mixed| mixed.anchor_time_for_test())
    }
    #[cfg(test)]
    pub(crate) fn mixed_anchor_position_for_test(
        &self,
    ) -> Option<synth_engine_v2::time::PlanPosition> {
        self.mixed
            .as_ref()
            .map(|mixed| mixed.anchor_position_for_test())
    }
    pub fn mixed_active(&self) -> bool {
        self.mixed.is_some()
    }
    pub fn enable_mixed(
        &mut self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
    ) -> bool {
        if let Err(error) = self.prepare_mixed_install(project, instrument, None) {
            self.notices
                .push(format!("Mixed playback refused: {error}"));
            return false;
        }
        true
    }
    pub fn enable_mixed_from(
        &mut self,
        project: impl FnOnce() -> crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
    ) -> bool {
        let snapshot = self.snapshot(project);
        if self.enable_mixed(&snapshot.project, instrument) {
            self.identity_lineage = snapshot.lineage;
            true
        } else {
            false
        }
    }
    /// Software host attachment only. Native endpoint selection and joining remain host responsibilities.
    pub fn enable_mixed_with_pcm(
        &mut self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        config: MixedPcmConfig,
    ) -> Result<MixedPcmInput, String> {
        self.prepare_mixed_install(project, instrument, Some(config))?
            .ok_or_else(|| "PCM input was not prepared".to_owned())
    }
    pub fn mixed_pcm(&self) -> Option<&MixedPcmCapture> {
        self.mixed.as_ref().and_then(|mixed| mixed.pcm())
    }
    pub fn complete_mixed_pcm(
        &mut self,
        mut token: StoppedMixedPcmInput,
    ) -> Result<(), StoppedMixedPcmInput> {
        if let Some(mixed) = &mut self.mixed {
            match mixed.complete_pcm(token) {
                Ok(()) => return Ok(()),
                Err(returned) => token = returned,
            }
        }
        for (_, mixed) in &mut self.retiring_mixed {
            match mixed.complete_pcm(token) {
                Ok(()) => return Ok(()),
                Err(returned) => token = returned,
            }
        }
        for closed in &mut self.mixed_results {
            match closed.complete_pcm(token) {
                Ok(()) => return Ok(()),
                Err(returned) => token = returned,
            }
        }
        Err(token)
    }
    fn prepare_mixed_install(
        &mut self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        pcm: Option<MixedPcmConfig>,
    ) -> Result<Option<MixedPcmInput>, String> {
        if self.processor_retirement() != ProcessorRetirement::Pending {
            return Err(
                "the backend destroyed this audio processor; create a fresh switch".to_owned(),
            );
        }
        if !self.is_released() || self.retiring_mixed.len() + self.mixed_results.len() >= SLOTS {
            return Err("wait for the previous audio owner to retire".to_owned());
        }
        let rate = self.rate.ok_or_else(|| {
            "the output stream's sample rate is unknown or unusable for V2".to_owned()
        })?;
        let layout = match self.channels {
            1 => ChannelLayout::Mono,
            2 => ChannelLayout::Stereo,
            channels => {
                return Err(format!(
                    "mixed playback needs mono or stereo; the device has {channels} channels"
                ));
            }
        };
        let profile =
            HostProfile::harness(rate, FrameCount::new(MAX_CALLBACK_FRAMES as u64), layout)
                .map_err(|error| error.to_string())?;
        if ![44_100.0, 48_000.0, 96_000.0, 192_000.0]
            .contains(&profile.capabilities().sample_rate().as_f32())
        {
            return Err("mixed software playback admits only 44.1, 48, 96 or 192 kHz".to_owned());
        }
        let digest = LoweredProjectDigest::of(project).map_err(|error| error.to_string())?;
        let (mut control, mut audio) =
            super::super::mixed::prepare(project, profile, LiveBinding::software(instrument))
                .map_err(|error| error.to_string())?;
        let input = pcm
            .map(|config| control.attach_pcm(&mut audio, config))
            .transpose()
            .map_err(|error| error.to_string())?;
        let plan = audio.plan_id();
        let sequence = self
            .sent
            .next()
            .ok_or_else(|| "installation identities exhausted".to_owned())?;
        audio.set_install_sequence(sequence);
        control.set_owner_install(sequence);
        self.commands
            .try_push(SwitchCommand::InstallMixed(sequence, Box::new(audio)))
            .map_err(|_| "switch command ring is full".to_owned())?;
        self.omissions = control.omissions().to_vec();
        self.latest_plan = Some(RenderedPlan {
            install: sequence,
            plan,
            project: digest,
        });
        self.identity_lineage = self
            .identity_source
            .as_ref()
            .and_then(|source| source.shared_graph.identity_lineage());
        self.muted_until.store(sequence.as_u64(), Ordering::Release);
        self.mixed = Some(control);
        self.sent = sequence;
        self.occupied = true;
        Ok(input)
    }
    pub fn mixed_instrument(&self) -> Option<synth_core::InstrumentId> {
        self.mixed
            .as_ref()
            .map(|mixed| mixed.binding().instrument())
    }
    pub(super) fn mixed_project_changed(&mut self, snapshot: &EditSnapshot) {
        if self.pending_running.is_some()
            || self.mixed.as_ref().is_some_and(|mixed| mixed.editing())
        {
            self.rebuild_pending = true;
            return;
        }
        let Some(install) = self.sent.next() else {
            self.notices
                .push("Mixed installation identities exhausted; prepare a new switch".to_owned());
            self.disable_pending = true;
            return;
        };
        let digest = match LoweredProjectDigest::of(&snapshot.project) {
            Ok(digest) => digest,
            Err(error) => {
                self.notices.push(error.to_string());
                self.disable_pending = true;
                return;
            }
        };
        let source = self.identity_source.clone();
        let old_lineage = self.identity_lineage;
        let lineage = snapshot.lineage;
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        match mixed.replace(&snapshot.project, install, move || {
            source.as_ref().is_none_or(|source| {
                lineage.is_some()
                    && old_lineage == lineage
                    && source.shared_graph.identity_lineage() == lineage
            })
        }) {
            Ok(plan) => {
                self.pending_running = Some(RunningPublication {
                    install,
                    previous: self.latest_plan,
                    omissions: mixed.candidate_omissions().to_vec(),
                    superseded: false,
                    lineage: snapshot.lineage,
                });
                self.latest_plan = Some(RenderedPlan {
                    install,
                    plan,
                    project: digest,
                });
                self.sent = install;
                self.rebuild_pending = false;
                self.running_declined = false;
            }
            Err(error) => {
                self.notices
                    .push(format!("Mixed edit remains pending: {error}"));
                self.rebuild_pending = true;
                self.running_declined = true;
            }
        }
    }

    pub(super) fn reconcile_mixed_edit(&mut self) {
        let completion = self
            .mixed
            .as_mut()
            .and_then(|mixed| mixed.take_edit_completion());
        if let Some((install, applied)) = completion {
            if let Some(pending) = self.pending_running.take() {
                if pending.install != install {
                    self.disable_pending = true;
                    return;
                }
                if applied {
                    self.omissions = pending.omissions;
                    self.identity_lineage = pending.lineage;
                } else {
                    self.latest_plan = pending.previous;
                    self.rebuild_pending = true;
                    self.running_declined = true;
                }
            } else {
                self.disable_pending = true;
            }
        }
    }

    pub fn mixed_note(&mut self, source: SoftwareSource, note: synth_core::MidiNote, down: bool) {
        let bytes = [
            if down { 0x90 } else { 0x80 },
            note.as_u8(),
            if down { 102 } else { 0 },
        ];
        match synth_engine_v2::recording::notes::Midi1Input::from_bytes(bytes) {
            Ok(input) => self.mixed_input(source, input),
            Err(error) => self.notices.push(format!("Mixed software key: {error}")),
        }
    }
    pub fn mixed_seek_start(&mut self) {
        self.mixed_seek(synth_engine_v2::time::PlanPosition::ZERO);
    }
    pub fn mixed_input(
        &mut self,
        source: SoftwareSource,
        input: synth_engine_v2::recording::notes::Midi1Input,
    ) {
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        if let Err(error) = mixed.stage(source.index(), input) {
            self.notices.push(error.to_string());
        }
    }
    pub fn mixed_looping(&self) -> bool {
        self.mixed.as_ref().is_some_and(|mixed| mixed.looping())
    }
    pub fn mixed_loop(&mut self, enabled: bool) {
        if !enabled {
            self.running_declined = false;
        }
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        if let Err(error) = mixed.loop_song(enabled) {
            self.notices.push(error.to_string());
        }
    }
    pub fn release_mixed_sources(&mut self) {
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        for source in [
            SoftwareSource::ComputerKeyboard,
            SoftwareSource::OnScreenKeyboard,
        ] {
            if let Err(error) = mixed.release_source(source.index()) {
                self.notices.push(error.to_string());
            }
        }
    }
    pub fn mixed_seek(&mut self, position: synth_engine_v2::time::PlanPosition) {
        self.running_declined = false;
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        if let Err(error) = mixed.seek(position) {
            self.notices.push(error.to_string());
        }
    }
    pub fn mixed_pause(&mut self, rewind: bool) {
        self.running_declined = false;
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        if let Err(error) = mixed.pause(rewind) {
            self.notices.push(error.to_string());
        }
    }
    pub fn mixed_play(&mut self) {
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        if let Err(error) = mixed.play() {
            self.notices.push(error.to_string());
        }
    }
}

impl SongSwitch {
    pub fn mixed_capture_monitor_bytes(
        &self,
    ) -> Option<synth_engine_v2::quantities::PreparedBytes> {
        self.mixed
            .as_ref()
            .map(|mixed| mixed.capture_monitor_bytes())
    }
    pub fn mixed_recording(&self) -> Option<&MixedRecording> {
        self.mixed.as_ref().map(|mixed| mixed.recording())
    }
    pub fn mixed_start_recording(&mut self) -> bool {
        if self.processor_retirement() != ProcessorRetirement::Pending {
            self.close_mixed_after_processor_destruction();
            self.notices
                .push("Note capture unavailable after audio processor destruction".to_owned());
            return false;
        }
        let Some(mixed) = &mut self.mixed else {
            return false;
        };
        match mixed.start_recording() {
            Ok(()) => true,
            Err(error) => {
                self.notices.push(format!("Note capture refused: {error}"));
                false
            }
        }
    }
    pub fn mixed_stop_recording(&mut self) -> bool {
        let Some(mixed) = &mut self.mixed else {
            return false;
        };
        match mixed.stop_recording() {
            Ok(()) => true,
            Err(error) => {
                self.notices
                    .push(format!("Note capture stop refused: {error}"));
                false
            }
        }
    }
    pub fn mixed_monitoring_enabled(&self) -> bool {
        self.mixed
            .as_ref()
            .is_some_and(|mixed| mixed.monitoring_enabled())
    }
    pub fn mixed_set_monitoring(&mut self, enabled: bool) {
        if let Some(mixed) = &mut self.mixed {
            mixed.set_monitoring(enabled);
        }
    }
    pub fn discard_retired_mixed_recordings(&mut self) {
        // Explicit consumer disposal after raw source closure and callback retirement.
        for closed in &mut self.mixed_results {
            closed.poll_pcm();
        }
        self.mixed_results.retain(|closed| !closed.can_dispose());
        if !self.mixed_results.is_empty() {
            self.notices.push(
                "PCM results await source quiescence; retained owners were not discarded"
                    .to_owned(),
            );
        }
    }
    pub fn mixed_monitor(&self) -> Option<MixedMonitorRead> {
        let read = self.mixed.as_ref().and_then(|mixed| mixed.monitor())?;
        // A read cannot borrow another plan's callback-confirmed publication.
        (Some(read.observation.plan) == self.rendered_plan_id()).then_some(read)
    }
    pub fn retired_mixed_recordings(&self) -> &[MixedSessionResult] {
        &self.mixed_results
    }
    /// Move a closed recording owner to its consumer; inspection never releases it.
    pub fn take_retired_mixed_recording(
        &mut self,
        session: synth_engine_v2::recording::notes::CaptureSessionId,
    ) -> Option<MixedSessionResult> {
        let index = self
            .mixed_results
            .iter()
            .position(|closed| closed.recording().session() == session)?;
        self.mixed_results[index].poll_pcm();
        if !self.mixed_results[index].can_dispose() {
            self.notices
                .push("PCM result awaits source quiescence; transfer refused".to_owned());
            return None;
        }
        Some(self.mixed_results.remove(index))
    }
}
