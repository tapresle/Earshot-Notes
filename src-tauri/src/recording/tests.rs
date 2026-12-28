use super::*;
use crate::audio::resample::To16k;
use crate::chunker::Sensitivity;
use crate::recording::levels::LevelSink;
use crate::recordings::{KeptAudio, Recordings};
use crate::store::settings::{KEEP_AUDIO, sensitivity_key};
use crate::transcribe::worker::testing::Queue;
use crate::transcribe::worker::{Engine, Job, Request, TranscriptionWorker};
use std::ffi::CString;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

struct FakeCapture;
impl Capture for FakeCapture {}

const RATE: u32 = 48_000;
const PITCH_HZ: f32 = 440.0;

fn tone_at(rate: u32, ms: u32) -> Vec<f32> {
    let period = rate as usize / 4;
    let gap = rate as usize * 40 / 1000;
    (0..(rate * ms / 1000) as usize)
        .map(|i| {
            if i % period >= period - gap {
                0.0
            } else {
                0.3 * (i as f32 * PITCH_HZ * std::f32::consts::TAU / rate as f32).sin()
            }
        })
        .collect()
}

fn tone(ms: u32) -> Vec<f32> {
    tone_at(RATE, ms)
}

fn silence_at(rate: u32, ms: u32) -> Vec<f32> {
    vec![0.0; (rate * ms / 1000) as usize]
}

fn silence(ms: u32) -> Vec<f32> {
    silence_at(RATE, ms)
}

fn stereo_buffers_at(rate: u32, mono: &[f32]) -> Vec<Buffer> {
    mono.chunks(rate as usize / 100)
        .map(|chunk| Buffer {
            samples: chunk.iter().flat_map(|&s| [s, s]).collect(),
            sample_rate: rate,
        })
        .collect()
}

fn stereo_buffers(mono: &[f32]) -> Vec<Buffer> {
    stereo_buffers_at(RATE, mono)
}

fn pitch_hz(job: &Job, offset_ms: i64, from_ms: i64) -> f32 {
    let start = ((offset_ms + from_ms - job.start_ms) * 16) as usize;
    let window = &job.samples[start..start + 1600];
    let crossings = window
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    crossings as f32 * 10.0 / 2.0
}

fn fake_capture(buffers: Vec<Buffer>) -> CaptureStarter {
    Box::new(move |tx, _on_error| {
        thread::spawn(move || {
            for buffer in buffers {
                if tx.send(buffer).is_err() {
                    break;
                }
            }
        });
        Ok((
            Box::new(FakeCapture),
            CaptureFormat {
                sample_rate: RATE,
                channels: 2,
            },
        ))
    })
}

fn failing_capture(error: fn() -> CaptureError) -> CaptureStarter {
    Box::new(move |_tx, _on_error| Err(error()))
}

fn mic_only(starter: CaptureStarter) -> Vec<(Source, CaptureStarter)> {
    vec![(Source::Me, starter)]
}

fn no_recordings() -> Recordings {
    Recordings::new(std::path::PathBuf::from("/nonexistent/earshot-recordings"))
}

fn ignore_issues() -> IssueSink {
    Arc::new(|_, _| {})
}

fn run_buffers(source: Source, rate: u32, buffers: Vec<Buffer>) -> Vec<Job> {
    run_buffers_at(source, Sensitivity::Normal, rate, buffers)
}

fn run_buffers_at(
    source: Source,
    sensitivity: Sensitivity,
    rate: u32,
    buffers: Vec<Buffer>,
) -> Vec<Job> {
    run_requests(source, sensitivity, rate, buffers, true)
        .into_iter()
        .filter_map(|request| match request {
            Request::Segment(job) => Some(job),
            _ => None,
        })
        .collect()
}

fn run_requests(
    source: Source,
    sensitivity: Sensitivity,
    rate: u32,
    buffers: Vec<Buffer>,
    finish_previews: bool,
) -> Vec<Request> {
    let (tx, rx) = sync_channel(buffers.len().max(1));
    for buffer in buffers {
        tx.send(buffer).unwrap();
    }
    drop(tx);
    let mut requests = Vec::new();

    run_pipeline(
        rx,
        CaptureFormat {
            sample_rate: rate,
            channels: 2,
        },
        To16k::new(rate).unwrap(),
        Pipeline::new(source, 7, 60_000, sensitivity),
        None,
        |request| {
            if let Request::Preview { pending, .. } = &request
                && finish_previews
            {
                pending.store(false, Ordering::Release);
            }
            requests.push(request);
        },
    );
    requests
}

fn pipeline_jobs(source: Source, audio: &[f32]) -> Vec<Job> {
    run_buffers(source, RATE, stereo_buffers(audio))
}

