use std::path::Path;
use std::sync::Mutex;

use earshot_lib::transcribe::echo::is_echo;
use earshot_lib::transcribe::whistle::{
    MAX_SAMPLES, SAMPLE_RATE, Whistle, WhistleError, bundled_model,
};

const MODEL: &str = "resources/models/whistle.cact";

static ENGINE: Mutex<()> = Mutex::new(());

fn speech_fixture() -> Vec<f32> {
    read_fixture("tests/fixtures/speech-en.wav")
}

fn read_fixture(path: &str) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).unwrap();
    assert_eq!(reader.spec().sample_rate, SAMPLE_RATE);
    assert_eq!(reader.spec().channels, 1);
    reader
        .samples::<i16>()
        .map(|s| f32::from(s.unwrap()) / 32768.0)
        .collect()
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect()
}

#[test]
fn transcribes_english_speech() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();

    let result = whistle.transcribe(&speech_fixture()).unwrap();

    assert_eq!(
        normalize(&result.text),
        "the quarterly planning meeting starts at 10 please bring the budget report"
    );
    assert_eq!(result.language.as_deref(), Some("en"));
}

#[test]
fn transcribes_as_english_without_detecting_the_language() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();

    let result = whistle
        .transcribe(&read_fixture("tests/fixtures/speech-es.wav"))
        .unwrap();

    assert_eq!(result.language.as_deref(), Some("en"));
}

#[test]
fn keywords_steer_toward_vocabulary_terms() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
    let keywords = c"Bluefin Ledger\nCorvina";

    let biased = whistle
        .transcribe_with_keywords(
            &read_fixture("tests/fixtures/speech-vocabulary.wav"),
            Some(keywords),
        )
        .unwrap();
    let silence = whistle
        .transcribe_with_keywords(&vec![0.0; SAMPLE_RATE as usize * 5], Some(keywords))
        .unwrap();
    let unrelated = whistle
        .transcribe_with_keywords(&speech_fixture(), Some(keywords))
        .unwrap();

    assert!(biased.text.contains("Bluefin Ledger"), "{:?}", biased.text);
    assert!(biased.text.contains("Corvina"), "{:?}", biased.text);
    assert_eq!(
        silence.text, "",
        "keywords must not be invented from silence"
    );
    assert!(!unrelated.text.contains("Bluefin"), "{:?}", unrelated.text);
}

fn echo_of(clean: &[f32], gain: f32) -> Vec<f32> {
    const DELAY: usize = 4000;
    const REFLECTION: usize = 640;
    let mut seed: u32 = 7;
    let mut out = vec![0.0; clean.len() + DELAY + REFLECTION];
    for (i, sample) in clean.iter().enumerate() {
        out[i + DELAY] += sample * gain;
        out[i + DELAY + REFLECTION] += sample * gain * 0.4;
    }
    for sample in &mut out {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *sample += ((seed >> 8) as f32 / 16_777_216.0 - 0.5) * 0.004;
    }
    out
}

#[test]
fn recognizes_synthetic_echo_but_keeps_your_own_speech() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
    let theirs_audio = speech_fixture();
    let mine_audio = read_fixture("tests/fixtures/speech-vocabulary.wav");
    let theirs = whistle.transcribe(&theirs_audio).unwrap().text;

    for gain in [0.5, 0.25, 0.12] {
        let echo = whistle
            .transcribe(&echo_of(&theirs_audio, gain))
            .unwrap()
            .text;
        assert!(
            is_echo(&echo, &[&theirs]),
            "at {gain}: {echo:?} vs {theirs:?}"
        );
    }
    let mine = whistle.transcribe(&mine_audio).unwrap().text;
    assert!(!is_echo(&mine, &[&theirs]), "{mine:?}");
    let mut over = mine_audio;
    let echo = echo_of(&theirs_audio, 0.25);
    over.resize(over.len().max(echo.len()), 0.0);
    for (sample, e) in over.iter_mut().zip(&echo) {
        *sample += e;
    }
    let mixed = whistle.transcribe(&over).unwrap().text;
    assert!(!is_echo(&mixed, &[&theirs]), "{mixed:?}");
}

