//! Integration and conformance tests for revision-pinned asynchronous render, WAV export,
//! audio analysis, and 2D SVG visualization jobs on [`LocalServiceHost`] and [`NativeJobs`]
//! (`ADR-0028`, `JOB-INV-001..021`, `MCP-05`, `MCP-INV-001..004`).

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use synth_core_v2::{DeviceSampleRate, MidiNote};
use synth_native_render::{
    owned_patch::{
        MixPolicy,
        jobs::{
            NativeJobOutput, NativeJobResult, OfflineRenderer, PatternAudioJobRequest,
            PatternJobFrameLimit, admit_pattern_analysis, admit_wav,
        },
    },
    service::{
        EffectGrants, HeadlessCustodyMode, HostDeliveryLimits, JobKindSummary, JobResultPayload,
        JobResultReport, JobStatusSummary, LocalServiceHost, MAX_ERROR_MESSAGE_BYTES,
        MAX_REPLY_BYTES, MAX_SERVICE_JOB_QUALIFICATIONS, MIN_REPLY_BYTES, MonotonicInstant,
        PatternVizView, RenderFrameLimit, ReplyByteBudget, RouteGrants, ServiceError,
        ServiceGrants, ServiceJobLimits, ServiceRequest, ServiceResponse, SessionHandle,
        SubmitOutcome, TRUNCATED_TEXT_SUFFIX, bound_diagnostic_text,
    },
};
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        jobs::{
            CancelOutcome as JobCancelOutcome, CloseResult, JobCount, JobId, JobState,
            PublicationOutcome,
        },
        operations::{
            ApplicationCore, ApplicationLimits, ClipSource, DocumentByteCount, HistoryByteCount,
            HistoryUnitCount, NoteDraft, OperationCount, PatternDraft, PatternTarget, PlaceClip,
            PreparationByteCount, ProjectOperation, RetainedAssetByteCount, TrackTarget,
        },
        revision::{OpenInstanceCount, OpenInstanceRegistry},
        save::SavePath,
    },
    automation::SongTick,
    identity::{InstrumentId, PatternId},
    notes::{ClipTick, NoteVelocity, TickSpan},
    patterns::ClipLength,
    sampling::UnitValue,
    timeline::{LoopMode, Placement},
};

struct TestTempDir(PathBuf);

impl TestTempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        let serial = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pertylizer-async-jobs-{label}-{}-{serial}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open_reference_service() -> (ApplicationService<()>, PatternId, InstrumentId) {
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native project archive");
    };
    let candidate = document.into_candidate();
    let pattern_id = candidate.patterns[0].id;
    let instrument_id = candidate.instruments[0].id;
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    let service = ApplicationService::new(
        ApplicationCore::new(
            owner,
            ApplicationLimits {
                operations: OperationCount::new(64),
                document_bytes: DocumentByteCount::new(10_000_000),
                history_units: HistoryUnitCount::new(64),
                history_bytes: HistoryByteCount::new(1 << 28),
                restoration_bytes: HistoryByteCount::new(1 << 28),
                retained_asset_bytes: RetainedAssetByteCount::new(10_000_000),
                preparation_bytes: PreparationByteCount::new(10_000_000),
                copy_entities: CopyEntityCount::new(4096),
                copy_choices: CopyChoiceCount::new(4096),
            },
        )
        .unwrap(),
    );
    (service, pattern_id, instrument_id)
}

fn note_op(pattern: PatternId, start: u64, pitch: u8) -> ProjectOperation {
    ProjectOperation::AddNote {
        pattern: PatternTarget::Existing(pattern),
        draft: NoteDraft {
            start: ClipTick::new(start),
            duration: Some(TickSpan::new(240)),
            pitch: MidiNote::new(pitch).unwrap(),
            velocity: NoteVelocity::new(UnitValue::try_from(0.85).unwrap()),
            legato: false,
            glide: None,
            expression: None,
            ornament: None,
            note_graph: None,
        },
    }
}

fn full_job_grants() -> ServiceGrants {
    ServiceGrants {
        routes: RouteGrants {
            discover: true,
            read: true,
            analyze: true,
            direct_edit: true,
            batch_edit: true,
            render_offline: true,
            visualize: true,
            jobs: true,
        },
        effects: EffectGrants {
            edit_notes: true,
            edit_patterns: true,
            edit_grids: true,
            edit_arrangement: true,
            edit_instruments: true,
            edit_tracks: true,
            edit_editor: true,
            undo_redo: true,
            measure_audio: true,
            render_svg: true,
            read_job_results: true,
            manage_jobs: true,
            export_wav: true,
        },
    }
}

fn jobs_enabled_limits(custody: HeadlessCustodyMode) -> HostDeliveryLimits {
    HostDeliveryLimits {
        custody,
        job_limits: Some(ServiceJobLimits::DEFAULT),
        ..HostDeliveryLimits::default()
    }
}

fn send_request<P>(
    host: &mut LocalServiceHost<P>,
    session: SessionHandle,
    request: ServiceRequest,
    now_ms: u64,
) -> Result<ServiceResponse, ServiceError> {
    let SubmitOutcome::Admitted { request_id } = host.submit(session, request).unwrap() else {
        panic!("expected direct FIFO admission");
    };
    assert_eq!(host.dispatch_next().unwrap(), Some(request_id));
    let reply = host
        .ack_reply_delivered(session, request_id, MonotonicInstant::from_millis(now_ms))
        .unwrap();
    if let Ok(ref resp) = reply.outcome {
        assert!(
            resp.estimated_bytes() <= host.limits().max_reply_bytes.get(),
            "reply exceeded custody ceiling: {} bytes",
            resp.estimated_bytes()
        );
        assert!(resp.estimated_bytes() <= MAX_REPLY_BYTES);
    }
    reply.outcome
}

fn wait_for_job_joined<P>(
    host: &mut LocalServiceHost<P>,
    session: SessionHandle,
    job_id: JobId,
) -> JobStatusSummary {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut tick = 100u64;
    loop {
        let resp = send_request(host, session, ServiceRequest::GetJobStatus { job_id }, tick)
            .expect("status query should succeed");
        let ServiceResponse::JobStatus(summary) = resp else {
            panic!("expected JobStatus response");
        };
        if summary.joined {
            return summary;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for job {job_id:?} to join (last state: {:?})",
            summary.state
        );
        std::thread::sleep(Duration::from_millis(5));
        tick += 5;
    }
}