#[test]
fn passes_the_vocabulary_keywords_to_every_job_and_preview() {
    let audio = [
        silence(1000),
        tone(1500),
        silence(1000),
        tone(1500),
        silence(1000),
    ]
    .concat();
    let buffers = stereo_buffers(&audio);
    let (tx, rx) = sync_channel(buffers.len());
    for buffer in buffers {
        tx.send(buffer).unwrap();
    }
    drop(tx);
    let keywords = Arc::new(CString::new("Bluefin Ledger\nCorvina").unwrap());
    let mut jobs = Vec::new();

    run_pipeline(
        rx,
        CaptureFormat {
            sample_rate: RATE,
            channels: 2,
        },
        To16k::new(RATE).unwrap(),
        Pipeline::new(Source::Them, 7, 0, Sensitivity::Normal)
            .with_keywords(Some(keywords.clone())),
        None,
        |request| match request {
            Request::Segment(job) | Request::Preview { job, .. } => jobs.push(job),
            Request::ClearPreview { .. } => {}
        },
    );

    assert!(!jobs.is_empty());
    assert!(
        jobs.iter()
            .all(|job| job.keywords.as_ref() == Some(&keywords))
    );
}

fn describe_requests(audio: &[f32], finish_previews: bool) -> Vec<String> {
    let buffers = stereo_buffers(audio);
    run_requests(
        Source::Me,
        Sensitivity::Normal,
        RATE,
        buffers,
        finish_previews,
    )
    .into_iter()
    .map(|request| match request {
        Request::Segment(job) => format!("segment {}", job.start_ms),
        Request::Preview { job, .. } => {
            format!("preview {} {}", job.start_ms, job.samples.len() / 16)
        }
        Request::ClearPreview { start_ms, .. } => format!("clear {start_ms}"),
    })
    .collect()
}

#[test]
fn previews_an_open_segment_each_second_then_clears_it() {
    let audio = [silence(1000), tone(3500), silence(2500)].concat();

    let requests = describe_requests(&audio, true);

    let (last, previews) = requests.split_last().unwrap();
    let (segment, previews) = previews.split_last().unwrap();
    assert_eq!(segment, "segment 60800", "{requests:?}");
    assert_eq!(last, "clear 60800", "{requests:?}");
    assert!(previews.len() >= 3, "{requests:?}");
    let lengths: Vec<usize> = previews
        .iter()
        .map(|p| {
            let mut words = p.split(' ');
            assert_eq!(words.nth(1), Some("60800"), "{requests:?}");
            words.next().unwrap().parse().unwrap()
        })
        .collect();
    assert!(lengths.windows(2).all(|w| w[0] < w[1]), "{requests:?}");
    assert!((1000..=1400).contains(&lengths[0]), "{requests:?}");
}

#[test]
fn sends_no_previews_in_silence_or_a_click() {
    let audio = [silence(3000), tone(60), silence(3000)].concat();

    assert!(describe_requests(&audio, true).is_empty());
}

#[test]
fn sends_one_preview_at_a_time() {
    let audio = [silence(1000), tone(5000), silence(2500)].concat();

    let previews = describe_requests(&audio, false)
        .into_iter()
        .filter(|r| r.starts_with("preview"))
        .count();

    assert_eq!(previews, 1);
}

#[test]
fn clears_the_preview_when_the_capture_ends_mid_speech() {
    let audio = [silence(1000), tone(2500)].concat();

    let requests = describe_requests(&audio, true);

    let tail: Vec<&str> = requests
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, ["segment 60800", "clear 60800"], "{requests:?}");
}

#[test]
fn turns_device_audio_into_timed_jobs() {
    let audio = [silence(1000), tone(1500), silence(1000)].concat();

    let jobs = pipeline_jobs(Source::Me, &audio);

    assert_eq!(jobs.len(), 1);
    let job = &jobs[0];
    assert_eq!((job.meeting_id, job.source), (7, Source::Me));
    assert!(
        (60_780..=60_800).contains(&job.start_ms),
        "{}",
        job.start_ms
    );
    assert_eq!(job.samples.len() as i64, (job.end_ms - job.start_ms) * 16);
    assert!(job.speech.ms > 1000, "{:?}", job.speech);
    assert!(job.speech.margin > 1.0, "{:?}", job.speech);
}

#[test]
fn resamples_audio_at_the_rate_it_was_captured_at() {
    let rate = 24_000;
    let audio = [
        silence_at(rate, 1000),
        tone_at(rate, 1500),
        silence_at(rate, 1000),
    ]
    .concat();

    let jobs = run_buffers(Source::Them, rate, stereo_buffers_at(rate, &audio));

    assert_eq!(jobs.len(), 1);
    let job = &jobs[0];
    assert!(
        (60_780..=60_800).contains(&job.start_ms),
        "{}",
        job.start_ms
    );
    let pitch = pitch_hz(job, 60_000, 1050);
    assert!((pitch - PITCH_HZ).abs() <= 10.0, "{pitch}");
}

