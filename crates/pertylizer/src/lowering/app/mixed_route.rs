//! Feature-gated entry points; the ordinary V2 route keeps its compiled-only policy.
use super::*;
use crate::lowering::mixed::{
    ContinuationPermission, LiveBinding, MixedHeldOwners, MixedPlaybackError,
    MixedResourceAssessment, resources::MixedOwnerCount,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum SoftwareSource {
    ComputerKeyboard,
    OnScreenKeyboard,
}
impl SoftwareSource {
    /// The source's lane in the mixed owner's bridge. At one nominal stamp the bridge
    /// applies the first lane's messages before the second's.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::ComputerKeyboard => 0,
            Self::OnScreenKeyboard => 1,
        }
    }
}

/// Keeps a refused combined resource assessment for `SongSwitch::mixed_resources`.
#[derive(Debug, thiserror::Error)]
enum MixedPreparationRefusal {
    #[error("{0}")]
    Other(String),
    #[error("{0}")]
    Resources(Box<MixedResourceAssessment>),
}
impl From<String> for MixedPreparationRefusal {
    fn from(error: String) -> Self {
        Self::Other(error)
    }
}

pub(super) struct PreparedMixedInstall {
    pub(super) control: super::super::mixed::MixedPlayback,
    pub(super) audio: Box<super::super::mixed::MixedSongAudio>,
    pub(super) input: Option<MixedPcmInput>,
    pub(super) publication: RenderedPlan,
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
    /// Exhaust `source`'s packet identities in the active owner.
    #[cfg(test)]
    pub(crate) fn exhaust_mixed_source_for_test(&mut self, source: SoftwareSource) {
        self.mixed
            .as_mut()
            .expect("active mixed test owner")
            .exhaust_source_for_test(source.index());
    }
    /// Halt the active owner's bridge.
    #[cfg(test)]
    pub(crate) fn halt_mixed_bridge_for_test(&mut self) {
        self.mixed
            .as_mut()
            .expect("active mixed test owner")
            .halt_bridge_for_test();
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
        let prepared = match self.prepare_assessed_owner(project, instrument, pcm) {
            Ok(prepared) => prepared,
            Err(refusal) => return Err(self.record_mixed_refusal(refusal)),
        };
        self.publish_mixed_owner(prepared)
    }
    fn record_mixed_refusal(&mut self, refusal: MixedPreparationRefusal) -> String {
        match refusal {
            MixedPreparationRefusal::Other(error) => error,
            MixedPreparationRefusal::Resources(assessment) => {
                let error = assessment.to_string();
                self.refused_mixed_resources = Some(*assessment);
                error
            }
        }
    }
    /// Every owner the switch holds besides an active one, with its four owner places.
    fn mixed_held_owners(&self) -> MixedHeldOwners {
        MixedHeldOwners::new(
            MixedOwnerCount::new(SLOTS),
            self.retiring_mixed
                .iter()
                .map(|(_, mixed)| mixed.held_owner())
                .chain(
                    self.mixed_results
                        .iter()
                        .map(MixedSessionResult::held_owner),
                )
                .collect(),
        )
    }
    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn prepare_mixed_owner(
        &self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        pcm: Option<MixedPcmConfig>,
    ) -> Result<PreparedMixedInstall, String> {
        self.prepare_assessed_owner(project, instrument, pcm)
            .map_err(|refusal| refusal.to_string())
    }
    fn prepare_assessed_owner(
        &self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        pcm: Option<MixedPcmConfig>,
    ) -> Result<PreparedMixedInstall, MixedPreparationRefusal> {
        if self.processor_retirement() != ProcessorRetirement::Pending {
            return Err(
                "the backend destroyed this audio processor; create a fresh switch"
                    .to_owned()
                    .into(),
            );
        }
        // Owner places are part of the combined assessment below.
        if !self.is_released() {
            return Err("wait for the previous audio owner to retire"
                .to_owned()
                .into());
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
                )
                .into());
            }
        };
        let profile =
            HostProfile::harness(rate, FrameCount::new(MAX_CALLBACK_FRAMES as u64), layout)
                .map_err(|error| error.to_string())?;
        if ![44_100.0, 48_000.0, 96_000.0, 192_000.0]
            .contains(&profile.capabilities().sample_rate().as_f32())
        {
            return Err(
                "mixed software playback admits only 44.1, 48, 96 or 192 kHz"
                    .to_owned()
                    .into(),
            );
        }
        let digest = LoweredProjectDigest::of(project).map_err(|error| error.to_string())?;
        let (mut control, mut audio) = super::super::mixed::prepare(
            project,
            profile,
            LiveBinding::software(instrument),
            &self.mixed_held_owners(),
            pcm.is_some(),
            &self.midi_cc,
        )
        .map_err(|error| match error {
            MixedPlaybackError::Resources(assessment) => {
                MixedPreparationRefusal::Resources(assessment)
            }
            error => MixedPreparationRefusal::Other(error.to_string()),
        })?;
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
        Ok(PreparedMixedInstall {
            control,
            audio: Box::new(audio),
            input,
            publication: RenderedPlan {
                install: sequence,
                plan,
                project: digest,
            },
        })
    }
    fn publish_mixed_owner(
        &mut self,
        prepared: PreparedMixedInstall,
    ) -> Result<Option<MixedPcmInput>, String> {
        let PreparedMixedInstall {
            control,
            audio,
            input,
            publication,
        } = prepared;
        let sequence = publication.install;
        self.commands
            .try_push(SwitchCommand::InstallMixed(sequence, audio))
            .map_err(|_| "switch command ring is full".to_owned())?;
        self.omissions = control.omissions().to_vec();
        self.latest_plan = Some(publication);
        self.identity_lineage = self
            .identity_source
            .as_ref()
            .and_then(|source| source.shared_graph.identity_lineage());
        self.muted_until.store(sequence.as_u64(), Ordering::Release);
        self.refused_mixed_resources = None;
        self.mixed = Some(control);
        self.sent = sequence;
        self.occupied = true;
        Ok(input)
    }
    #[cfg(all(target_os = "linux", feature = "gui-egui"))]
    pub(crate) fn enable_mixed_with_native_pcm_from(
        &mut self,
        project: impl FnOnce() -> crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        device: NativePcmDevice,
        config: NativePcmConfig,
    ) -> Result<(), String> {
        self.enable_native_from_using(project, instrument, config.pcm(), |input, capture| {
            super::native_pcm::NativePcmOwner::build(device, config, input, capture)
        })
    }
    #[cfg(all(target_os = "linux", any(feature = "gui-egui", test)))]
    pub(super) fn enable_native_from_using(
        &mut self,
        project: impl FnOnce() -> crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        config: MixedPcmConfig,
        build: impl FnOnce(
            MixedPcmInput,
            &mut MixedPcmCapture,
        ) -> Result<super::native_pcm::NativePcmOwner, NativePcmError>,
    ) -> Result<(), String> {
        let snapshot = self.snapshot(project);
        self.enable_native_using(&snapshot.project, instrument, config, build)?;
        self.identity_lineage = snapshot.lineage;
        Ok(())
    }
    /// True only after the previous native owner and any unmatched return token are gone.
    #[cfg(all(target_os = "linux", test))]
    #[must_use]
    pub(crate) fn native_pcm_available(&self) -> bool {
        self.native_pcm_start_refusal().is_none()
    }
    /// Cold preconditions, checked before the GUI suspends V1 or consumes input resources.
    #[cfg(all(target_os = "linux", any(feature = "gui-egui", test)))]
    pub(crate) fn native_pcm_start_refusal(&self) -> Option<&'static str> {
        if self.processor_retirement() != ProcessorRetirement::Pending {
            Some("The output processor was destroyed; restart Pertylizer before starting input")
        } else if let Some(native) = &self.native_pcm {
            Some(if native.status().shutdown_pending {
                "Wait for input shutdown to finish"
            } else {
                "Stop the current input and return to V1 before starting input"
            })
        } else if self.native_pcm_token.is_some() {
            Some("Input stopped; wait for its capture return to finish")
        } else if !self.is_released() {
            Some("Return to V1 before starting audio input")
        } else if self.retiring_mixed.len() + self.mixed_results.len() >= SLOTS {
            Some("Discard retained sessions before starting another input session")
        } else {
            None
        }
    }
    /// Native custody includes a joined stream's unmatched capture-return token.
    #[cfg(all(target_os = "linux", any(feature = "gui-egui", test)))]
    #[must_use]
    pub(crate) fn native_pcm_owned(&self) -> bool {
        self.native_pcm.is_some() || self.native_pcm_token.is_some()
    }
    #[cfg(all(target_os = "linux", feature = "gui-egui"))]
    #[must_use]
    pub(crate) fn native_pcm_stream_owned(&self) -> bool {
        self.native_pcm.is_some()
    }
    #[cfg(target_os = "linux")]
    pub fn enable_mixed_with_native_pcm(
        &mut self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        device: NativePcmDevice,
        config: NativePcmConfig,
    ) -> Result<(), String> {
        self.enable_native_using(project, instrument, config.pcm(), |input, capture| {
            super::native_pcm::NativePcmOwner::build(device, config, input, capture)
        })
    }
    #[cfg(target_os = "linux")]
    pub(super) fn enable_native_using(
        &mut self,
        project: &crate::project::ProjectFile,
        instrument: synth_core::InstrumentId,
        config: MixedPcmConfig,
        build: impl FnOnce(
            MixedPcmInput,
            &mut MixedPcmCapture,
        ) -> Result<super::native_pcm::NativePcmOwner, NativePcmError>,
    ) -> Result<(), String> {
        if self.native_pcm.is_some() || self.native_pcm_token.is_some() {
            return Err("the previous native input still owns its source".to_owned());
        }
        let mut prepared = match self.prepare_assessed_owner(project, instrument, Some(config)) {
            Ok(prepared) => prepared,
            Err(refusal) => return Err(self.record_mixed_refusal(refusal)),
        };
        let input = prepared
            .input
            .take()
            .ok_or_else(|| "PCM input was not prepared".to_owned())?;
        let capture = prepared
            .control
            .pcm_mut()
            .ok_or_else(|| "PCM capture was not prepared".to_owned())?;
        let native = build(input, capture).map_err(|error| error.to_string())?;
        self.publish_mixed_owner(prepared)?;
        self.native_pcm_status = Some(native.status());
        self.native_pcm = Some(native);
        Ok(())
    }
    #[cfg(target_os = "linux")]
    pub fn native_pcm_status(&self) -> Option<NativePcmStatus> {
        self.native_pcm
            .as_ref()
            .map(super::native_pcm::NativePcmOwner::status)
            .or(self.native_pcm_status)
    }
    #[cfg(target_os = "linux")]
    pub fn stop_native_pcm(&mut self) {
        if let Some(mut native) = self.native_pcm.take() {
            if let Some((token, status)) = native.finish() {
                self.native_pcm_status = Some(status);
                if let Some(token) = token
                    && let Err(token) = self.complete_mixed_pcm(token)
                {
                    self.native_pcm_token = Some(token);
                    self.notices.push(
                        "Native input stopped; its capture owner is still pending".to_owned(),
                    );
                }
            } else {
                if !self
                    .native_pcm_status
                    .is_some_and(|status| status.shutdown_pending)
                {
                    self.notices.push(
                        "Native input shutdown is pending: callback destruction was not acknowledged; storage remains retained".to_owned(),
                    );
                }
                self.native_pcm_status = Some(native.status());
                self.native_pcm = Some(native);
            }
        }
    }
    #[cfg(target_os = "linux")]
    pub(super) fn poll_native_pcm(&mut self) {
        if let Some(token) = self.native_pcm_token.take()
            && let Err(token) = self.complete_mixed_pcm(token)
        {
            self.native_pcm_token = Some(token);
        }
        let Some(native) = self.native_pcm.take() else {
            return;
        };
        let limit = native.lease().is_some_and(|lease| {
            self.mixed
                .as_mut()
                .and_then(|mixed| mixed.pcm_mut())
                .is_some_and(|capture| capture.native_limit_reached(lease))
                || self.retiring_mixed.iter_mut().any(|(_, mixed)| {
                    mixed
                        .pcm_mut()
                        .is_some_and(|capture| capture.native_limit_reached(lease))
                })
                || self.mixed_results.iter_mut().any(|mixed| {
                    mixed
                        .pcm_mut()
                        .is_some_and(|capture| capture.native_limit_reached(lease))
                })
        });
        let stop = limit || native.failed() || native.lease().is_some_and(|lease| lease.stopping());
        self.native_pcm_status = Some(native.status());
        self.native_pcm = Some(native);
        if stop {
            self.stop_native_pcm();
        }
    }
    pub fn mixed_instrument(&self) -> Option<synth_core::InstrumentId> {
        self.mixed
            .as_ref()
            .map(|mixed| mixed.binding().instrument())
    }
    pub(super) fn mixed_project_changed(&mut self, snapshot: &EditSnapshot) {
        // An explicit newer edit permits a fresh attempt even while transport or
        // an older edit still owns the credit. Passive polling never enters here
        // for an unsuperseded declined edit.
        self.running_declined = false;
        if self.pending_running.is_some()
            || self.mixed.as_ref().is_some_and(|mixed| mixed.editing())
        {
            if let Some(pending) = &mut self.pending_running {
                pending.superseded = true;
            }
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
        let held = self.mixed_held_owners();
        #[cfg(test)]
        let before_publication = std::cell::RefCell::new(self.before_edit_publication.take());
        #[cfg(test)]
        let initially_checked = std::cell::Cell::new(false);
        let Some(mixed) = &mut self.mixed else {
            return;
        };
        match mixed.replace(
            &snapshot.project,
            install,
            move || {
                #[cfg(test)]
                if initially_checked.replace(true)
                    && let Some(hook) = before_publication.borrow_mut().take()
                {
                    hook();
                }
                let Some(source) = &source else {
                    return ContinuationPermission::Fixed;
                };
                if lineage.is_some()
                    && old_lineage == lineage
                    && source.shared_graph.identity_lineage() == lineage
                {
                    ContinuationPermission::Structural
                } else {
                    ContinuationPermission::Reset
                }
            },
            &held,
            &self.midi_cc,
        ) {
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
                    self.running_declined = !pending.superseded;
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
    /// One software control change for the saved Mod Grid's MIDI CC sources.
    ///
    /// CC 123 selects the mixed owner's host Panic, never controller state. Unlike
    /// V1's All Notes Off, that existing host operation preserves pedal state.
    /// Every other control change is staged into the mixed owner, if one is playing,
    /// beside that source's notes, where it reaches the saved Mod Grid's MIDI CC sources
    /// for its controller on its channel or on omni, and is retained as V1's CC state
    /// whether or not an owner took it, in the order the owner's bridge applies it
    /// (`midi_cc` module documentation). CC 1 is the mod wheel's cell, as V1 mirrors it.
    /// CC 64 writes only its cells; sustain uses the separate note-input lane.
    /// Every refusal is a notice.
    pub fn mixed_control_change(&mut self, source: SoftwareSource, bytes: [u8; 3]) {
        use super::super::midi_cc::{MidiCcError, MidiCcInput, MidiCcOrder};
        match MidiCcInput::from_bytes(bytes) {
            Ok(input) => {
                let order = self.mixed.as_mut().and_then(|mixed| {
                    let owner = mixed.owner_install();
                    let at = match mixed.control_change(source.index(), input) {
                        Ok(at) => Some(at),
                        Err(refusal) => {
                            self.notices.push(refusal.error.to_string());
                            refusal.at
                        }
                    };
                    at.map(|at| MidiCcOrder::new(owner, at, source))
                });
                self.midi_cc.retain_ordered(input, order);
            }
            Err(MidiCcError::AllNotesOff) => {
                if let Some(mixed) = &mut self.mixed
                    && let Err(error) = mixed.all_notes_off()
                {
                    self.notices.push(error.to_string());
                }
            }
            Err(error) => self
                .notices
                .push(format!("Mixed software control change: {error}")),
        }
    }
    /// The value V1's retained CC state holds for `selector`, `None` until one arrives.
    pub fn mixed_control_value(
        &self,
        selector: super::super::midi_cc::MidiCcSelector,
    ) -> Option<synth_engine_v2::quantities::NormalizedLevel> {
        self.midi_cc.value(selector)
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
    /// The latest combined resource assessment: the active owner's preparation or latest
    /// transition, otherwise the last refused preparation. It is provisional and
    /// development-only; its production standing is never qualified.
    pub fn mixed_resources(&self) -> Option<&MixedResourceAssessment> {
        match &self.mixed {
            Some(mixed) => Some(mixed.resources()),
            None => self.refused_mixed_resources.as_ref(),
        }
    }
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