#[test]
fn returns_empty_text_for_silence() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();

    let result = whistle
        .transcribe(&vec![0.0; SAMPLE_RATE as usize * 5])
        .unwrap();

    assert_eq!(result.text, "");
    assert_eq!(result.language, None);
}

#[test]
fn accepts_a_full_thirty_second_clip() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
    let clip: Vec<f32> = speech_fixture()
        .into_iter()
        .cycle()
        .take(MAX_SAMPLES)
        .collect();

    let result = whistle.transcribe(&clip).unwrap();

    assert!(normalize(&result.text).contains("budget report"));
}

#[test]
fn rejects_clips_over_thirty_seconds() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();

    let result = whistle.transcribe(&vec![0.0; MAX_SAMPLES + 1]);

    assert!(matches!(
        result,
        Err(WhistleError::ClipTooLong { samples }) if samples == MAX_SAMPLES + 1
    ));
}

#[test]
fn allows_only_one_instance_at_a_time() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let first = Whistle::load(Path::new(MODEL)).unwrap();

    assert!(matches!(
        Whistle::load(Path::new(MODEL)),
        Err(WhistleError::AlreadyLoaded)
    ));

    drop(first);
    assert!(Whistle::load(Path::new(MODEL)).is_ok());
}

#[test]
fn reports_a_missing_model_file() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());

    assert!(matches!(
        Whistle::load(Path::new("resources/models/missing.cact")),
        Err(WhistleError::Io(_))
    ));
    assert!(Whistle::load(Path::new(MODEL)).is_ok());
}

#[test]
fn rejects_a_file_that_is_not_a_model() {
    let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());

    assert!(matches!(
        Whistle::load(Path::new("tests/fixtures/speech-en.wav")),
        Err(WhistleError::Load(_))
    ));
}

mod worker {
    use super::*;
    use earshot_lib::chunker::Speech;
    use earshot_lib::store::Source;
    use earshot_lib::transcribe::worker::{
        Engine, Job, Preview, Request, TranscriptionWorker, WorkerOptions,
    };
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn loads_whistle_from_the_bundle() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let model = bundled_model(Path::new("resources"));

        let worker = TranscriptionWorker::spawn(model.clone(), |_, _| {}, |_| {}).unwrap();

        assert_eq!(model, PathBuf::from(MODEL));
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn refuses_a_file_that_is_not_a_model_and_names_it() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let folder = tempfile::tempdir().unwrap();
        let not_a_model = folder.path().join("whistle.cact");
        std::fs::write(&not_a_model, b"not a Whistle model").unwrap();

        let error = TranscriptionWorker::spawn(not_a_model.clone(), |_, _| {}, |_| {})
            .err()
            .unwrap();