#[test]
fn keeps_timing_and_pitch_when_the_capture_rate_changes() {
    let low = 24_000;
    let before = stereo_buffers(&[silence(1000), tone(1500), silence(1500)].concat());
    let after = stereo_buffers_at(
        low,
        &[
            silence_at(low, 1500),
            tone_at(low, 1500),
            silence_at(low, 1000),
        ]
        .concat(),
    );

    let jobs = run_buffers(Source::Them, RATE, [before, after].concat());

    assert_eq!(
        jobs.len(),
        2,
        "{:?}",
        jobs.iter().map(|j| j.start_ms).collect::<Vec<_>>()
    );
    assert!(
        (60_780..=60_800).contains(&jobs[0].start_ms),
        "{}",
        jobs[0].start_ms
    );
    assert_eq!(jobs[1].start_ms - jobs[0].start_ms, 4500);
    for (job, speech_ms) in jobs.iter().zip([1000, 5500]) {
        assert_eq!(job.samples.len() as i64, (job.end_ms - job.start_ms) * 16);
        let pitch = pitch_hz(job, 60_000, speech_ms + 50);
        assert!(
            (pitch - PITCH_HZ).abs() <= 10.0,
            "{pitch} at {speech_ms} ms"
        );
    }
}

#[test]
fn hears_quieter_speech_from_system_audio_than_from_the_microphone() {
    let audio: Vec<f32> = [silence(1000), tone(1500), silence(1000)]
        .concat()
        .iter()
        .map(|s| s * 0.025)
        .collect();

    assert_eq!(pipeline_jobs(Source::Them, &audio).len(), 1);
    assert!(pipeline_jobs(Source::Me, &audio).is_empty());
}

fn speech_at_rms(rms: f32) -> Vec<f32> {
    let scale = rms / (0.3 / std::f32::consts::SQRT_2);
    [silence(1000), tone(1500), silence(1000)]
        .concat()
        .iter()
        .map(|s| s * scale)
        .collect()
}

fn jobs_at(source: Source, sensitivity: Sensitivity, audio: &[f32]) -> usize {
    run_buffers_at(source, sensitivity, RATE, stereo_buffers(audio)).len()
}

#[test]
fn high_sensitivity_hears_quieter_microphone_speech() {
    let audio = speech_at_rms(0.008);
    assert_eq!(jobs_at(Source::Me, Sensitivity::High, &audio), 1);
    assert_eq!(jobs_at(Source::Me, Sensitivity::Normal, &audio), 0);
}

#[test]
fn high_sensitivity_hears_quieter_system_audio() {
    let audio = speech_at_rms(0.0025);
    assert_eq!(jobs_at(Source::Them, Sensitivity::High, &audio), 1);
    assert_eq!(jobs_at(Source::Them, Sensitivity::Normal, &audio), 0);
}

#[test]
fn low_sensitivity_ignores_quiet_microphone_audio() {
    let audio = speech_at_rms(0.012);
    assert_eq!(jobs_at(Source::Me, Sensitivity::Low, &audio), 0);
    assert_eq!(jobs_at(Source::Me, Sensitivity::Normal, &audio), 1);
}

fn worker_unavailable() -> Result<(&'static TranscriptionWorker, Engine), &'static str> {
    Err("no model")
}

fn worker() -> (TranscriptionWorker, Queue) {
    TranscriptionWorker::from_queue()
}

fn started_at(store: &Store, id: i64) -> Option<i64> {
    store.get_meeting(id).unwrap().meeting.started_at
}

#[test]
fn refuses_to_start_without_transcription() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();

    let result = start_recording(
        &store,
        &recorder,
        worker_unavailable(),
        meeting.id,
        mic_only(fake_capture(vec![])),
        ignore_issues(),
        &no_recordings(),
    );

    assert!(matches!(
        result,
        Err(RecordingError::TranscriptionUnavailable(_))
    ));
    assert_eq!(started_at(&store, meeting.id), None);
}

#[test]
fn records_flushes_the_last_segment_on_stop_and_marks_the_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let buffers = stereo_buffers(&[silence(500), tone(1000)].concat());

    let report = start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        mic_only(fake_capture(buffers)),
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();
    assert!(report.unavailable.is_empty());
    assert_eq!(recorder.active_meeting(), Some(meeting.id));
    assert!(started_at(&store, meeting.id).is_some());

    assert_eq!(stop_recording(&store, &recorder).unwrap(), Some(meeting.id));

    let job = jobs.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(job.meeting_id, meeting.id);
    assert_eq!(recorder.active_meeting(), None);
    assert!(
        store
            .get_meeting(meeting.id)
            .unwrap()
            .meeting
            .ended_at
            .is_some()
    );
}

#[test]
fn transcribes_the_recording_with_its_engine() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let buffers = stereo_buffers(&[silence(500), tone(1000)].concat());
    let whisper = Engine::Whisper(Arc::new(std::path::PathBuf::from("models/ggml-model.bin")));

    start_recording(
        &store,
        &recorder,
        Ok((&worker, whisper.clone())),
        meeting.id,
        mic_only(fake_capture(buffers)),
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();
    stop_recording(&store, &recorder).unwrap();

    assert_eq!(
        jobs.preload(Duration::from_secs(5)).map(Engine::Whisper),
        Some(whisper.clone())
    );
    let job = jobs.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(job.engine, whisper);
}