#[test]
fn default_host_disables_jobs_until_explicitly_qualified() {
    // `MCP-INV-003` (B7): default host allocates zero job registries/workers and refuses
    // every job request fail-closed even when the caller holds full grants.
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(service, HostDeliveryLimits::default()).unwrap();
    assert!(host.jobs().is_none());
    assert_eq!(host.reconcile_live_state().retained_jobs, 0);
    assert!(matches!(host.close_jobs().unwrap(), CloseResult::Ready));

    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();
    assert!(matches!(
        send_request(&mut host, session, ServiceRequest::ListJobs, 1),
        Err(ServiceError::UnsupportedOperation(_))
    ));
    assert!(matches!(
        send_request(
            &mut host,
            session,
            ServiceRequest::SubmitPatternAnalysisJob {
                expected: rev.expected(),
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames: RenderFrameLimit::new(256).unwrap(),
            },
            2,
        ),
        Err(ServiceError::UnsupportedOperation(_))
    ));
}

#[test]
fn mcp_05_revision_a_jobs_stay_pinned_while_editing_b_and_undo_reproduces_exact_digest() {
    let dir = TestTempDir::new("rev-a-pin");
    let wav_path = dir.path().join("rev_a_export.wav");
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        jobs_enabled_limits(HeadlessCustodyMode::QualifiedMutable),
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();

    let rev_a = host.owner().read().snapshot().revision();
    let frames = RenderFrameLimit::new(24_000).unwrap();

    // Submit revision-A WAV export AND revision-A pattern audio analysis asynchronously.
    let ServiceResponse::JobSubmitted(wav_sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev_a.expected(),
            destination: wav_path.clone(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(960),
        },
        1,
    )
    .unwrap() else {
        panic!("expected JobSubmitted for WAV");
    };
    assert_eq!(wav_sub.pinned_revision, rev_a);
    assert!(wav_sub.dispatch_warning.is_none());

    let ServiceResponse::JobSubmitted(pat_sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev_a.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
        },
        2,
    )
    .unwrap() else {
        panic!("expected JobSubmitted for pattern analysis");
    };
    assert_eq!(pat_sub.pinned_revision, rev_a);

    // Immediately edit document to revision B while revision-A jobs run in the background.
    let ServiceResponse::Edited(edit_b) = send_request(
        &mut host,
        session,
        ServiceRequest::ExecuteEdit {
            expected: rev_a.expected(),
            operation: note_op(pattern_id, 0, 72),
        },
        3,
    )
    .unwrap() else {
        panic!("expected Edited receipt for revision B");
    };
    let rev_b = edit_b.after;
    assert_ne!(rev_a, rev_b);

    // Inspection stays responsive on revision B while background renders execute.
    let ServiceResponse::ProjectOverview(overview) =
        send_request(&mut host, session, ServiceRequest::ProjectOverview, 4).unwrap()
    else {
        panic!("expected ProjectOverview");
    };
    assert_eq!(overview.revision, rev_b);

    // Collect revision-A WAV export job: must identify revision A, label stale == true vs B,
    // and expose mix, requested_end, qualifications, and exact publication facts (`JOB-INV-012`).
    let wav_done = wait_for_job_joined(&mut host, session, wav_sub.job_id);
    assert_eq!(wav_done.state, JobState::Succeeded, "{wav_done:?}");
    assert_eq!(wav_done.kind, JobKindSummary::ArrangementWavExport);
    assert_eq!(wav_done.pinned_revision, rev_a);
    assert_eq!(wav_done.current_revision, rev_b);
    assert!(wav_done.stale);
    assert_eq!(wav_done.published_count.get(), 1);
    assert_eq!(wav_done.failed_or_unknown_publication_count.get(), 0);
    assert_eq!(wav_done.remaining_temporary_count.get(), 0);
    let wav_token = wav_done.token.expect("terminal result token");

    let ServiceResponse::JobResult(wav_report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult {
            job_id: wav_sub.job_id,
        },
        200,
    )
    .unwrap() else {
        panic!("expected JobResult for WAV");
    };
    let JobResultReport {
        summary: wav_summary,
        publications: wav_pubs,
        payload:
            Some(JobResultPayload::ArrangementWavExport {
                renderer,
                mix,
                sample_rate,
                requested_end,
                rendered_frames,
                wav_digest,
                wav_bytes,
                path,
                qualifications,
                ..
            }),
        ..
    } = *wav_report
    else {
        panic!("expected ArrangementWavExport payload");
    };
    assert_eq!(wav_summary.pinned_revision, rev_a);
    assert!(wav_summary.stale);
    assert_eq!(renderer, OfflineRenderer::NativeExact);
    assert_eq!(mix, MixPolicy::FloatHeadroom);
    assert_eq!(requested_end, SongTick::new(960));
    assert_eq!(sample_rate, DeviceSampleRate::DVD_QUALITY);
    assert!(rendered_frames.as_u64() > 0);
    assert!(!qualifications.is_empty());
    assert_eq!(wav_pubs.len(), 1);
    assert_eq!(wav_pubs[0].outcome, PublicationOutcome::Published);
    let disk_bytes = std::fs::read(&path).unwrap();
    assert_eq!(disk_bytes.len(), wav_bytes.get());
    assert_eq!(&disk_bytes[..4], b"RIFF");
    assert_eq!(&disk_bytes[8..12], b"WAVE");
    let actual_hash: [u8; 32] = Sha256::digest(&disk_bytes).into();
    assert_eq!(&actual_hash, wav_digest.as_bytes());

    // Collect revision-A pattern analysis job.
    let pat_done = wait_for_job_joined(&mut host, session, pat_sub.job_id);
    assert_eq!(pat_done.state, JobState::Succeeded, "{pat_done:?}");
    assert_eq!(pat_done.kind, JobKindSummary::PatternAnalysis);
    assert_eq!(pat_done.pinned_revision, rev_a);
    assert_eq!(pat_done.current_revision, rev_b);
    assert!(pat_done.stale);
    let pat_token = pat_done.token.expect("terminal result token");

    let ServiceResponse::JobResult(pat_report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult {
            job_id: pat_sub.job_id,
        },
        210,
    )
    .unwrap() else {
        panic!("expected JobResult for pattern analysis");
    };
    let Some(JobResultPayload::PatternAnalysis(rev_a_measure)) = pat_report.payload else {
        panic!("expected PatternAnalysis payload");
    };
    assert_eq!(rev_a_measure.revision, rev_a);
    assert_eq!(rev_a_measure.requested_frames.as_u64(), frames.get() as u64);
    assert!(rev_a_measure.rendered_frames.as_u64() > 0);
    assert!(
        rev_a_measure.level.peak_db[0].is_finite() && rev_a_measure.level.peak_db[1].is_finite()
    );

    // Render revision B and prove revision B audibly differs from revision A (`N8`).
    let ServiceResponse::JobSubmitted(pat_b_sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev_b.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
        },
        215,
    )
    .unwrap() else {
        panic!("expected JobSubmitted for revision B");
    };
    let pat_b_done = wait_for_job_joined(&mut host, session, pat_b_sub.job_id);
    assert_eq!(pat_b_done.state, JobState::Succeeded);
    assert!(!pat_b_done.stale);
    let pat_b_token = pat_b_done.token.unwrap();
    let ServiceResponse::JobResult(pat_b_report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult {
            job_id: pat_b_sub.job_id,
        },
        218,
    )
    .unwrap() else {
        panic!("expected JobResult for B");
    };
    let Some(JobResultPayload::PatternAnalysis(rev_b_measure)) = pat_b_report.payload else {
        panic!("expected PatternAnalysis payload for B");
    };
    assert_ne!(
        rev_b_measure.pcm_digest, rev_a_measure.pcm_digest,
        "revision B must render audibly different PCM than revision A"
    );

    // Undo revision B -> revision C (same musical content as A) and verify exact sample digest.
    let ServiceResponse::Edited(undo_c) = send_request(
        &mut host,
        session,
        ServiceRequest::Undo {
            expected: rev_b.expected(),
        },
        220,
    )
    .unwrap() else {
        panic!("expected Undo receipt");
    };
    let rev_c = undo_c.after;
    assert_ne!(rev_c, rev_a);
    assert_ne!(rev_c, rev_b);

    let ServiceResponse::JobSubmitted(pat_c_sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev_c.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
        },
        230,
    )
    .unwrap() else {
        panic!("expected JobSubmitted for revision C");
    };
    let pat_c_done = wait_for_job_joined(&mut host, session, pat_c_sub.job_id);
    assert_eq!(pat_c_done.state, JobState::Succeeded);
    assert_eq!(pat_c_done.pinned_revision, rev_c);
    assert!(!pat_c_done.stale);
    let pat_c_token = pat_c_done.token.expect("terminal token");

    let ServiceResponse::JobResult(pat_c_report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult {
            job_id: pat_c_sub.job_id,
        },
        240,
    )
    .unwrap() else {
        panic!("expected JobResult for C");
    };
    let Some(JobResultPayload::PatternAnalysis(rev_c_measure)) = pat_c_report.payload else {
        panic!("expected PatternAnalysis payload for C");
    };
    assert_eq!(
        rev_c_measure.pcm_digest, rev_a_measure.pcm_digest,
        "undo must reproduce exact PCM samples at fresh revision"
    );

    // Explicit ForgetJob releases records and rejects double-forget (`JOB-INV-016`, `JOB-INV-017`).
    for token in [wav_token, pat_token, pat_b_token, pat_c_token] {
        let ServiceResponse::JobForgotten { job_id } =
            send_request(&mut host, session, ServiceRequest::ForgetJob { token }, 300).unwrap()
        else {
            panic!("expected JobForgotten");
        };
        assert_eq!(job_id, token.job());
    }
    assert!(matches!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: wav_token },
            310,
        ),
        Err(ServiceError::Execution(_))
    ));
    let ServiceResponse::Jobs(list) =
        send_request(&mut host, session, ServiceRequest::ListJobs, 320).unwrap()
    else {
        panic!("expected ListJobs");
    };
    assert!(list.jobs.is_empty());
}