        assert!(
            error
                .to_string()
                .contains(&not_a_model.display().to_string())
        );
    }

    #[test]
    fn names_the_model_path_when_the_file_is_missing() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());

        let error =
            TranscriptionWorker::spawn(PathBuf::from("nowhere/whistle.cact"), |_, _| {}, |_| {})
                .err()
                .unwrap();

        assert!(error.to_string().contains("nowhere/whistle.cact"));
    }

    #[test]
    fn transcribes_jobs_in_order_and_skips_silence() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (results_tx, results) = mpsc::channel();
        let worker = TranscriptionWorker::spawn(
            PathBuf::from(MODEL),
            move |job, t| {
                results_tx.send((job.start_ms, t.text)).unwrap();
            },
            |_| {},
        )
        .unwrap();
        let job = |start_ms, samples| Job {
            meeting_id: 1,
            source: Source::Me,
            start_ms,
            end_ms: start_ms + 5000,
            samples,
            speech: Speech {
                ms: 5000,
                margin: 10.0,
            },
            keywords: None,
            engine: Engine::Whistle,
        };

        worker.submit(job(0, vec![0.0; 16_000])).unwrap();
        worker.submit(job(5000, speech_fixture())).unwrap();
        drop(worker);

        let (start_ms, text) = results.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(start_ms, 5000);
        assert!(normalize(&text).contains("quarterly planning meeting"));
        assert_eq!(
            results.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
    }

    #[test]
    fn runs_a_callback_after_the_jobs_queued_before_it() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (events_tx, events) = mpsc::channel();
        let results_tx = events_tx.clone();
        let worker = TranscriptionWorker::spawn(
            PathBuf::from(MODEL),
            move |job, _| {
                results_tx
                    .send(format!("segment at {}", job.start_ms))
                    .unwrap();
            },
            |_| {},
        )
        .unwrap();
        let job = Job {
            meeting_id: 1,
            source: Source::Me,
            start_ms: 0,
            end_ms: 5000,
            samples: speech_fixture(),
            speech: Speech {
                ms: 5000,
                margin: 10.0,
            },
            keywords: None,
            engine: Engine::Whistle,
        };

        worker.submit(job).unwrap();
        worker
            .after_queued(move || events_tx.send("after".into()).unwrap())
            .unwrap();

        let order: Vec<String> = (0..2)
            .map(|_| events.recv_timeout(Duration::from_secs(10)).unwrap())
            .collect();
        assert_eq!(order, ["segment at 0", "after"]);
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn skips_a_queued_callback_when_shutting_down() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let worker = TranscriptionWorker::spawn(PathBuf::from(MODEL), |_, _| {}, |_| {}).unwrap();
        let (busy_tx, busy) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let (ran_tx, ran) = mpsc::channel::<()>();
        worker
            .after_queued(move || {
                busy_tx.send(()).unwrap();
                released.recv().unwrap();
            })
            .unwrap();
        worker
            .after_queued(move || ran_tx.send(()).unwrap())
            .unwrap();
        busy.recv_timeout(Duration::from_secs(10)).unwrap();

        start_shutting_down(&worker);
        release.send(()).unwrap();

        assert_eq!(
            ran.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn skips_queued_segments_when_shutting_down() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (worker, events) = worker_with_events();
        let (busy_tx, busy) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        worker
            .after_queued(move || {
                busy_tx.send(()).unwrap();
                released.recv().unwrap();
            })
            .unwrap();
        worker.submit(speech_job(Source::Me, 0)).unwrap();
        busy.recv_timeout(Duration::from_secs(10)).unwrap();

        start_shutting_down(&worker);
        release.send(()).unwrap();

        assert_eq!(
            events.recv_timeout(Duration::from_secs(10)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        worker.shutdown(Duration::from_secs(10));
    }

    fn start_shutting_down(worker: &TranscriptionWorker) {
        worker.shutdown(Duration::ZERO);
    }

    fn worker_with_events() -> (TranscriptionWorker, mpsc::Receiver<String>) {
        let (events_tx, events) = mpsc::channel();
        let previews_tx = events_tx.clone();
        let worker = TranscriptionWorker::spawn(
            PathBuf::from(MODEL),
            move |job, _| {
                events_tx
                    .send(format!("segment {:?} {}", job.source, job.start_ms))
                    .unwrap();
            },
            move |preview: Preview| {
                previews_tx
                    .send(format!(
                        "preview {:?} {}: {}",
                        preview.source,
                        preview.start_ms,
                        normalize(&preview.text)
                    ))
                    .unwrap();
            },
        )
        .unwrap();
        (worker, events)
    }

    fn speech_job(source: Source, start_ms: i64) -> Job {
        Job {
            meeting_id: 1,
            source,
            start_ms,
            end_ms: start_ms + 5000,
            samples: speech_fixture(),
            speech: Speech {
                ms: 4000,
                margin: 10.0,
            },
            keywords: None,
            engine: Engine::Whistle,
        }
    }

    fn preview(job: Job) -> (Request, Arc<AtomicBool>) {
        let pending = Arc::new(AtomicBool::new(true));
        let request = Request::Preview {
            job,
            pending: pending.clone(),
        };
        (request, pending)
    }

    fn hold(worker: &TranscriptionWorker) -> mpsc::Sender<()> {
        let (release, released) = mpsc::channel();
        worker
            .after_queued(move || released.recv().unwrap())
            .unwrap();
        release
    }

    const END_MARKER_MS: i64 = 99_000;

    fn drain(worker: &TranscriptionWorker, events: &mpsc::Receiver<String>) -> Vec<String> {
        let mut end = speech_job(Source::Them, END_MARKER_MS);
        end.samples = vec![0.0; 16_000];
        worker.send(preview(end).0).unwrap();
        let end_prefix = format!("preview Them {END_MARKER_MS}:");
        std::iter::from_fn(|| {
            let event = events
                .recv_timeout(Duration::from_secs(30))
                .expect("the end marker");
            (!event.starts_with(&end_prefix)).then_some(event)
        })
        .collect()
    }

    #[test]
    fn clears_the_pending_flag_before_it_sends_the_preview() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (request, pending) = preview(speech_job(Source::Them, 3000));
        let seen = pending.clone();
        let (pending_tx, pending_at_event) = mpsc::channel();
        let worker = TranscriptionWorker::spawn(
            PathBuf::from(MODEL),
            |_, _| {},
            move |_: Preview| pending_tx.send(seen.load(Ordering::Acquire)).unwrap(),
        )
        .unwrap();

        worker.send(request).unwrap();

        assert_eq!(
            pending_at_event.recv_timeout(Duration::from_secs(10)),
            Ok(false),
            "a listener that gets the preview can send the next one"
        );
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn previews_an_open_segment_without_saving_it_then_clears_it() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (worker, events) = worker_with_events();
        let (request, pending) = preview(speech_job(Source::Them, 3000));

        worker.send(request).unwrap();
        let shown = events.recv_timeout(Duration::from_secs(10)).unwrap();
        let pending_after = pending.load(Ordering::Acquire);
        worker
            .send(Request::ClearPreview {
                meeting_id: 1,
                source: Source::Them,
                start_ms: 3000,
            })
            .unwrap();

        assert_eq!(
            shown,
            "preview Them 3000: the quarterly planning meeting starts at 10 please bring the budget report"
        );
        assert!(!pending_after, "the pipeline may send the next one");
        assert_eq!(drain(&worker, &events), ["preview Them 3000: "]);
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn runs_queued_segments_before_a_preview() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (worker, events) = worker_with_events();
        let (request, _) = preview(speech_job(Source::Me, 20_000));

        worker.submit(speech_job(Source::Them, 0)).unwrap();
        worker.send(request).unwrap();
        worker.submit(speech_job(Source::Them, 10_000)).unwrap();

        let order: Vec<String> = drain(&worker, &events)
            .into_iter()
            .map(|event| event.split(':').next().unwrap().to_owned())
            .collect();
        assert_eq!(
            order,
            ["segment Them 0", "segment Them 10000", "preview Me 20000"]
        );
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn drops_a_preview_whose_segment_closed_first() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (worker, events) = worker_with_events();
        let (request, pending) = preview(speech_job(Source::Me, 10_000));

        let release = hold(&worker);
        worker.send(request).unwrap();
        worker.submit(speech_job(Source::Me, 10_000)).unwrap();
        release.send(()).unwrap();

        assert_eq!(drain(&worker, &events), ["segment Me 10000"]);
        assert!(!pending.load(Ordering::Acquire));
        worker.shutdown(Duration::from_secs(10));
    }

    #[test]
    fn keeps_only_the_latest_preview_of_each_source() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (worker, events) = worker_with_events();
        let (older, older_pending) = preview(speech_job(Source::Me, 10_000));
        let (newer, _) = preview(speech_job(Source::Me, 10_000));
        let mut silence = speech_job(Source::Me, 10_000);
        silence.samples = vec![0.0; 16_000];
        let (silent, _) = preview(silence);

        let release = hold(&worker);
        worker.send(older).unwrap();
        worker.send(newer).unwrap();
        worker.send(silent).unwrap();
        release.send(()).unwrap();

        assert_eq!(drain(&worker, &events), ["preview Me 10000: "]);
        assert!(!older_pending.load(Ordering::Acquire));
        worker.shutdown(Duration::from_secs(10));
    }

    const WHISPER_MODEL: &str = "tests/models/ggml-tiny.en-q5_1.bin";

    fn transcribe_on(engine: Engine) -> (Engine, String) {
        transcribe_samples_on(engine, speech_fixture()).expect("a transcript segment")
    }

    fn transcribe_samples_on(engine: Engine, samples: Vec<f32>) -> Option<(Engine, String)> {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (results_tx, results) = mpsc::channel();
        let done_tx = results_tx.clone();
        let options = WorkerOptions {
            use_gpu: std::env::var("EARSHOT_TEST_CPU").as_deref() != Ok("1"),
        };
        let worker = TranscriptionWorker::spawn_with(
            PathBuf::from(MODEL),
            options,
            move |job, t| {
                results_tx.send(Some((job.engine, t.text))).unwrap();
            },
            |_| {},
        )
        .unwrap();
        worker.preload(&engine);
        worker
            .submit(Job {
                meeting_id: 1,
                source: Source::Them,
                start_ms: 0,
                end_ms: 5000,
                samples,
                speech: Speech {
                    ms: 5000,
                    margin: 10.0,
                },
                keywords: None,
                engine,
            })
            .unwrap();
        worker
            .after_queued(move || done_tx.send(None).unwrap())
            .unwrap();
        let result = results.recv_timeout(Duration::from_secs(30)).unwrap();
        worker.shutdown(Duration::from_secs(10));
        result
    }

    fn assert_removes_fillers(engine: Engine) {
        let (_, text) = transcribe_samples_on(
            engine.clone(),
            read_fixture("tests/fixtures/speech-fillers.wav"),
        )
        .expect("the sentence without its fillers");
        let only_fillers = transcribe_samples_on(
            engine,
            read_fixture("tests/fixtures/speech-only-fillers.wav"),
        );

        assert_eq!(
            normalize(&text),
            "so the deploy went out on friday",
            "{text}"
        );
        assert!(text.starts_with("So"), "{text}");
        assert_eq!(only_fillers, None);
    }

    #[test]
    fn removes_fillers_from_whistle_results() {
        assert_removes_fillers(Engine::Whistle);
    }

    #[test]
    fn removes_fillers_from_whisper_results() {
        assert_removes_fillers(Engine::Whisper(Arc::new(PathBuf::from(WHISPER_MODEL))));
    }

    #[test]
    fn transcribes_a_whisper_job_with_whisper() {
        let model = Engine::Whisper(Arc::new(PathBuf::from(WHISPER_MODEL)));

        let (engine, text) = transcribe_on(model.clone());

        assert_eq!(engine, model);
        assert!(normalize(&text).contains("budget report"), "{text}");
    }

    #[test]
    fn stops_taking_jobs_after_shutting_down() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let worker = TranscriptionWorker::spawn(PathBuf::from(MODEL), |_, _| {}, |_| {}).unwrap();

        worker.shutdown(Duration::from_secs(10));

        let job = Job {
            meeting_id: 1,
            source: Source::Me,
            start_ms: 0,
            end_ms: 1000,
            samples: vec![0.0; 16_000],
            speech: Speech {
                ms: 1000,
                margin: 10.0,
            },
            keywords: None,
            engine: Engine::Whistle,
        };
        assert!(worker.submit(job).is_err());
    }

    #[test]
    fn reloads_whisper_after_switching_back_from_whistle() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let (results_tx, results) = mpsc::channel();
        let options = WorkerOptions {
            use_gpu: std::env::var("EARSHOT_TEST_CPU").as_deref() != Ok("1"),
        };
        let worker = TranscriptionWorker::spawn_with(
            PathBuf::from(MODEL),
            options,
            move |job, t| {
                results_tx.send((job.engine, t.text)).unwrap();
            },
            |_| {},
        )
        .unwrap();
        let whisper = Engine::Whisper(Arc::new(PathBuf::from(WHISPER_MODEL)));

        worker.preload(&whisper);
        worker.preload(&Engine::Whistle);
        worker.preload(&whisper);
        worker
            .submit(Job {
                meeting_id: 1,
                source: Source::Them,
                start_ms: 0,
                end_ms: 5000,
                samples: speech_fixture(),
                speech: Speech {
                    ms: 5000,
                    margin: 10.0,
                },
                keywords: None,
                engine: whisper.clone(),
            })
            .unwrap();

        let (engine, text) = results.recv_timeout(Duration::from_secs(30)).unwrap();
        worker.shutdown(Duration::from_secs(10));
        assert_eq!(engine, whisper);
        assert!(normalize(&text).contains("budget report"), "{text}");
    }

    #[test]
    fn falls_back_to_whistle_when_the_whisper_model_wont_load() {
        let missing = Engine::Whisper(Arc::new(PathBuf::from("nowhere/ggml-model.bin")));

        let (engine, text) = transcribe_on(missing);

        assert_eq!(engine, Engine::Whistle);
        assert!(normalize(&text).contains("budget report"), "{text}");
    }
}