#[test]
fn the_next_recording_uses_the_stored_sensitivity() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Quiet").unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let record = |audio: &[f32]| {
        start_recording(
            &store,
            &recorder,
            Ok((&worker, Engine::Whistle)),
            meeting.id,
            mic_only(fake_capture(stereo_buffers(audio))),
            ignore_issues(),
            &no_recordings(),
        )
        .unwrap();
        stop_recording(&store, &recorder).unwrap();
    };
    let quiet = speech_at_rms(0.008);

    record(&quiet);
    assert!(jobs.recv_timeout(Duration::from_millis(500)).is_err());

    store
        .set_setting(
            sensitivity_key(Source::Me),
            Some(Sensitivity::High.as_setting()),
        )
        .unwrap();
    record(&quiet);
    assert_eq!(
        jobs.recv_timeout(Duration::from_secs(5)).unwrap().source,
        Source::Me
    );
}

#[test]
fn transcribes_both_speakers_from_separate_streams() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Call").unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let me = stereo_buffers(&[silence(500), tone(1000), silence(1000)].concat());
    let them = stereo_buffers(&[silence(2000), tone(1000), silence(1000)].concat());

    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![
            (Source::Me, fake_capture(me)),
            (Source::Them, fake_capture(them)),
        ],
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();
    stop_recording(&store, &recorder).unwrap();

    let mut received: Vec<(Source, i64)> =
        jobs.try_iter().map(|j| (j.source, j.start_ms)).collect();
    received.sort_by_key(|(_, start)| *start);
    assert_eq!(received.len(), 2, "{received:?}");
    assert_eq!(received[0].0, Source::Me);
    assert_eq!(received[1].0, Source::Them);
    assert!((1780..=1800).contains(&received[1].1), "{received:?}");
}

#[test]
fn keeps_recording_when_one_source_fails() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Call").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();

    let report = start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![
            (Source::Me, fake_capture(vec![])),
            (
                Source::Them,
                failing_capture(|| CaptureError::SystemAudio("tap failed".into())),
            ),
        ],
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();

    assert_eq!(
        report.unavailable,
        vec![SourceProblem {
            source: Source::Them,
            message: "system audio couldn't start: tap failed".into(),
        }]
    );
    assert_eq!(recorder.active_meeting(), Some(meeting.id));
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn fails_and_leaves_the_meeting_unchanged_when_no_source_starts() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();

    let result = start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![
            (
                Source::Me,
                failing_capture(|| CaptureError::MicPermissionDenied),
            ),
            (
                Source::Them,
                failing_capture(|| CaptureError::SystemAudio("tap failed".into())),
            ),
        ],
        ignore_issues(),
        &no_recordings(),
    );

    let Err(error @ RecordingError::NoAudio(_)) = result else {
        panic!("expected NoAudio, got {result:?}");
    };
    let message = error.to_string();
    assert!(
        message.contains("Privacy & Security > Microphone"),
        "{message}"
    );
    assert!(message.contains("tap failed"), "{message}");
    assert_eq!(recorder.active_meeting(), None);
    assert_eq!(started_at(&store, meeting.id), None);
}

#[test]
fn reports_problems_during_recording_with_their_source() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Call").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();
    let (issues_tx, issues) = mpsc::channel();
    let issues_tx = Mutex::new(issues_tx);
    let on_issue: IssueSink = Arc::new(move |meeting_id, problem| {
        issues_tx
            .lock()
            .unwrap()
            .send((meeting_id, problem))
            .unwrap();
    });
    let unplugged: CaptureStarter = Box::new(|_tx, on_error| {
        on_error("the microphone stopped: device unplugged".into());
        Ok((
            Box::new(FakeCapture) as Box<dyn Capture>,
            CaptureFormat {
                sample_rate: RATE,
                channels: 1,
            },
        ))
    });

    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        mic_only(unplugged),
        on_issue,
        &no_recordings(),
    )
    .unwrap();

    let (meeting_id, problem) = issues.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(meeting_id, meeting.id);
    assert_eq!(problem.source, Source::Me);
    assert_eq!(problem.message, "the microphone stopped: device unplugged");
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn allows_only_one_recording_at_a_time() {
    let store = Store::open_in_memory().unwrap();
    let first = store.create_meeting("First").unwrap();
    let second = store.create_meeting("Second").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();
    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        first.id,
        mic_only(fake_capture(vec![])),
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();

    let result = start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        second.id,
        mic_only(fake_capture(vec![])),
        ignore_issues(),
        &no_recordings(),
    );

    assert!(matches!(result, Err(RecordingError::AlreadyRecording(id)) if id == first.id));
    assert_eq!(started_at(&store, second.id), None);
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn stopping_with_nothing_active_is_a_no_op() {
    let store = Store::open_in_memory().unwrap();

    assert_eq!(stop_recording(&store, &Recorder::default()).unwrap(), None);
}