#[test]
fn async_pattern_svg_jobs_work_in_readonly_mode_and_match_sync_digest() {
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host =
        LocalServiceHost::try_new(service, jobs_enabled_limits(HeadlessCustodyMode::ReadOnly))
            .unwrap();
    let grants = ServiceGrants {
        routes: RouteGrants {
            render_offline: true,
            visualize: true,
            jobs: true,
            ..RouteGrants::NONE
        },
        effects: EffectGrants {
            render_svg: true,
            read_job_results: true,
            manage_jobs: true,
            ..EffectGrants::NONE
        },
    };
    let session = host.attach(grants).unwrap();
    let rev = host.owner().read().snapshot().revision();
    let frames = RenderFrameLimit::new(8_192).unwrap();

    // Baseline sync SVG digest for bit-exact parity.
    let ServiceResponse::PatternSvg(sync_svg) = send_request(
        &mut host,
        session,
        ServiceRequest::RenderPatternSvg {
            expected: rev.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
            view: PatternVizView::WaveformOverview,
        },
        1,
    )
    .unwrap() else {
        panic!("expected sync PatternSvg");
    };

    let views = [
        PatternVizView::WaveformOverview,
        PatternVizView::Spectrum,
        PatternVizView::LevelMeter,
        PatternVizView::Vectorscope,
        PatternVizView::Tuner,
    ];
    let mut submitted = Vec::new();
    for (idx, view) in views.into_iter().enumerate() {
        let ServiceResponse::JobSubmitted(receipt) = send_request(
            &mut host,
            session,
            ServiceRequest::SubmitPatternSvgJob {
                expected: rev.expected(),
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames,
                view,
            },
            10 + idx as u64,
        )
        .unwrap() else {
            panic!("expected JobSubmitted");
        };
        submitted.push((view, receipt.job_id));
    }

    for (idx, (view, job_id)) in submitted.into_iter().enumerate() {
        let done = wait_for_job_joined(&mut host, session, job_id);
        assert_eq!(done.state, JobState::Succeeded, "{view:?}: {done:?}");
        let token = done.token.expect("terminal token");
        let ServiceResponse::JobResult(svg_report) = send_request(
            &mut host,
            session,
            ServiceRequest::GetJobResult { job_id },
            100 + idx as u64,
        )
        .unwrap() else {
            panic!("expected JobResult for SVG");
        };
        let Some(JobResultPayload::PatternSvg(artifact)) = svg_report.payload else {
            panic!("expected PatternSvg payload");
        };
        assert_eq!(artifact.view, view);
        assert_eq!(artifact.sample_rate, DeviceSampleRate::DVD_QUALITY);
        assert_eq!(artifact.requested_frames.as_u64(), frames.get() as u64);
        assert_eq!(artifact.pcm_digest, sync_svg.pcm_digest);
        assert!(artifact.svg.starts_with("<svg"));
        assert!(artifact.svg.trim_end().ends_with("</svg>"));
        if view == PatternVizView::WaveformOverview {
            assert_eq!(artifact.svg, sync_svg.svg);
        }
        assert_eq!(
            send_request(
                &mut host,
                session,
                ServiceRequest::ForgetJob { token },
                200 + idx as u64,
            )
            .unwrap(),
            ServiceResponse::JobForgotten {
                job_id: token.job(),
            }
        );
    }
}