mod pipeline {
    use super::*;
    use earshot_lib::audio::resample::To16k;
    use earshot_lib::audio::{Buffer, CaptureFormat};
    use earshot_lib::chunker::Sensitivity;
    use earshot_lib::recording::{Pipeline, run_pipeline};
    use earshot_lib::store::Source;
    use earshot_lib::transcribe::worker::Request;
    use std::sync::mpsc::sync_channel;

    fn as_stereo_at(rate: u32, samples_16k: &[f32]) -> Vec<f32> {
        let frames = (samples_16k.len() - 1) * rate as usize / SAMPLE_RATE as usize;
        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f64 * SAMPLE_RATE as f64 / rate as f64;
            let (index, fraction) = (t as usize, t.fract() as f32);
            let s = samples_16k[index] + (samples_16k[index + 1] - samples_16k[index]) * fraction;
            out.extend([s, s]);
        }
        out
    }

    fn pipeline(source: Source) -> Pipeline {
        Pipeline::new(source, 1, 0, Sensitivity::Normal)
    }

    fn as_48k_stereo(samples_16k: &[f32]) -> Vec<f32> {
        as_stereo_at(48_000, samples_16k)
    }

    fn buffers_at(rate: u32, stereo: &[f32]) -> Vec<Buffer> {
        stereo
            .chunks(rate as usize / 100 * 2)
            .map(|chunk| Buffer {
                samples: chunk.to_vec(),
                sample_rate: rate,
            })
            .collect()
    }

    #[test]
    fn transcribes_speech_captured_at_48k_stereo() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let mut audio = vec![0.0; SAMPLE_RATE as usize];
        audio.extend(speech_fixture());
        audio.extend(vec![0.0; SAMPLE_RATE as usize]);
        let device_audio = as_48k_stereo(&audio);
        let (tx, rx) = sync_channel(4096);
        for buffer in buffers_at(48_000, &device_audio) {
            tx.send(buffer).unwrap();
        }
        drop(tx);
        let mut jobs = Vec::new();

        run_pipeline(
            rx,
            CaptureFormat {
                sample_rate: 48_000,
                channels: 2,
            },
            To16k::new(48_000).unwrap(),
            pipeline(Source::Me),
            None,
            |request| {
                if let Request::Segment(job) = request {
                    jobs.push(job);
                }
            },
        );

        let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
        let text: Vec<String> = jobs
            .iter()
            .map(|job| whistle.transcribe(&job.samples).unwrap().text)
            .collect();
        assert_eq!(
            normalize(&text.join(" ")),
            "the quarterly planning meeting starts at 10 please bring the budget report"
        );
        assert!(
            (700..=900).contains(&jobs[0].start_ms),
            "{}",
            jobs[0].start_ms
        );
    }

    #[test]
    fn transcribes_speech_after_the_device_switches_to_a_lower_rate() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let mut audio = vec![0.0; SAMPLE_RATE as usize];
        audio.extend(speech_fixture());
        audio.extend(vec![0.0; SAMPLE_RATE as usize]);
        let (tx, rx) = sync_channel(8192);
        for rate in [48_000, 24_000] {
            for buffer in buffers_at(rate, &as_stereo_at(rate, &audio)) {
                tx.send(buffer).unwrap();
            }
        }
        drop(tx);
        let mut jobs = Vec::new();

        run_pipeline(
            rx,
            CaptureFormat {
                sample_rate: 48_000,
                channels: 2,
            },
            To16k::new(48_000).unwrap(),
            pipeline(Source::Them),
            None,
            |request| {
                if let Request::Segment(job) = request {
                    jobs.push(job);
                }
            },
        );

        let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
        let expected = "the quarterly planning meeting starts at 10 please bring the budget report";
        let segments: Vec<(i64, String)> = jobs
            .iter()
            .map(|job| {
                let text = whistle.transcribe(&job.samples).unwrap().text;
                (job.start_ms, normalize(&text))
            })
            .collect();
        assert_eq!(segments.len(), 2, "{segments:#?}");
        for (_, text) in &segments {
            assert_eq!(text, expected, "{segments:#?}");
        }
        let copy_ms = (audio.len() - 1) as i64 * 1000 / SAMPLE_RATE as i64;
        let gap = segments[1].0 - segments[0].0;
        assert!((gap - copy_ms).abs() <= 20, "{gap} vs {copy_ms}");
    }

    #[test]
    fn keeps_transcribing_across_multiple_chunks_past_thirty_seconds() {
        let _lock = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let sentence = speech_fixture();
        let pause = |ms: usize| vec![0.0; SAMPLE_RATE as usize * ms / 1000];
        let mut audio = pause(1000);
        for _ in 0..3 {
            audio.extend(&sentence);
            audio.extend(pause(2500));
        }
        for _ in 0..8 {
            audio.extend(&sentence);
            audio.extend(pause(100));
        }
        audio.extend(pause(1000));
        let total_ms = audio.len() as i64 * 1000 / SAMPLE_RATE as i64;
        assert!(total_ms >= 45_000, "{total_ms}");

        let (tx, rx) = sync_channel(16_384);
        for buffer in buffers_at(48_000, &as_48k_stereo(&audio)) {
            tx.send(buffer).unwrap();
        }
        drop(tx);
        let mut jobs = Vec::new();
        run_pipeline(
            rx,
            CaptureFormat {
                sample_rate: 48_000,
                channels: 2,
            },
            To16k::new(48_000).unwrap(),
            pipeline(Source::Me),
            None,
            |request| {
                if let Request::Segment(job) = request {
                    jobs.push(job);
                }
            },
        );

        let mut whistle = Whistle::load(Path::new(MODEL)).unwrap();
        let segments: Vec<(i64, i64, String)> = jobs
            .iter()
            .map(|job| {
                let text = whistle.transcribe(&job.samples).unwrap().text;
                (job.start_ms, job.end_ms, normalize(&text))
            })
            .collect();
        let summary = format!("{segments:#?}");

        assert!(segments.len() >= 5, "{summary}");
        for (start, end, _) in &segments {
            assert!(end - start <= 28_000, "{summary}");
        }
        assert!(segments.windows(2).all(|w| w[0].1 <= w[1].0), "{summary}");

        let all_text = segments
            .iter()
            .map(|(_, _, text)| text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            all_text.matches("quarterly planning meeting").count(),
            11,
            "{summary}"
        );
        assert_eq!(all_text.matches("budget report").count(), 11, "{summary}");
        let late: Vec<_> = segments
            .iter()
            .filter(|(start, _, _)| *start >= 30_000)
            .collect();
        assert!(!late.is_empty(), "{summary}");
        assert!(
            late.iter().all(|(_, _, text)| !text.is_empty()),
            "{summary}"
        );

        let last_end = segments.last().unwrap().1;
        assert!(
            (total_ms - 1200..=total_ms).contains(&last_end),
            "{last_end} vs {total_ms}"
        );
    }
}