#[test]
fn stops_a_meeting_s_recording_only_while_it_is_the_active_one() {
    let store = Store::open_in_memory().unwrap();
    let call = store.create_meeting("Call").unwrap();
    let other = store.create_meeting("Other").unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();
    let record = |meeting_id| {
        start_recording(
            &store,
            &recorder,
            Ok((&worker, Engine::Whistle)),
            meeting_id,
            mic_only(fake_capture(vec![])),
            ignore_issues(),
            &no_recordings(),
        )
        .unwrap();
    };

    record(other.id);
    assert_eq!(stop_recording_of(&store, &recorder, call.id).unwrap(), None);
    assert_eq!(recorder.active_meeting(), Some(other.id));
    stop_recording(&store, &recorder).unwrap();

    record(call.id);
    assert_eq!(
        stop_recording_of(&store, &recorder, call.id).unwrap(),
        Some(call.id)
    );
    assert_eq!(recorder.active_meeting(), None);
    assert_eq!(stop_recording_of(&store, &recorder, call.id).unwrap(), None);
}

const KEPT_TOLERANCE: usize = 40 * 16;

fn read_wav(path: &std::path::Path) -> (hound::WavSpec, Vec<i16>) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let samples = reader.samples::<i16>().map(Result::unwrap).collect();
    (reader.spec(), samples)
}

fn record_both(store: &Store, recordings: &Recordings, meeting_id: i64, me: &[f32], them: &[f32]) {
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();
    start_recording(
        store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting_id,
        vec![
            (Source::Me, fake_capture(stereo_buffers(me))),
            (Source::Them, fake_capture(stereo_buffers(them))),
        ],
        ignore_issues(),
        recordings,
    )
    .unwrap();
    stop_recording(store, &recorder).unwrap();
}

#[test]
fn keeps_each_source_s_audio_including_silence_when_the_setting_is_on() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Kept").unwrap();
    store.set_switch(KEEP_AUDIO, true).unwrap();
    let quiet = silence(2000);

    record_both(&store, &recordings, meeting.id, &quiet, &tone(1000));

    for (source, ms) in [(Source::Me, 2000), (Source::Them, 1000)] {
        let (spec, samples) = read_wav(&recordings.file_path(meeting.id, 0, source));
        assert_eq!((spec.channels, spec.sample_rate), (1, 16_000));
        let expected = ms * 16;
        assert!(
            samples.len().abs_diff(expected) <= KEPT_TOLERANCE,
            "{source:?}: {} samples, expected about {expected}",
            samples.len()
        );
        if source == Source::Me {
            assert!(samples.iter().all(|&s| s == 0));
        }
    }
}

#[test]
fn keeps_no_audio_when_the_setting_is_off_or_missing() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Not kept").unwrap();

    record_both(&store, &recordings, meeting.id, &tone(500), &tone(500));
    store.set_setting(KEEP_AUDIO, Some("off")).unwrap();
    record_both(&store, &recordings, meeting.id, &tone(500), &tone(500));

    assert!(!recordings.root().exists());
}

#[test]
fn a_second_recording_keeps_a_new_pair_named_by_its_offset() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Twice").unwrap();
    store.set_switch(KEEP_AUDIO, true).unwrap();

    record_both(&store, &recordings, meeting.id, &tone(500), &tone(500));
    store.move_recording_start_back(meeting.id, 5_000);
    record_both(&store, &recordings, meeting.id, &tone(300), &tone(300));

    let mut files: Vec<String> = std::fs::read_dir(recordings.root().join(meeting.id.to_string()))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files.len(), 4, "{files:?}");
    assert_eq!(&files[..2], ["0-me.wav", "0-them.wav"]);
    let offset = files[2].strip_suffix("-me.wav").unwrap();
    assert!(offset.parse::<i64>().unwrap() > 0, "{files:?}");
    assert_eq!(files[3], format!("{offset}-them.wav"));
    let (_, first) = read_wav(&recordings.file_path(meeting.id, 0, Source::Me));
    assert!(first.len().abs_diff(500 * 16) <= KEPT_TOLERANCE);
}

#[test]
fn a_blocked_writer_never_delays_transcription_jobs() {
    let (writer, release, written) = crate::recordings::testing::blocked_writer();
    let kept = KeptAudio::spawn(writer).unwrap();
    let audio: Vec<f32> = (0..5)
        .flat_map(|_| [tone(1000), silence(2500)].concat())
        .collect();
    let buffers = stereo_buffers(&audio);
    let buffer_count = buffers.len();
    let (frames_tx, frames) = sync_channel(buffer_count);
    for buffer in buffers {
        frames_tx.send(buffer).unwrap();
    }
    drop(frames_tx);
    let (jobs_tx, jobs) = mpsc::channel();

    let pipeline = thread::spawn(move || {
        run_pipeline(
            frames,
            CaptureFormat {
                sample_rate: RATE,
                channels: 2,
            },
            To16k::new(RATE).unwrap(),
            Pipeline::new(Source::Me, 1, 0, Sensitivity::Normal),
            Some(kept),
            |request| {
                if let Request::Segment(job) = request {
                    jobs_tx.send(job).unwrap();
                }
            },
        )
    });

    for _ in 0..5 {
        jobs.recv_timeout(Duration::from_secs(5)).unwrap();
    }
    assert!(written.lock().unwrap().is_empty());
    release.send(()).unwrap();
    pipeline.join().unwrap();
    let written = written.lock().unwrap().len();
    assert!(written.abs_diff(17_500 * 16) <= KEPT_TOLERANCE, "{written}");
}