#[test]
fn deterministic_queued_cancellation_and_responsive_inspection() {
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            job_limits: Some(
                ServiceJobLimits::new(JobCount::new(4), JobCount::new(4), JobCount::new(1))
                    .unwrap(),
            ),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();

    // Deterministically admit a job without dispatching yet (`JOB-INV-007`), then cancel
    // through the service facade before any worker is ever spawned.
    let queued_id = {
        let (owner, jobs) = host.owner_and_jobs_mut();
        admit_pattern_analysis(
            jobs.expect("jobs enabled"),
            owner,
            rev.expected(),
            PatternAudioJobRequest {
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                max_frames: PatternJobFrameLimit::new(480_000).unwrap(),
            },
        )
        .unwrap()
    };

    // CancelJob polls, authorizes, and cancels BEFORE dispatching — guaranteed Queued -> Cancelled!
    let ServiceResponse::JobCancelled(cancel_queued) = send_request(
        &mut host,
        session,
        ServiceRequest::CancelJob { job_id: queued_id },
        1,
    )
    .unwrap() else {
        panic!("expected JobCancelled");
    };
    assert_eq!(cancel_queued.outcome, JobCancelOutcome::Requested);
    assert_eq!(cancel_queued.summary.kind, JobKindSummary::PatternAnalysis);
    assert_eq!(cancel_queued.summary.state, JobState::Cancelled);
    assert!(cancel_queued.summary.joined);
    assert!(cancel_queued.warning.is_none());

    // Repeating cancellation on a terminal job returns AlreadyTerminal (`JOB-INV-007`).
    let ServiceResponse::JobCancelled(cancel_repeat) = send_request(
        &mut host,
        session,
        ServiceRequest::CancelJob { job_id: queued_id },
        2,
    )
    .unwrap() else {
        panic!("expected JobCancelled repeat");
    };
    assert_eq!(cancel_repeat.outcome, JobCancelOutcome::AlreadyTerminal);

    // Submit a long background job and verify inspection stays responsive concurrently (`MCP-05`).
    let ServiceResponse::JobSubmitted(running_job) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames: RenderFrameLimit::new(480_000).unwrap(),
        },
        3,
    )
    .unwrap() else {
        panic!("expected JobSubmitted");
    };
    let ServiceResponse::ProjectOverview(overview) =
        send_request(&mut host, session, ServiceRequest::ProjectOverview, 4).unwrap()
    else {
        panic!("expected ProjectOverview");
    };
    assert_eq!(overview.revision, rev);
    let ServiceResponse::PatternAnalysis(sym) = send_request(
        &mut host,
        session,
        ServiceRequest::AnalyzePattern {
            expected: rev.expected(),
            pattern: pattern_id,
        },
        5,
    )
    .unwrap() else {
        panic!("expected PatternAnalysis");
    };
    assert_eq!(sym.revision, rev);

    let done = wait_for_job_joined(&mut host, session, running_job.job_id);
    assert_eq!(done.state, JobState::Succeeded);

    let t_q = cancel_queued.summary.token.unwrap();
    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: t_q },
            100
        )
        .unwrap(),
        ServiceResponse::JobForgotten { job_id: t_q.job() }
    );
    let t_r = done.token.unwrap();
    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: t_r },
            101
        )
        .unwrap(),
        ServiceResponse::JobForgotten { job_id: t_r.job() }
    );
}

