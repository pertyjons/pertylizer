//! Cold Linux ALSA custody for the experimental mixed PCM source.
use super::*;
use crate::lowering::mixed::MixedPcmLease;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use synth_core::audio::{BufferSize, DeviceSampleRate};
use synth_engine_v2::quantities::PreparedBytes;

const OVERHEAD: PreparedBytes = PreparedBytes::measured(16 * 1024);
const NONE: u8 = 0;
const FAULT: u8 = 1;
const LOST: u8 = 2;

#[derive(Debug, thiserror::Error)]
pub enum NativePcmError {
    #[error("native mixed input: {0}")]
    Backend(String),
}
fn error(value: impl std::fmt::Display) -> NativePcmError {
    NativePcmError::Backend(value.to_string())
}

/// A process-local device handle selected from the ALSA host, never a persisted index/name.
#[must_use]
#[derive(Clone)]
pub struct NativePcmDevice(cpal::Device);
impl NativePcmDevice {
    pub fn default_alsa() -> Result<Self, NativePcmError> {
        let host = cpal::host_from_id(cpal::HostId::Alsa).map_err(error)?;
        host.default_input_device()
            .map(Self)
            .ok_or_else(|| error("no default ALSA input"))
    }
    pub fn alsa_inputs() -> Result<Vec<Self>, NativePcmError> {
        let host = cpal::host_from_id(cpal::HostId::Alsa).map_err(error)?;
        Ok(host.input_devices().map_err(error)?.map(Self).collect())
    }
    pub fn name(&self) -> Result<String, NativePcmError> {
        self.0
            .description()
            .map(|description| description.name().to_owned())
            .map_err(error)
    }
    /// Human-readable disambiguation, never used to reconstruct the selected handle.
    #[cfg(feature = "gui-egui")]
    pub(crate) fn selection_label(&self) -> Result<String, NativePcmError> {
        Ok(format!(
            "{} ({})",
            self.name()?,
            self.0.id().map_err(error)?
        ))
    }
    pub fn configuration(
        &self,
        buffer: BufferSize,
        frames: FrameCount,
    ) -> Result<NativePcmConfig, NativePcmError> {
        let config = self.0.default_input_config().map_err(error)?;
        Self::prepare_configuration(&config, buffer, frames)
    }
    /// Prepare a finite one-second take from one queried default configuration.
    #[cfg(feature = "gui-egui")]
    pub(crate) fn one_second_configuration(
        &self,
        buffer: BufferSize,
    ) -> Result<NativePcmConfig, NativePcmError> {
        let config = self.0.default_input_config().map_err(error)?;
        Self::prepare_one_second_configuration(&config, buffer)
    }
    #[cfg(any(feature = "gui-egui", test))]
    fn prepare_one_second_configuration(
        config: &cpal::SupportedStreamConfig,
        buffer: BufferSize,
    ) -> Result<NativePcmConfig, NativePcmError> {
        Self::prepare_configuration(
            config,
            buffer,
            FrameCount::new(u64::from(config.sample_rate())),
        )
    }
    fn prepare_configuration(
        config: &cpal::SupportedStreamConfig,
        buffer: BufferSize,
        frames: FrameCount,
    ) -> Result<NativePcmConfig, NativePcmError> {
        let layout = match config.channels() {
            1 => ChannelLayout::Mono,
            2 => ChannelLayout::Stereo,
            _ => return Err(error("input must be mono or stereo")),
        };
        let kind = SampleKind::from_format(config.sample_format())?;
        let rate = DeviceSampleRate::new(config.sample_rate());
        let pcm = MixedPcmConfig::new(rate, layout, frames).map_err(error)?;
        if buffer.as_u32() == 0 || buffer.as_u32() as usize > MAX_CALLBACK_FRAMES {
            return Err(error("input callback exceeds the prepared limit"));
        }
        Ok(NativePcmConfig { pcm, buffer, kind })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SampleKind {
    Float,
    Signed16,
    Signed24,
}
impl SampleKind {
    /// Accept the queried default format as delivered; never substitute another.
    fn from_format(format: cpal::SampleFormat) -> Result<Self, NativePcmError> {
        match format {
            cpal::SampleFormat::F32 => Ok(Self::Float),
            cpal::SampleFormat::I16 => Ok(Self::Signed16),
            cpal::SampleFormat::I24 => Ok(Self::Signed24),
            other => Err(error(format_args!(
                "default input format {other} is unsupported; \
                 accepted formats are f32, signed 16-bit and signed 24-bit"
            ))),
        }
    }
    /// The only mapping from an accepted kind to the sample type given to CPAL.
    fn open<O: SampleOpener>(self, opener: O) -> O::Output {
        match self {
            Self::Float => opener.open::<f32>(),
            Self::Signed16 => opener.open::<i16>(),
            Self::Signed24 => opener.open::<cpal::I24>(),
        }
    }
}
trait SampleOpener {
    type Output;
    fn open<T: NativeSample>(self) -> Self::Output;
}
/// A CPAL sample type with an original-PCM normalization into the mixed input.
trait NativeSample: cpal::SizedSample + Send + 'static {
    fn process(
        input: &mut MixedPcmInput,
        samples: &[Self],
        stamp: cpal::InputStreamTimestamp,
    ) -> Result<MixedPcmInputReport, MixedPcmError>;
}
impl NativeSample for f32 {
    fn process(
        input: &mut MixedPcmInput,
        samples: &[Self],
        stamp: cpal::InputStreamTimestamp,
    ) -> Result<MixedPcmInputReport, MixedPcmError> {
        input.process(samples, Some(stamp))
    }
}
impl NativeSample for i16 {
    fn process(
        input: &mut MixedPcmInput,
        samples: &[Self],
        stamp: cpal::InputStreamTimestamp,
    ) -> Result<MixedPcmInputReport, MixedPcmError> {
        input.process_i16(samples, Some(stamp))
    }
}
impl NativeSample for cpal::I24 {
    fn process(
        input: &mut MixedPcmInput,
        samples: &[Self],
        stamp: cpal::InputStreamTimestamp,
    ) -> Result<MixedPcmInputReport, MixedPcmError> {
        input.process_i24(samples, Some(stamp))
    }
}
#[derive(Clone, Copy)]
#[must_use]
pub struct NativePcmConfig {
    pcm: MixedPcmConfig,
    buffer: BufferSize,
    kind: SampleKind,
}
impl NativePcmConfig {
    pub const fn pcm(self) -> MixedPcmConfig {
        self.pcm
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use]
pub struct NativePcmStatus {
    pub realtime_denied: bool,
    pub source_fault: bool,
    pub device_lost: bool,
    pub callback_panicked: bool,
    pub return_failed: bool,
    pub callback_closed: bool,
    pub shutdown_pending: bool,
}
#[derive(Default)]
struct Signals {
    fatal: AtomicU8,
    fault_seen: AtomicBool,
    input_gap: AtomicBool,
    realtime_denied: AtomicBool,
    stop: AtomicBool,
    panicked: AtomicBool,
    return_failed: AtomicBool,
    closed: AtomicBool,
}
impl Signals {
    fn fault(&self) {
        if self.fatal.load(Ordering::Relaxed) != LOST {
            self.fault_seen.store(true, Ordering::Release);
            self.fatal.store(FAULT, Ordering::Release);
        }
    }
    fn backend_error(&self, kind: cpal::ErrorKind) {
        match kind {
            cpal::ErrorKind::RealtimeDenied => self.realtime_denied.store(true, Ordering::Release),
            cpal::ErrorKind::DeviceNotAvailable => self.fatal.store(LOST, Ordering::Release),
            _ => self.fault(),
        }
    }
    fn status(&self) -> NativePcmStatus {
        let fatal = self.fatal.load(Ordering::Acquire);
        NativePcmStatus {
            realtime_denied: self.realtime_denied.load(Ordering::Acquire),
            source_fault: self.fault_seen.load(Ordering::Acquire),
            device_lost: fatal == LOST,
            callback_panicked: self.panicked.load(Ordering::Acquire),
            return_failed: self.return_failed.load(Ordering::Acquire),
            callback_closed: self.closed.load(Ordering::Acquire),
            shutdown_pending: self.stop.load(Ordering::Acquire)
                && !self.closed.load(Ordering::Acquire),
        }
    }
}
struct Callback {
    input: Option<MixedPcmInput>,
    returned: HeapProd<StoppedMixedPcmInput>,
    signals: Arc<Signals>,
}
impl Callback {
    fn admitted(&self) -> bool {
        self.signals.fatal.load(Ordering::Acquire) == NONE
            && !self.signals.input_gap.load(Ordering::Acquire)
            && !self.signals.stop.load(Ordering::Acquire)
    }
    fn refused(&self, result: Result<MixedPcmInputReport, MixedPcmError>) {
        if result.as_ref().is_ok_and(|report| report.gap.is_some()) {
            self.signals.input_gap.store(true, Ordering::Release);
        }
        if result.is_err()
            && self
                .input
                .as_ref()
                .is_some_and(|input| !input.session_stopping())
        {
            self.signals.fault();
        }
    }
    fn deliver<T: NativeSample>(&mut self, samples: &[T], stamp: cpal::InputStreamTimestamp) {
        if !self.admitted() {
            return;
        }
        if let Some(input) = &mut self.input {
            let result = T::process(input, samples, stamp);
            self.refused(result);
        }
    }
    /// The data callback handed to the backend; dropping it drops this callback.
    fn into_data<T: NativeSample>(
        mut self,
    ) -> impl FnMut(&[T], &cpal::InputCallbackInfo) + Send + 'static {
        move |samples, info| self.deliver(samples, info.timestamp())
    }
}
impl Drop for Callback {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.signals.panicked.store(true, Ordering::Release);
            self.signals.fault();
        }
        if !self.signals.stop.load(Ordering::Acquire) {
            self.signals.fault();
        }
        if let Some(input) = self.input.take() {
            let fatal = self.signals.fatal.load(Ordering::Acquire);
            if fatal == FAULT {
                input.mark_native_fault();
            }
            let reason = if fatal == LOST {
                MixedPcmStop::DeviceLost
            } else {
                MixedPcmStop::Finished
            };
            if let Err(token) = self.returned.try_push(input.stop(reason)) {
                self.signals.return_failed.store(true, Ordering::Release);
                // The cold owner still retains both storage roots and SourceLife.
                drop(token);
            }
        }
        self.signals.closed.store(true, Ordering::Release);
    }
}
trait BackendStream: Send {
    fn play(&self) -> Result<(), NativePcmError>;
    fn period(&self) -> Result<cpal::FrameCount, NativePcmError>;
}
impl BackendStream for cpal::Stream {
    fn play(&self) -> Result<(), NativePcmError> {
        StreamTrait::play(self).map_err(error)
    }
    fn period(&self) -> Result<cpal::FrameCount, NativePcmError> {
        self.buffer_size().map_err(error)
    }
}
struct CpalOpener {
    device: cpal::Device,
    settings: cpal::StreamConfig,
    callback: Callback,
    signals: Arc<Signals>,
}
impl SampleOpener for CpalOpener {
    type Output = Result<cpal::Stream, cpal::Error>;
    fn open<T: NativeSample>(self) -> Self::Output {
        let signals = self.signals;
        self.device.build_input_stream::<T, _, _>(
            self.settings,
            self.callback.into_data::<T>(),
            move |failure: cpal::Error| signals.backend_error(failure.kind()),
            Some(std::time::Duration::from_millis(100)),
        )
    }
}
struct Roots {
    lease: MixedPcmLease,
    returned: HeapCons<StoppedMixedPcmInput>,
    signals: Arc<Signals>,
}
#[must_use]
pub(super) struct NativePcmOwner {
    stream: Option<Box<dyn BackendStream>>,
    roots: Option<Roots>,
}
impl NativePcmOwner {
    pub(super) fn build(
        device: NativePcmDevice,
        config: NativePcmConfig,
        input: MixedPcmInput,
        capture: &mut MixedPcmCapture,
    ) -> Result<Self, NativePcmError> {
        Self::build_with(input, capture, |callback, signals| {
            let (rate, layout) = config.pcm.native_format();
            let settings = cpal::StreamConfig {
                channels: u16::try_from(layout.channels()).map_err(error)?,
                sample_rate: rate.as_u32(),
                buffer_size: cpal::BufferSize::Fixed(config.buffer.as_u32()),
            };
            let stream = config
                .kind
                .open(CpalOpener {
                    device: device.0,
                    settings,
                    callback,
                    signals,
                })
                .map_err(error)?;
            Ok(Box::new(stream))
        })
    }
    fn build_with(
        input: MixedPcmInput,
        capture: &mut MixedPcmCapture,
        build: impl FnOnce(Callback, Arc<Signals>) -> Result<Box<dyn BackendStream>, NativePcmError>,
    ) -> Result<Self, NativePcmError> {
        let lease = capture.native_lease(&input, OVERHEAD).map_err(error)?;
        let (returned, receiver) = HeapRb::new(1).split();
        let signals = Arc::new(Signals::default());
        let callback = Callback {
            input: Some(input),
            returned,
            signals: Arc::clone(&signals),
        };
        // Receiver/lease stay outside the unwind boundary, including spawn failure.
        let mut owner = Self {
            stream: None,
            roots: Some(Roots {
                lease,
                returned: receiver,
                signals: Arc::clone(&signals),
            }),
        };
        let built =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build(callback, signals)));
        let stream = built.map_err(|_| error("input construction panicked"))??;
        owner.stream = Some(stream);
        let period = owner
            .stream
            .as_ref()
            .ok_or_else(|| error("input stream missing"))?
            .period()?;
        if period == 0 || period as usize > MAX_CALLBACK_FRAMES {
            return Err(error("actual input period exceeds the prepared bound"));
        }
        if owner.failed() {
            return Err(error("input worker ended during construction"));
        }
        owner
            .stream
            .as_ref()
            .ok_or_else(|| error("input stream missing"))?
            .play()?;
        if owner.failed() {
            return Err(error("input worker failed before installation"));
        }
        Ok(owner)
    }
    pub(super) fn lease(&self) -> Option<&MixedPcmLease> {
        self.roots.as_ref().map(|roots| &roots.lease)
    }
    pub(super) fn failed(&self) -> bool {
        self.roots.as_ref().is_some_and(|roots| {
            roots.signals.fatal.load(Ordering::Acquire) != NONE
                || roots.signals.input_gap.load(Ordering::Acquire)
                || roots.signals.stop.load(Ordering::Acquire)
                || roots.signals.closed.load(Ordering::Acquire)
        })
    }
    pub(super) fn status(&self) -> NativePcmStatus {
        self.roots
            .as_ref()
            .map_or_else(NativePcmStatus::default, |roots| roots.signals.status())
    }
    pub(super) fn finish(&mut self) -> Option<(Option<StoppedMixedPcmInput>, NativePcmStatus)> {
        let roots = self.roots.as_mut()?;
        roots.signals.stop.store(true, Ordering::Release);
        drop(self.stream.take());
        if !roots.signals.closed.load(Ordering::Acquire) {
            return None;
        }
        let token = roots.returned.try_pop();
        let status = roots.signals.status();
        // Native worker has joined; release the lease before control's try_unwrap.
        drop(self.roots.take());
        Some((token, status))
    }
}
impl Drop for NativePcmOwner {
    fn drop(&mut self) {
        if self.finish().is_none()
            && let Some(roots) = self.roots.take()
        {
            // Supported ALSA joins in Drop. A violated host contract must retain
            // roots rather than make an unknown callback their final deallocator.
            std::mem::forget(roots);
            tracing::error!(
                "native mixed input callback did not acknowledge destruction; roots retained"
            );
        }
    }
}

#[cfg(test)]
mod tests;