fn run_levels(source: Source, audio: &[f32]) -> Vec<(Source, f32)> {
    let buffers = stereo_buffers(audio);
    let (tx, rx) = sync_channel(buffers.len());
    for buffer in buffers {
        tx.send(buffer).unwrap();
    }
    drop(tx);
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let heard = heard.clone();
        LevelSink(Arc::new(move |source, rms| {
            heard.lock().unwrap().push((source, rms))
        }))
    };

    run_pipeline(
        rx,
        CaptureFormat {
            sample_rate: RATE,
            channels: 2,
        },
        To16k::new(RATE).unwrap(),
        Pipeline::new(source, 7, 0, Sensitivity::Normal).with_levels(Some(sink)),
        None,
        |_| {},
    );
    Arc::try_unwrap(heard).unwrap().into_inner().unwrap()
}

#[test]
fn sends_the_loudness_of_each_source_five_times_a_second() {
    let levels = run_levels(Source::Them, &tone(1000));

    assert!((4..=5).contains(&levels.len()), "{}", levels.len());
    assert!(levels.iter().all(|(source, _)| *source == Source::Them));
    let loud = levels.iter().filter(|(_, rms)| *rms > 0.1).count();
    assert!(loud >= 3, "{loud} loud levels");
}

#[test]
fn sends_silence_as_a_level_near_zero() {
    let levels = run_levels(Source::Me, &silence(500));

    assert!(!levels.is_empty());
    assert!(levels.iter().all(|(_, rms)| *rms < 0.001));
}

#[test]
fn a_recorder_with_a_level_sink_sends_levels_while_it_records() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let recorder = Recorder::with_levels({
        let heard = heard.clone();
        LevelSink(Arc::new(move |source, rms| {
            heard.lock().unwrap().push((source, rms))
        }))
    });
    let (worker, _jobs) = worker();

    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        mic_only(fake_capture(stereo_buffers(&tone(500)))),
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();
    stop_recording(&store, &recorder).unwrap();

    let heard = heard.lock().unwrap();
    assert!(!heard.is_empty());
    assert!(heard.iter().all(|(source, _)| *source == Source::Me));
}

fn run_configured(pipeline: Pipeline, audio: &[f32]) -> Vec<Job> {
    let buffers = stereo_buffers(audio);
    let (tx, rx) = sync_channel(buffers.len());
    for buffer in buffers {
        tx.send(buffer).unwrap();
    }
    drop(tx);
    let mut jobs = Vec::new();

    run_pipeline(
        rx,
        CaptureFormat {
            sample_rate: RATE,
            channels: 2,
        },
        To16k::new(RATE).unwrap(),
        pipeline,
        None,
        |request| {
            if let Request::Segment(job) = request {
                jobs.push(job);
            }
        },
    );
    jobs
}

fn recording_levels() -> (LevelSink, Arc<Mutex<Vec<f32>>>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let sink = {
        let heard = heard.clone();
        LevelSink(Arc::new(move |_, rms| heard.lock().unwrap().push(rms)))
    };
    (sink, heard)
}

#[test]
fn a_muted_microphone_sends_no_speech_and_a_level_near_zero() {
    let audio = [silence(1000), tone(1500), silence(2500)].concat();
    let mute = Mute::default();
    mute.set(true);
    let (levels, heard) = recording_levels();
    let pipeline = Pipeline::new(Source::Me, 7, 60_000, Sensitivity::Normal)
        .with_levels(Some(levels))
        .with_mute(mute);

    let jobs = run_configured(pipeline, &audio);

    assert!(jobs.is_empty(), "{} jobs", jobs.len());
    let heard = heard.lock().unwrap();
    assert!(!heard.is_empty());
    assert!(heard.iter().all(|&rms| rms < 0.001), "{heard:?}");
}

#[test]
fn an_unmuted_microphone_sends_its_speech() {
    let audio = [silence(1000), tone(1500), silence(2500)].concat();
    let pipeline =
        Pipeline::new(Source::Me, 7, 60_000, Sensitivity::Normal).with_mute(Mute::default());

    let jobs = run_configured(pipeline, &audio);

    assert_eq!(jobs.len(), 1);
}