#[test]
fn small_reply_budget_refuses_job_side_effects_before_execution() {
    // `MCP-INV-003` (B1): when max_reply_bytes is MIN_REPLY_BYTES (smaller than
    // worst_case_reply_bytes), Submit*Job and ForgetJob must refuse BEFORE executing any
    // side effect (no worker spawned, no WAV written, no record forgotten).
    let dir = TestTempDir::new("small-reply");
    let wav_path = dir.path().join("must_not_exist.wav");
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            max_reply_bytes: ReplyByteBudget::new(MIN_REPLY_BYTES).unwrap(),
            job_limits: Some(ServiceJobLimits::DEFAULT),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();

    assert!(matches!(
        send_request(
            &mut host,
            session,
            ServiceRequest::SubmitArrangementWavJob {
                expected: rev.expected(),
                destination: wav_path.clone(),
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                end: SongTick::new(480),
            },
            1,
        ),
        Err(ServiceError::ReplyTooLarge { .. })
    ));
    assert_eq!(host.reconcile_live_state().retained_jobs, 0);
    assert!(!wav_path.exists());

    // Also admit a job directly as operator, complete it, and verify ForgetJob under
    // MIN_REPLY_BYTES refuses BEFORE forgetting when receipt wouldn't fit (or succeeds if
    // size_of::<ServiceResponse>() <= MIN_REPLY_BYTES — check exact boundary).
    let op_job_id = {
        let (owner, jobs) = host.owner_and_jobs_mut();
        let jobs = jobs.unwrap();
        let id = admit_pattern_analysis(
            jobs,
            owner,
            rev.expected(),
            PatternAudioJobRequest {
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                max_frames: PatternJobFrameLimit::new(256).unwrap(),
            },
        )
        .unwrap();
        jobs.dispatch().unwrap();
        id
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let token = loop {
        host.poll_jobs().unwrap();
        let obs = host.jobs().unwrap().status(op_job_id).unwrap();
        if obs.joined {
            break obs.token.unwrap();
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    let forget_req = ServiceRequest::ForgetJob { token };
    let expected_too_large = forget_req.worst_case_reply_bytes() > MIN_REPLY_BYTES;
    let res = send_request(&mut host, session, forget_req, 10);
    if expected_too_large {
        assert!(matches!(res, Err(ServiceError::ReplyTooLarge { .. })));
        assert_eq!(
            host.reconcile_live_state().retained_jobs,
            1,
            "ForgetJob must NOT release custody when its receipt cannot fit"
        );
        host.jobs_mut().unwrap().forget(token).unwrap();
    } else {
        assert_eq!(
            res.unwrap(),
            ServiceResponse::JobForgotten { job_id: op_job_id }
        );
    }
}

#[test]
fn failed_wav_publication_preserves_existing_file_and_reports_truthful_custody_facts() {
    // `JOB-INV-009/010/012` (B2) & `JOB-INV-019` (B3): exporting to an already existing file
    // must fail cleanly without overwriting it, report `published_count == 0`,
    // `failed_or_unknown_publication_count == 1`, and include exact `JobPublicationSummary`
    // with `PublicationOutcome::Failed(_)` in `JobResultReport`.
    let dir = TestTempDir::new("existing-wav");
    // Use a long filename so any error message mentioning the path exercises truncation too.
    let long_name = format!("{}.wav", "a".repeat(200));
    let wav_path = dir.path().join(long_name);
    std::fs::write(&wav_path, b"EXISTING_USER_FILE").unwrap();

    let (service, _, _) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        jobs_enabled_limits(HeadlessCustodyMode::QualifiedMutable),
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();

    let ServiceResponse::JobSubmitted(sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev.expected(),
            destination: wav_path.clone(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        1,
    )
    .unwrap() else {
        panic!("expected JobSubmitted");
    };
    let done = wait_for_job_joined(&mut host, session, sub.job_id);
    assert_eq!(done.state, JobState::Failed);
    assert_eq!(
        done.published_count.get(),
        0,
        "failed publication must never be counted as published"
    );
    assert_eq!(done.failed_or_unknown_publication_count.get(), 1);
    assert_eq!(done.remaining_temporary_count.get(), 0);
    assert_eq!(std::fs::read(&wav_path).unwrap(), b"EXISTING_USER_FILE");

    let ServiceResponse::JobResult(report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult { job_id: sub.job_id },
        200,
    )
    .unwrap() else {
        panic!("expected JobResult");
    };
    assert!(report.payload.is_none());
    assert_eq!(report.publications.len(), 1);
    assert!(matches!(
        report.publications[0].outcome,
        PublicationOutcome::Failed(_)
    ));
    assert!(report.publications[0].prepared_digest.is_some());
    assert!(report.publications[0].prepared_bytes.is_some());
    assert!(!report.diagnostics.is_empty());
    for diag in &report.diagnostics {
        assert!(diag.message.len() <= MAX_ERROR_MESSAGE_BYTES);
    }
    if let Some(first) = &done.first_diagnostic {
        assert!(first.len() <= MAX_ERROR_MESSAGE_BYTES);
    }

    // Also explicitly verify truncation marker via a very long failing path (>256 bytes).
    let long_sub = dir
        .path()
        .join("x".repeat(180))
        .join("y".repeat(180))
        .join("z.wav");
    let err = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev.expected(),
            destination: long_sub,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        210,
    )
    .unwrap_err();
    let ServiceError::Execution(msg) = err else {
        panic!("expected Execution error for missing parent dir, got {err:?}");
    };
    assert!(msg.len() <= MAX_ERROR_MESSAGE_BYTES);
    if msg.len() == MAX_ERROR_MESSAGE_BYTES || msg.contains("truncated") {
        assert!(
            msg.ends_with(TRUNCATED_TEXT_SUFFIX),
            "truncated diagnostic must carry explicit truncation suffix: {msg}"
        );
    }

    let token = done.token.unwrap();
    assert_eq!(
        send_request(&mut host, session, ServiceRequest::ForgetJob { token }, 220).unwrap(),
        ServiceResponse::JobForgotten { job_id: sub.job_id }
    );
}

#[test]
fn grants_revocation_operator_isolation_custody_stale_revision_and_lease_refusals() {
    let dir = TestTempDir::new("leases-and-auth");
    let wav1 = dir.path().join("lease1.wav");
    let wav2 = dir.path().join("lease2.wav");
    let op_wav = dir.path().join("operator_export.wav");

    // 1. Default READ_ONLY_INSPECTION denies every job request (`MCP-INV-002`, `JOB-INV-021`).
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut ro_host =
        LocalServiceHost::try_new(service, jobs_enabled_limits(HeadlessCustodyMode::ReadOnly))
            .unwrap();
    let ro_session = ro_host.attach(ServiceGrants::READ_ONLY_INSPECTION).unwrap();
    let rev = ro_host.owner().read().snapshot().revision();
    assert!(matches!(
        send_request(&mut ro_host, ro_session, ServiceRequest::ListJobs, 1),
        Err(ServiceError::Denied(_))
    ));
    assert!(matches!(
        send_request(
            &mut ro_host,
            ro_session,
            ServiceRequest::SubmitPatternAnalysisJob {
                expected: rev.expected(),
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames: RenderFrameLimit::new(256).unwrap(),
            },
            2,
        ),
        Err(ServiceError::Denied(_))
    ));

    // 2. Domain-specific result & status authorization (`MCP-INV-002`, `JOB-INV-021` — B4):
    // Operator submits a WAV job; client WITH `routes.jobs + read_job_results + measure_audio`
    // (but WITHOUT `export_wav`) must NOT see it in ListJobs or access its status/result/cancel!
    let (service, _, _) = open_reference_service();
    let mut auth_host =
        LocalServiceHost::try_new(service, jobs_enabled_limits(HeadlessCustodyMode::ReadOnly))
            .unwrap();
    let rev = auth_host.owner().read().snapshot().revision();
    let op_wav_id = {
        let save = SavePath::try_from(std::path::absolute(&op_wav).unwrap()).unwrap();
        let (owner, jobs) = auth_host.owner_and_jobs_mut();
        let jobs = jobs.unwrap();
        let id = admit_wav(
            jobs,
            owner,
            rev.expected(),
            &save,
            DeviceSampleRate::DVD_QUALITY,
            SongTick::new(480),
        )
        .unwrap();
        jobs.dispatch().unwrap();
        id
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let op_wav_token = loop {
        auth_host.poll_jobs().unwrap();
        let obs = auth_host.jobs().unwrap().status(op_wav_id).unwrap();
        if obs.joined {
            break obs.token.unwrap();
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };

    let measure_only_grants = ServiceGrants {
        routes: RouteGrants {
            render_offline: true,
            jobs: true,
            ..RouteGrants::NONE
        },
        effects: EffectGrants {
            measure_audio: true,
            read_job_results: true,
            manage_jobs: true,
            ..EffectGrants::NONE
        },
    };
    let s_meas = auth_host.attach(measure_only_grants).unwrap();
    // Operator's WAV job is hidden from ListJobs and denied on GetJobStatus/GetJobResult/ForgetJob!
    let ServiceResponse::Jobs(visible) =
        send_request(&mut auth_host, s_meas, ServiceRequest::ListJobs, 1).unwrap()
    else {
        panic!("expected ListJobs");
    };
    assert!(visible.jobs.is_empty());
    assert!(matches!(
        send_request(
            &mut auth_host,
            s_meas,
            ServiceRequest::GetJobStatus { job_id: op_wav_id },
            2
        ),
        Err(ServiceError::Denied(_))
    ));
    assert!(matches!(
        send_request(
            &mut auth_host,
            s_meas,
            ServiceRequest::GetJobResult { job_id: op_wav_id },
            3
        ),
        Err(ServiceError::Denied(_))
    ));
    assert!(matches!(
        send_request(
            &mut auth_host,
            s_meas,
            ServiceRequest::ForgetJob {
                token: op_wav_token
            },
            4
        ),
        Err(ServiceError::Denied(_))
    ));

    // Client CAN submit an arrangement analysis job in ReadOnly custody, then revoking
    // `measure_audio` OR `read_job_results` blocks GetJobResult even with `routes.jobs`!
    let ServiceResponse::JobSubmitted(analysis_sub) = send_request(
        &mut auth_host,
        s_meas,
        ServiceRequest::SubmitArrangementAnalysisJob {
            expected: rev.expected(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        5,
    )
    .unwrap() else {
        panic!("expected arrangement analysis job admitted in ReadOnly custody");
    };
    let done = wait_for_job_joined(&mut auth_host, s_meas, analysis_sub.job_id);
    assert_eq!(done.state, JobState::Succeeded);

    // Revoke `read_job_results` while keeping `routes.jobs + measure_audio`: GetJobResult denied!
    auth_host
        .revoke_grants(ServiceGrants {
            routes: RouteGrants {
                jobs: true,
                ..RouteGrants::NONE
            },
            effects: EffectGrants {
                measure_audio: true,
                ..EffectGrants::NONE
            },
        })
        .unwrap();
    assert!(matches!(
        send_request(
            &mut auth_host,
            s_meas,
            ServiceRequest::GetJobResult {
                job_id: analysis_sub.job_id,
            },
            50,
        ),
        Err(ServiceError::Denied(_))
    ));
    // Revoke `measure_audio` too: now even GetJobStatus is denied!
    auth_host
        .revoke_grants(ServiceGrants {
            routes: RouteGrants {
                jobs: true,
                ..RouteGrants::NONE
            },
            effects: EffectGrants::NONE,
        })
        .unwrap();
    assert!(matches!(
        send_request(
            &mut auth_host,
            s_meas,
            ServiceRequest::GetJobStatus {
                job_id: analysis_sub.job_id,
            },
            51,
        ),
        Err(ServiceError::Denied(_))
    ));
    // Operator cleans up both retained jobs directly.
    auth_host
        .jobs_mut()
        .unwrap()
        .forget(done.token.unwrap())
        .unwrap();
    auth_host.jobs_mut().unwrap().forget(op_wav_token).unwrap();

    // 3. Stale revision, record exhaustion, and destination output lease refusal (`JOB-INV-002/003/005`).
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            job_limits: Some(
                ServiceJobLimits::new(JobCount::new(2), JobCount::new(2), JobCount::new(1))
                    .unwrap(),
            ),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev0 = host.owner().read().snapshot().revision();

    let ServiceResponse::Edited(ed) = send_request(
        &mut host,
        session,
        ServiceRequest::ExecuteEdit {
            expected: rev0.expected(),
            operation: note_op(pattern_id, 0, 64),
        },
        1,
    )
    .unwrap() else {
        panic!("expected Edited");
    };
    let rev1 = ed.after;

    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::SubmitPatternAnalysisJob {
                expected: rev0.expected(),
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames: RenderFrameLimit::new(256).unwrap(),
            },
            2,
        ),
        Err(ServiceError::StaleRevision {
            expected: rev0.expected(),
            actual: rev1,
        })
    );

    // Admit WAV export 1 -> while still retained (not forgotten), WAV export 2 is refused by
    // the global destination lease (`JOB-INV-005`, `JOB-INV-015`).
    let ServiceResponse::JobSubmitted(w1) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev1.expected(),
            destination: wav1,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        3,
    )
    .unwrap() else {
        panic!("expected w1 admitted");
    };
    let w1_done = wait_for_job_joined(&mut host, session, w1.job_id);
    assert_eq!(w1_done.state, JobState::Succeeded);

    assert!(matches!(
        send_request(
            &mut host,
            session,
            ServiceRequest::SubmitArrangementWavJob {
                expected: rev1.expected(),
                destination: wav2.clone(),
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                end: SongTick::new(480),
            },
            100,
        ),
        Err(ServiceError::Execution(_))
    ));

    // Fill second record slot; third job refuses on record limit.
    let ServiceResponse::JobSubmitted(a2) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev1.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames: RenderFrameLimit::new(256).unwrap(),
        },
        101,
    )
    .unwrap() else {
        panic!("expected second record slot admitted");
    };
    assert!(matches!(
        send_request(
            &mut host,
            session,
            ServiceRequest::SubmitPatternAnalysisJob {
                expected: rev1.expected(),
                pattern: pattern_id,
                instrument: instrument_id,
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                frames: RenderFrameLimit::new(256).unwrap(),
            },
            102,
        ),
        Err(ServiceError::Execution(_))
    ));

    // Forget w1 -> frees both destination lease and record slot -> w2 now succeeds!
    let w1_token = w1_done.token.unwrap();
    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: w1_token },
            103
        )
        .unwrap(),
        ServiceResponse::JobForgotten {
            job_id: w1_token.job()
        }
    );
    let ServiceResponse::JobSubmitted(w2) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev1.expected(),
            destination: wav2,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        104,
    )
    .unwrap() else {
        panic!("expected w2 admitted after forgetting w1");
    };
    let w2_done = wait_for_job_joined(&mut host, session, w2.job_id);
    let a2_done = wait_for_job_joined(&mut host, session, a2.job_id);
    assert_eq!(w2_done.state, JobState::Succeeded);
    assert_eq!(a2_done.state, JobState::Succeeded);
    let w2_token = w2_done.token.unwrap();
    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: w2_token },
            200
        )
        .unwrap(),
        ServiceResponse::JobForgotten {
            job_id: w2_token.job()
        }
    );
    let a2_token = a2_done.token.unwrap();
    assert_eq!(
        send_request(
            &mut host,
            session,
            ServiceRequest::ForgetJob { token: a2_token },
            201
        )
        .unwrap(),
        ServiceResponse::JobForgotten {
            job_id: a2_token.job()
        }
    );
}