#[test]
fn speech_after_an_unmute_keeps_its_place_in_time() {
    let audio = [silence(1000), tone(3000), silence(2500)].concat();
    let mute = Mute::default();
    mute.set(true);
    let unmute_after_two_seconds = {
        let mute = mute.clone();
        let levels = Arc::new(Mutex::new(0));
        LevelSink(Arc::new(move |_, _| {
            let mut levels = levels.lock().unwrap();
            *levels += 1;
            if *levels == 10 {
                mute.set(false);
            }
        }))
    };
    let pipeline = Pipeline::new(Source::Me, 7, 60_000, Sensitivity::Normal)
        .with_levels(Some(unmute_after_two_seconds))
        .with_mute(mute);

    let jobs = run_configured(pipeline, &audio);

    assert_eq!(jobs.len(), 1);
    assert!(
        (61_780..=61_800).contains(&jobs[0].start_ms),
        "{}",
        jobs[0].start_ms
    );
    let pitch = pitch_hz(&jobs[0], 60_000, 2050);
    assert!((pitch - PITCH_HZ).abs() <= 10.0, "{pitch}");
}

fn start_both(store: &Store, recorder: &Recorder, meeting_id: i64, me: &[f32], them: &[f32]) {
    let (worker, _jobs) = worker();
    start_recording(
        store,
        recorder,
        Ok((&worker, Engine::Whistle)),
        meeting_id,
        vec![
            (Source::Me, fake_capture(stereo_buffers(me))),
            (Source::Them, fake_capture(stereo_buffers(them))),
        ],
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();
}

#[test]
fn refuses_to_mute_while_nothing_records() {
    let recorder = Recorder::default();

    let mut told = None;

    let result = recorder.set_muted(true, |id| told = Some(id));

    assert!(matches!(result, Err(NotRecording)));
    assert_eq!(told, None);
    assert!(!recorder.muted());
}

#[test]
fn mutes_the_recording_and_names_its_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));

    let mut told = Vec::new();

    recorder.set_muted(true, |id| told.push(id)).unwrap();
    assert!(recorder.muted());
    recorder.set_muted(false, |id| told.push(id)).unwrap();

    assert!(!recorder.muted());
    assert_eq!(told, [meeting.id, meeting.id]);

    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn a_new_recording_starts_unmuted() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));
    recorder.set_muted(true, |_| {}).unwrap();
    stop_recording(&store, &recorder).unwrap();

    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));

    assert!(!recorder.muted());
    stop_recording(&store, &recorder).unwrap();
}

fn gated_capture(audio: Vec<f32>, gate: mpsc::Receiver<()>) -> CaptureStarter {
    Box::new(move |tx, _on_error| {
        thread::spawn(move || {
            let _ = gate.recv();
            for buffer in stereo_buffers(&audio) {
                if tx.send(buffer).is_err() {
                    break;
                }
            }
        });
        Ok((
            Box::new(FakeCapture),
            CaptureFormat {
                sample_rate: RATE,
                channels: 2,
            },
        ))
    })
}

#[test]
fn muting_silences_only_the_microphone() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let (release, gate) = mpsc::channel::<()>();
    let speech = [silence(1000), tone(1500), silence(2500)].concat();
    let (release_them, gate_them) = mpsc::channel::<()>();
    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![
            (Source::Me, gated_capture(speech.clone(), gate)),
            (Source::Them, gated_capture(speech, gate_them)),
        ],
        ignore_issues(),
        &no_recordings(),
    )
    .unwrap();

    recorder.set_muted(true, |_| {}).unwrap();
    release.send(()).unwrap();
    release_them.send(()).unwrap();
    let first = jobs.recv_timeout(Duration::from_secs(5)).unwrap();
    stop_recording(&store, &recorder).unwrap();

    assert_eq!(first.source, Source::Them);
    assert!(jobs.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn unmutes_a_muted_recording_and_names_its_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));
    recorder.set_muted(true, |_| {}).unwrap();

    let mut told = None;

    recorder.unmute(|id| told = Some(id));

    assert_eq!(told, Some(meeting.id));

    assert!(!recorder.muted());
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn unmutes_nothing_when_the_recording_is_not_muted_or_nothing_records() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    let mut told = Vec::new();
    recorder.unmute(|id| told.push(id));
    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));

    recorder.unmute(|id| told.push(id));

    assert!(told.is_empty());

    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn a_stop_waits_until_the_mute_is_announced() {
    let store = Arc::new(Store::open_in_memory().unwrap());
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Arc::new(Recorder::default());
    start_both(&store, &recorder, meeting.id, &silence(200), &silence(200));
    let (announcing_tx, announcing) = mpsc::channel();
    let announced = Arc::new(std::sync::atomic::AtomicBool::new(false));

    let muting = {
        let recorder = recorder.clone();
        let announced = announced.clone();
        thread::spawn(move || {
            recorder
                .set_muted(true, |_| {
                    announcing_tx.send(()).unwrap();
                    thread::sleep(Duration::from_millis(200));
                    announced.store(true, Ordering::SeqCst);
                })
                .unwrap();
        })
    };
    announcing.recv_timeout(Duration::from_secs(5)).unwrap();
    stop_recording(&store, &recorder).unwrap();

    assert!(announced.load(Ordering::SeqCst));
    muting.join().unwrap();
}

#[test]
fn keeps_silence_of_the_same_length_for_a_muted_microphone() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Kept").unwrap();
    store.set_switch(KEEP_AUDIO, true).unwrap();
    let recorder = Recorder::default();
    let (worker, _jobs) = worker();
    let (release_me, gate_me) = mpsc::channel::<()>();
    let (release_them, gate_them) = mpsc::channel::<()>();
    start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        vec![
            (Source::Me, gated_capture(tone(1000), gate_me)),
            (Source::Them, gated_capture(tone(1000), gate_them)),
        ],
        ignore_issues(),
        &recordings,
    )
    .unwrap();

    recorder.set_muted(true, |_| {}).unwrap();
    release_me.send(()).unwrap();
    release_them.send(()).unwrap();
    stop_recording(&store, &recorder).unwrap();

    let (_, me) = read_wav(&recordings.file_path(meeting.id, 0, Source::Me));
    let (_, them) = read_wav(&recordings.file_path(meeting.id, 0, Source::Them));
    assert!(
        me.len().abs_diff(1000 * 16) <= KEPT_TOLERANCE,
        "{}",
        me.len()
    );
    assert!(me.iter().all(|&s| s == 0));
    assert!(them.iter().any(|&s| s != 0));
}

#[test]
fn refuses_to_give_a_moment_while_nothing_records() {
    assert!(matches!(Recorder::default().moment(), Err(NotRecording)));
}

#[test]
fn a_moment_counts_the_audio_heard_and_not_the_time_that_passed() {
    let clock = AudioClock::default();
    let pipeline =
        Pipeline::new(Source::Me, 7, 60_000, Sensitivity::Normal).with_clock(clock.clone());

    run_configured(pipeline, &silence(3_000));

    let heard_ms = clock.ms();
    assert!((2_950..=3_050).contains(&heard_ms), "{heard_ms} ms");
}

#[test]
fn a_moment_in_a_second_recording_continues_the_time_of_the_meeting() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    store.begin_recording(meeting.id).unwrap();
    store.move_recording_start_back(meeting.id, 5_000);
    let recorder = Recorder::default();
    start_both(&store, &recorder, meeting.id, &[], &[]);

    let moment = recorder.moment().unwrap();

    assert_eq!(moment.meeting_id, meeting.id);
    assert!(moment.at_ms >= 5_000, "{} ms", moment.at_ms);
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn a_moment_follows_the_audio_of_a_real_recording() {
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Sync").unwrap();
    let recorder = Recorder::default();
    start_both(
        &store,
        &recorder,
        meeting.id,
        &silence(1_000),
        &silence(3_000),
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    while recorder.moment().unwrap().at_ms < 2_900 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }

    let at_ms = recorder.moment().unwrap().at_ms;
    assert!((2_900..=3_100).contains(&at_ms), "{at_ms} ms");
    stop_recording(&store, &recorder).unwrap();
}

#[test]
fn records_and_reports_a_problem_when_the_audio_file_cannot_be_saved() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("recordings");
    std::fs::write(&blocked, "a file where the folder should be").unwrap();
    let store = Store::open_in_memory().unwrap();
    let meeting = store.create_meeting("Call").unwrap();
    store.set_switch(KEEP_AUDIO, true).unwrap();
    let recorder = Recorder::default();
    let (worker, jobs) = worker();
    let issues = Arc::new(Mutex::new(Vec::new()));
    let seen = issues.clone();

    let report = start_recording(
        &store,
        &recorder,
        Ok((&worker, Engine::Whistle)),
        meeting.id,
        mic_only(fake_capture(stereo_buffers(&tone(1000)))),
        Arc::new(move |meeting_id, problem| seen.lock().unwrap().push((meeting_id, problem))),
        &Recordings::new(blocked),
    )
    .unwrap();
    stop_recording(&store, &recorder).unwrap();

    assert!(report.unavailable.is_empty(), "{report:?}");
    let issues = issues.lock().unwrap();
    assert_eq!(issues.len(), 1, "{issues:?}");
    assert_eq!((issues[0].0, issues[0].1.source), (meeting.id, Source::Me));
    assert!(
        issues[0]
            .1
            .message
            .starts_with("this recording's audio couldn't be saved: "),
        "{issues:?}"
    );
    assert!(jobs.recv_timeout(Duration::from_secs(5)).is_ok());
}

#[test]
fn skips_audio_at_an_unusable_rate_until_the_rate_changes() {
    let mut buffers = stereo_buffers(&[tone(1000), silence(3000)].concat());
    buffers.extend(
        stereo_buffers(&tone(1000))
            .into_iter()
            .map(|buffer| Buffer {
                sample_rate: 0,
                ..buffer
            }),
    );
    buffers.extend(stereo_buffers(&[tone(1000), silence(3000)].concat()));

    let jobs = run_buffers(Source::Me, RATE, buffers);

    assert_eq!(jobs.len(), 2);
    let gap = jobs[1].start_ms - jobs[0].start_ms;
    assert!((3400..=3600).contains(&gap), "{gap} ms");
    let length = jobs[1].end_ms - jobs[1].start_ms;
    assert!((1500..=2000).contains(&length), "{length} ms");
}