#[test]
fn disconnect_preserves_jobs_accounts_uncertain_submission_and_nonblocking_close() {
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host =
        LocalServiceHost::try_new(service, jobs_enabled_limits(HeadlessCustodyMode::ReadOnly))
            .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();

    // Submit and dispatch, then disconnect BEFORE acknowledging the reply (`MCP-INV-004`, N5).
    let SubmitOutcome::Admitted { request_id } = host
        .submit(
            session,
            ServiceRequest::SubmitArrangementAnalysisJob {
                expected: rev.expected(),
                sample_rate: DeviceSampleRate::DVD_QUALITY,
                end: SongTick::new(960),
            },
        )
        .unwrap()
    else {
        panic!("expected direct admission");
    };
    assert_eq!(host.dispatch_next().unwrap(), Some(request_id));
    let job_id = {
        let peeked = host.peek_next_reply(session).unwrap().unwrap();
        let Ok(ServiceResponse::JobSubmitted(sub)) = &peeked.outcome else {
            panic!("expected JobSubmitted reply");
        };
        assert!(peeked.committed);
        sub.job_id
    };

    // Simulate sudden client transport loss BEFORE ack (`JOB-INV-015`, `MCP-INV-004`).
    host.observe_peer_hangup();
    assert!(!host.is_attached());
    let recon = host.reconcile_live_state();
    assert_eq!(recon.retained_jobs, 1);
    assert_eq!(recon.uncertain_commits, 1);

    // Operator polls until finished without any client session.
    let deadline = Instant::now() + Duration::from_secs(30);
    let obs = loop {
        host.poll_jobs().unwrap();
        let obs = host.jobs().unwrap().status(job_id).unwrap();
        if obs.joined {
            break obs;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(obs.state, JobState::Succeeded);

    // Nonblocking close via direct jobs_mut().close() keeps registry closing state in sync (N2)
    // and returns NotReady while retained custody exists (`JOB-INV-018`).
    let CloseResult::NotReady(retained) = host.jobs_mut().unwrap().close().unwrap() else {
        panic!("expected NotReady while completed job is still retained");
    };
    assert_eq!(retained.len(), 1);
    assert_eq!(retained[0].id, job_id);
    // poll_jobs() must remain non-failing after direct close (N2).
    host.poll_jobs().unwrap();

    // Admission after close refuses cleanly (`JOB-INV-018`).
    let (owner, jobs) = host.owner_and_jobs_mut();
    let admit_after_close = admit_pattern_analysis(
        jobs.unwrap(),
        owner,
        rev.expected(),
        PatternAudioJobRequest {
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            max_frames: PatternJobFrameLimit::new(256).unwrap(),
        },
    );
    assert!(admit_after_close.is_err());

    // Operator inspects retained payload directly, forgets it, then closes cleanly.
    let result = host.jobs().unwrap().result(job_id).unwrap();
    let payload = result
        .payload
        .as_ref()
        .expect("arrangement analysis payload");
    let NativeJobResult::Audio(audio) = payload.as_ref() else {
        panic!("expected Audio result");
    };
    let NativeJobOutput::Analysis { peak, rms } = audio.output else {
        panic!("expected Analysis output");
    };
    assert!(peak.as_f64() > 0.0);
    assert!(rms.as_f64() > 0.0);
    drop(result);

    host.jobs_mut().unwrap().forget(obs.token.unwrap()).unwrap();
    assert!(matches!(host.close_jobs().unwrap(), CloseResult::Ready));
    assert_eq!(host.reconcile_live_state().retained_jobs, 0);
}

#[test]
fn many_placement_passes_and_distinct_placements_stay_retrievable_within_16kib() {
    // `JOB-INV-012` & `MCP-INV-003` (B1): arrangements with hundreds of placement passes
    // (or >64 distinct placements) must deduplicate/cap inline qualifications with exact
    // totals so `GetJobResult` NEVER fails with `ReplyTooLarge`.
    let (service, pattern_id, _) = open_reference_service();
    let track_id = service.read().snapshot().document().data().tracks[0].id();
    let mut host = LocalServiceHost::try_new(
        service,
        jobs_enabled_limits(HeadlessCustodyMode::QualifiedMutable),
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();

    // Create a compact 12-tick empty pattern and place 75 non-overlapping 10-pass repeats
    // (total 750+ raw V1InertPlacementGain qualifications and 75+ distinct placements —
    // well over 16 KiB if un-deduplicated/uncapped — while keeping the reference song's
    // sounding placement intact at tick 0).
    let mut rev = host.owner().read().snapshot().revision();
    let short_pat_len = 12u64;
    let ServiceResponse::Edited(pat_ed) = send_request(
        &mut host,
        session,
        ServiceRequest::ExecuteEdit {
            expected: rev.expected(),
            operation: ProjectOperation::CreatePattern(PatternDraft {
                name: "PassStress".into(),
                description: String::new(),
                length: ClipLength::try_from(short_pat_len).unwrap(),
                note_graph: None,
                notes: Vec::new(),
            }),
        },
        1,
    )
    .unwrap() else {
        panic!("expected Created pattern");
    };
    rev = pat_ed.after;
    let stress_pattern_id = host
        .owner()
        .read()
        .snapshot()
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id != pattern_id)
        .expect("newly created stress pattern")
        .id;

    let (base_transpose, base_gain) = host
        .owner()
        .read()
        .snapshot()
        .document()
        .data()
        .placements
        .iter()
        .find_map(|p| match p {
            Placement::Pattern(pat) => Some((pat.transpose, pat.gain)),
            Placement::Automation(_) => None,
        })
        .expect("reference song has a pattern placement");
    let repeat_len = TickSpan::new(short_pat_len * 10);
    for (tick_ms, chunk_start) in (2u64..).zip((0..75usize).step_by(25)) {
        let mut ops = Vec::new();
        for idx in chunk_start..(chunk_start + 25).min(75) {
            ops.push(ProjectOperation::PlaceClip(PlaceClip {
                source: ClipSource::Pattern {
                    pattern: stress_pattern_id,
                    transpose: base_transpose,
                    gain: base_gain,
                },
                track: TrackTarget::Existing(track_id),
                start: SongTick::new(u64::try_from(idx).unwrap() * short_pat_len * 10),
                length_override: Some(repeat_len),
                loop_mode: LoopMode::Repeat,
                node_bindings: Vec::new(),
            }));
        }
        let ServiceResponse::Edited(ed) = send_request(
            &mut host,
            session,
            ServiceRequest::ExecuteBatch {
                expected: rev.expected(),
                operations: ops,
            },
            tick_ms,
        )
        .unwrap() else {
            panic!("expected Edited batch");
        };
        rev = ed.after;
    }

    let placement_count = host
        .owner()
        .read()
        .snapshot()
        .document()
        .data()
        .placements
        .iter()
        .filter(|p| matches!(p, Placement::Pattern(_)))
        .count();
    assert!(placement_count >= 75);

    let full_end =
        synth_native_render::owned_patch::jobs::arrangement_end(host.owner().read().snapshot())
            .unwrap();
    let ServiceResponse::JobSubmitted(sub) = send_request(
        &mut host,
        session,
        ServiceRequest::SubmitArrangementAnalysisJob {
            expected: rev.expected(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: full_end,
        },
        100,
    )
    .unwrap() else {
        panic!("expected JobSubmitted for large arrangement");
    };
    let done = wait_for_job_joined(&mut host, session, sub.job_id);
    assert_eq!(done.state, JobState::Succeeded, "{done:?}");
    assert_eq!(done.kind, JobKindSummary::ArrangementAnalysis);

    let ServiceResponse::JobResult(report) = send_request(
        &mut host,
        session,
        ServiceRequest::GetJobResult { job_id: sub.job_id },
        200,
    )
    .unwrap() else {
        panic!("expected retrievable JobResult within 16 KiB");
    };
    let Some(JobResultPayload::ArrangementAnalysis {
        qualifications,
        total_qualifications,
        qualifications_truncated,
        peak,
        rms,
        ..
    }) = report.payload
    else {
        panic!("expected ArrangementAnalysis payload");
    };
    assert!(total_qualifications.get() >= 700);
    assert_eq!(qualifications.len(), MAX_SERVICE_JOB_QUALIFICATIONS);
    assert!(qualifications_truncated);
    assert!(peak.as_f64() > 0.0);
    assert!(rms.as_f64() > 0.0);

    let token = done.token.unwrap();
    assert_eq!(
        send_request(&mut host, session, ServiceRequest::ForgetJob { token }, 210).unwrap(),
        ServiceResponse::JobForgotten { job_id: sub.job_id }
    );
}

#[test]
fn moderate_reply_budget_refuses_jobs_whose_terminal_result_would_exceed_budget() {
    // `MCP-INV-003` & `JOB-INV-012` (B1): with a 2 KiB reply budget, a submission receipt
    // (~700 bytes) WOULD fit, yet every job family whose worst-case `GetJobResult` reply
    // exceeds 2 KiB MUST be refused BEFORE admission (zero workers, zero retained jobs).
    let dir = TestTempDir::new("moderate-reply");
    let wav_path = dir.path().join("must_not_admit.wav");
    let (service, pattern_id, instrument_id) = open_reference_service();
    let mut host = LocalServiceHost::try_new(
        service,
        HostDeliveryLimits {
            custody: HeadlessCustodyMode::QualifiedMutable,
            max_reply_bytes: ReplyByteBudget::new(2_048).unwrap(),
            job_limits: Some(ServiceJobLimits::DEFAULT),
            ..HostDeliveryLimits::default()
        },
    )
    .unwrap();
    let session = host.attach(full_job_grants()).unwrap();
    let rev = host.owner().read().snapshot().revision();
    let frames = RenderFrameLimit::new(256).unwrap();

    let requests = [
        ServiceRequest::SubmitPatternAnalysisJob {
            expected: rev.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
        },
        ServiceRequest::SubmitPatternSvgJob {
            expected: rev.expected(),
            pattern: pattern_id,
            instrument: instrument_id,
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            frames,
            view: PatternVizView::WaveformOverview,
        },
        ServiceRequest::SubmitArrangementAnalysisJob {
            expected: rev.expected(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
        ServiceRequest::SubmitArrangementWavJob {
            expected: rev.expected(),
            destination: wav_path.clone(),
            sample_rate: DeviceSampleRate::DVD_QUALITY,
            end: SongTick::new(480),
        },
    ];
    for (idx, req) in requests.into_iter().enumerate() {
        // Also prove every job family's worst-case terminal result fits inside the default 16 KiB!
        assert!(
            req.worst_case_result_reply_bytes() <= MAX_REPLY_BYTES,
            "default 16 KiB reply budget must accommodate worst-case job result: {} bytes",
            req.worst_case_result_reply_bytes()
        );
        assert!(matches!(
            send_request(&mut host, session, req, 1 + idx as u64),
            Err(ServiceError::ReplyTooLarge { .. })
        ));
    }
    assert_eq!(host.reconcile_live_state().retained_jobs, 0);
    assert!(!wav_path.exists());
}

#[test]
fn bound_diagnostic_text_unconditionally_marks_truncation_for_ascii_and_utf8() {
    // `JOB-INV-019` (B3, NB5): unconditional witness that truncated diagnostics ALWAYS end
    // with explicit truncation indication and never exceed MAX_ERROR_MESSAGE_BYTES.
    let short = "short diagnostic";
    assert_eq!(bound_diagnostic_text(short), short);

    let ascii_long = "x".repeat(400);
    let ascii_bounded = bound_diagnostic_text(&ascii_long);
    assert!(ascii_bounded.len() <= MAX_ERROR_MESSAGE_BYTES);
    assert!(ascii_bounded.ends_with(TRUNCATED_TEXT_SUFFIX));

    // Multi-byte UTF-8 boundary check: 200 × 2-byte 'é' = 400 bytes.
    let utf8_long = "é".repeat(200);
    let utf8_bounded = bound_diagnostic_text(&utf8_long);
    assert!(utf8_bounded.len() <= MAX_ERROR_MESSAGE_BYTES);
    assert!(utf8_bounded.ends_with(TRUNCATED_TEXT_SUFFIX));
}
