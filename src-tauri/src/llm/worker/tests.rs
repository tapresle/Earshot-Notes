use super::run::{Stopped, start_stopped};
use super::*;
use crate::llm::generator::{GenerateError, Generator};
use crate::llm::template::Message;
use crate::store::{ChatMessage, ModelSource, NewSegment, Source};
use crate::store::{DEFAULT_TITLE, ModelRecord, Summary};
use crate::summarize::instructions;
use crate::summarize::job::SummaryEvent;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

struct FakeModel {
    gate: Option<mpsc::Receiver<()>>,
    generations: Arc<AtomicUsize>,
    systems: Arc<Mutex<Vec<String>>>,
    requests: Arc<Mutex<Vec<String>>>,
    title_reply: Result<&'static str, ()>,
    unloads: Arc<AtomicUsize>,
}

impl Drop for FakeModel {
    fn drop(&mut self) {
        self.unloads.fetch_add(1, Ordering::Relaxed);
    }
}

impl Generator for FakeModel {
    fn context_size(&self) -> usize {
        8192
    }
    fn prompt_tokens(&mut self, _: &[Message]) -> Result<usize, GenerateError> {
        Ok(100)
    }
    fn count_tokens(&mut self, text: &str) -> Result<usize, GenerateError> {
        Ok(text.len())
    }
    fn generate(
        &mut self,
        messages: &[Message],
        _: usize,
        cancel: &AtomicBool,
        on_text: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        if messages[0].content.starts_with("You list the tasks") {
            return Ok(String::new());
        }
        self.systems
            .lock()
            .unwrap()
            .push(messages[0].content.clone());
        self.requests
            .lock()
            .unwrap()
            .push(messages[1..].iter().map(|m| m.content.as_str()).collect());
        if self.generations.fetch_add(1, Ordering::Relaxed) > 0 {
            return self
                .title_reply
                .map(String::from)
                .map_err(|()| GenerateError::Model("title failed".into()));
        }
        on_text("## Notes");
        if let Some(gate) = self.gate.take() {
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(GenerateError::Cancelled);
        }
        on_text("\n- done");
        Ok("## Notes\n- done".into())
    }
}

struct Harness {
    store: Arc<Store>,
    worker: ModelWorker,
    events: mpsc::Receiver<SummaryEvent>,
    chat: mpsc::Receiver<ChatEvent>,
    meeting_id: i64,
    generations: Arc<AtomicUsize>,
    loads: Arc<AtomicUsize>,
    systems: Arc<Mutex<Vec<String>>>,
    requests: Arc<Mutex<Vec<String>>>,
    unloads: Arc<AtomicUsize>,
}

struct Setup {
    gate: Option<mpsc::Receiver<()>>,
    with_model: bool,
    meeting_title: &'static str,
    title_reply: Result<&'static str, ()>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            gate: None,
            with_model: true,
            meeting_title: "Sync",
            title_reply: Ok("Budget review"),
        }
    }
}

fn harness(gate: Option<mpsc::Receiver<()>>, with_model: bool) -> Harness {
    harness_with(Setup {
        gate,
        with_model,
        ..Setup::default()
    })
}

fn harness_with(setup: Setup) -> Harness {
    let Setup {
        gate,
        with_model,
        meeting_title,
        title_reply,
    } = setup;
    let store = Arc::new(Store::open_in_memory().unwrap());
    let meeting = store.create_meeting(meeting_title).unwrap();
    store
        .insert_segment(NewSegment {
            meeting_id: meeting.id,
            source: Source::Me,
            start_ms: 0,
            end_ms: 4200,
            text: "Ship Friday.".into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap();
    if with_model {
        store
            .save_model(&ModelRecord {
                id: "test-model".into(),
                display_name: "Test".into(),
                file_path: "/models/test.gguf".into(),
                size_bytes: 1,
                sha256: "abc".into(),
                source: ModelSource::Import,
                source_url: None,
                version: None,
                min_runtime: None,
                added_at: 0,
            })
            .unwrap();
    }
    let gate = Mutex::new(gate);
    let generations = Arc::new(AtomicUsize::new(0));
    let loads = Arc::new(AtomicUsize::new(0));
    let unloads = Arc::new(AtomicUsize::new(0));
    let systems = Arc::new(Mutex::new(Vec::new()));
    let requests = Arc::new(Mutex::new(Vec::new()));
    let (counter, loaded, unloaded, prompts, asked) = (
        generations.clone(),
        loads.clone(),
        unloads.clone(),
        systems.clone(),
        requests.clone(),
    );
    let loader: ModelLoader = Box::new(move |model| {
        if model.id == "broken" {
            return Err(GenerateError::Model("bad file".into()));
        }
        loaded.fetch_add(1, Ordering::Relaxed);
        Ok(Box::new(FakeModel {
            gate: gate.lock().unwrap().take(),
            generations: counter.clone(),
            systems: prompts.clone(),
            requests: asked.clone(),
            title_reply,
            unloads: unloaded.clone(),
        }))
    });
    let (tx, events) = mpsc::channel();
    let tx = Mutex::new(tx);
    let (chat_tx, chat) = mpsc::channel();
    let chat_tx = Mutex::new(chat_tx);
    let worker = ModelWorker::spawn(
        store.clone(),
        loader,
        move |event| tx.lock().unwrap().send(event).unwrap(),
        move |event| chat_tx.lock().unwrap().send(event).unwrap(),
    );
    Harness {
        store,
        worker,
        events,
        chat,
        meeting_id: meeting.id,
        generations,
        loads,
        systems,
        requests,
        unloads,
    }
}

fn next(events: &mpsc::Receiver<SummaryEvent>) -> SummaryEvent {
    events.recv_timeout(Duration::from_secs(5)).unwrap()
}

fn done(events: &mpsc::Receiver<SummaryEvent>) -> (Summary, Option<String>) {
    loop {
        match next(events) {
            SummaryEvent::Done { summary, title, .. } => return (summary, title),
            SummaryEvent::Failed { message, .. } => panic!("the summary failed: {message}"),
            _ => {}
        }
    }
}

fn title_of(h: &Harness) -> String {
    h.store.get_meeting(h.meeting_id).unwrap().meeting.title
}

fn untitled() -> Setup {
    Setup {
        meeting_title: "",
        ..Setup::default()
    }
}

#[test]
fn names_an_untitled_meeting_from_its_summary() {
    let h = harness_with(untitled());

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (summary, title) = done(&h.events);
    assert_eq!(title.as_deref(), Some("Budget review"));
    assert_eq!(title_of(&h), "Budget review");
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), Some(summary));
}

#[test]
fn names_an_untitled_meeting_from_a_partial_summary() {
    let h = harness_with(untitled());

    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    let (summary, title) = done(&h.events);
    assert!(!summary.is_final);
    assert_eq!(title.as_deref(), Some("Budget review"));
    assert_eq!(title_of(&h), "Budget review");
}

#[test]
fn names_a_meeting_renamed_to_blank() {
    let h = harness_with(Setup::default());
    h.store.rename_meeting(h.meeting_id, " \t\n ").unwrap();

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (_, title) = done(&h.events);
    assert_eq!(title.as_deref(), Some("Budget review"));
    assert_eq!(title_of(&h), "Budget review");
}

#[test]
fn keeps_a_title_of_its_own_without_generating_one() {
    let h = harness_with(Setup::default());

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (_, title) = done(&h.events);
    assert_eq!(title, None);
    assert_eq!(title_of(&h), "Sync");
    assert_eq!(h.generations.load(Ordering::Relaxed), 1);
}

#[test]
fn keeps_a_rename_made_while_the_summary_ran() {
    let (release, gate) = mpsc::channel();
    let h = harness_with(Setup {
        gate: Some(gate),
        ..untitled()
    });
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    h.store.rename_meeting(h.meeting_id, "Mine").unwrap();
    release.send(()).unwrap();

    let (_, title) = done(&h.events);
    assert_eq!(title, None);
    assert_eq!(title_of(&h), "Mine");
}

#[test]
fn keeps_the_summary_when_naming_fails() {
    let h = harness_with(Setup {
        title_reply: Err(()),
        ..untitled()
    });

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (summary, title) = done(&h.events);
    assert_eq!(title, None);
    assert_eq!(title_of(&h), DEFAULT_TITLE);
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), Some(summary));
    assert_eq!(h.generations.load(Ordering::Relaxed), 2);
}

#[test]
fn keeps_the_default_when_the_reply_is_empty() {
    let h = harness_with(Setup {
        title_reply: Ok("  \n"),
        ..untitled()
    });

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (_, title) = done(&h.events);
    assert_eq!(title, None);
    assert_eq!(title_of(&h), DEFAULT_TITLE);
}

#[test]
fn streams_progress_and_text_then_saves_the_summary() {
    let h = harness(None, true);

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let id = h.meeting_id;
    assert_eq!(
        next(&h.events),
        SummaryEvent::Progress {
            meeting_id: id,
            stage: Stage::Loading
        }
    );
    assert_eq!(
        next(&h.events),
        SummaryEvent::Progress {
            meeting_id: id,
            stage: Stage::Writing
        }
    );
    assert_eq!(
        next(&h.events),
        SummaryEvent::Text {
            meeting_id: id,
            text: "## Notes".into()
        }
    );
    assert_eq!(
        next(&h.events),
        SummaryEvent::Text {
            meeting_id: id,
            text: "\n- done".into()
        }
    );
    let SummaryEvent::Done { summary, .. } = next(&h.events) else {
        panic!("expected Done");
    };
    assert_eq!(summary.body_markdown, "## Notes\n- done");
    assert_eq!(summary.upto_ms, 4200);
    assert!(summary.is_final);
    assert_eq!(summary.model_id, "test-model");
    assert_eq!(h.store.latest_summary(id).unwrap(), Some(summary));
    assert_eq!(h.worker.active_summary(), None);
}

#[test]
fn runs_one_summary_at_a_time() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    assert!(matches!(
        h.worker.summarize(&h.store, h.meeting_id, false),
        Err(WorkerError::Busy(Work::Summary))
    ));
    assert_eq!(h.worker.active_summary(), Some(h.meeting_id));

    release.send(()).unwrap();
    while !matches!(next(&h.events), SummaryEvent::Done { .. }) {}
    assert!(h.worker.summarize(&h.store, h.meeting_id, true).is_ok());
}

#[test]
fn runs_work_only_while_idle() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    assert_eq!(h.worker.when_idle(|| 7).unwrap(), 7);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    assert!(matches!(
        h.worker.when_idle(|| unreachable!()),
        Err(WorkerError::Busy(Work::Summary))
    ));

    release.send(()).unwrap();
    while !matches!(next(&h.events), SummaryEvent::Done { .. }) {}
    assert!(h.worker.when_idle(|| ()).is_ok());
}

#[test]
fn keeps_the_instructions_a_summary_started_with() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    instructions::save(&h.store, Some("List decisions only.")).unwrap();
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    instructions::save(&h.store, Some("List risks only.")).unwrap();
    release.send(()).unwrap();
    done(&h.events);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();
    done(&h.events);

    let systems = h.systems.lock().unwrap();
    let notes: Vec<_> = systems
        .iter()
        .filter(|s| s.contains("Never invent"))
        .collect();
    assert_eq!(notes.len(), 2, "{systems:?}");
    assert!(
        notes[0].starts_with("List decisions only.\n- "),
        "{}",
        notes[0]
    );
    assert!(notes[1].starts_with("List risks only.\n- "), "{}", notes[1]);
}

#[test]
fn cancels_without_saving() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    assert!(h.worker.cancel_summary());
    release.send(()).unwrap();

    let failed = loop {
        if let event @ SummaryEvent::Failed { .. } = next(&h.events) {
            break event;
        }
    };
    assert!(matches!(
        failed,
        SummaryEvent::Failed {
            cancelled: true,
            ..
        }
    ));
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), None);
}

#[test]
fn requires_a_model() {
    let h = harness(None, false);

    assert!(matches!(
        h.worker.summarize(&h.store, h.meeting_id, true),
        Err(WorkerError::NoModel)
    ));
}

#[test]
fn refuses_an_empty_meeting_up_front() {
    let h = harness(None, true);
    let empty = h.store.create_meeting("Empty").unwrap();

    assert!(matches!(
        h.worker.summarize(&h.store, empty.id, true),
        Err(WorkerError::NothingToSummarize)
    ));
    assert_eq!(h.worker.active_summary(), None);
}

#[test]
fn reports_a_model_that_fails_to_load() {
    let h = harness(None, false);
    h.store
        .save_model(&ModelRecord {
            id: "broken".into(),
            display_name: "Broken".into(),
            file_path: "/x.gguf".into(),
            size_bytes: 1,
            sha256: "b".into(),
            source: ModelSource::Import,
            source_url: None,
            version: None,
            min_runtime: None,
            added_at: 0,
        })
        .unwrap();

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let failed = loop {
        if let event @ SummaryEvent::Failed { .. } = next(&h.events) {
            break event;
        }
    };
    assert!(matches!(
        failed,
        SummaryEvent::Failed { cancelled: false, ref message, .. } if message.contains("bad file")
    ));
}

fn eventually(condition: impl Fn() -> bool) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        if condition() {
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    condition()
}

fn count(counter: &AtomicUsize) -> usize {
    counter.load(Ordering::Relaxed)
}

fn summarize_once(h: &Harness) {
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();
    done(&h.events);
}

#[test]
fn keeps_the_model_loaded_for_the_next_summary() {
    let h = harness(None, true);
    summarize_once(&h);

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    assert_eq!(
        next(&h.events),
        SummaryEvent::Progress {
            meeting_id: h.meeting_id,
            stage: Stage::Writing
        }
    );
    done(&h.events);
    assert_eq!((count(&h.loads), count(&h.unloads)), (1, 0));
}

#[test]
fn frees_the_model_after_each_summary_when_set_to_never() {
    let h = harness(None, true);
    h.worker.keep_loaded(KeepLoaded::Never);

    summarize_once(&h);
    assert!(eventually(|| count(&h.unloads) == 1));
    summarize_once(&h);

    assert_eq!(count(&h.loads), 2);
    assert!(eventually(|| count(&h.unloads) == 2));
}

#[test]
fn frees_the_model_once_idle() {
    let h = harness(None, true);
    h.worker.set_idle_limit(Some(Duration::from_millis(50)));

    summarize_once(&h);

    assert!(eventually(|| count(&h.unloads) == 1));
    assert_eq!(count(&h.loads), 1);
}

#[test]
fn keeps_the_model_while_idle_when_set_to_always() {
    let h = harness(None, true);
    h.worker.set_idle_limit(Some(Duration::from_millis(10)));
    h.worker.keep_loaded(KeepLoaded::Always);

    summarize_once(&h);
    thread::sleep(Duration::from_millis(100));

    assert_eq!(count(&h.unloads), 0);
}

#[test]
fn frees_the_model_when_asked() {
    let h = harness(None, true);
    summarize_once(&h);

    h.worker.unload();

    assert!(eventually(|| count(&h.unloads) == 1));
    summarize_once(&h);
    assert_eq!(count(&h.loads), 2);
}

#[test]
fn loads_the_newly_selected_model() {
    let h = harness(None, true);
    summarize_once(&h);
    h.store
        .save_model(&ModelRecord {
            id: "other-model".into(),
            display_name: "Other".into(),
            file_path: "/models/other.gguf".into(),
            size_bytes: 1,
            sha256: "def".into(),
            source: ModelSource::Import,
            source_url: None,
            version: None,
            min_runtime: None,
            added_at: 0,
        })
        .unwrap();
    h.store.select_model("other-model").unwrap();

    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let (summary, _) = done(&h.events);
    assert_eq!(summary.model_id, "other-model");
    assert_eq!((count(&h.loads), count(&h.unloads)), (2, 1));
}

#[test]
fn frees_the_model_on_shutdown() {
    let h = harness(None, true);
    summarize_once(&h);

    h.worker.shutdown(Duration::from_secs(5));

    assert_eq!(count(&h.unloads), 1);
    assert!(matches!(
        h.worker.summarize(&h.store, h.meeting_id, true),
        Err(WorkerError::Stopped)
    ));
}

#[test]
fn cancels_a_running_summary_on_shutdown() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();
    while !matches!(next(&h.events), SummaryEvent::Text { .. }) {}
    let cancelled = || {
        lock(&h.worker.active)
            .as_ref()
            .is_some_and(|running| running.cancel.load(Ordering::Relaxed))
    };

    thread::scope(|scope| {
        scope.spawn(|| h.worker.shutdown(Duration::from_secs(5)));
        assert!(eventually(cancelled));
        release.send(()).unwrap();
    });

    assert_eq!(count(&h.unloads), 1);
    assert!(matches!(
        next(&h.events),
        SummaryEvent::Failed {
            cancelled: true,
            ..
        }
    ));
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), None);
}

fn answered(h: &Harness) -> (ChatMessage, ChatMessage) {
    loop {
        match h.chat.recv_timeout(Duration::from_secs(5)).unwrap() {
            ChatEvent::Done {
                question, answer, ..
            } => return (question, answer),
            ChatEvent::Failed { message, .. } => panic!("the answer failed: {message}"),
            _ => {}
        }
    }
}

#[test]
fn answers_a_question_and_saves_it_with_the_answer() {
    let h = harness(None, true);

    h.worker
        .ask(&h.store, h.meeting_id, "  When do we ship?  ")
        .unwrap();

    let id = h.meeting_id;
    let first = h.chat.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        first,
        ChatEvent::Progress {
            meeting_id: id,
            stage: Stage::Loading
        }
    );
    let (question, answer) = answered(&h);
    assert_eq!(question.body_markdown, "When do we ship?");
    assert_eq!(answer.body_markdown, "## Notes\n- done");
    assert_eq!(answer.model_id.as_deref(), Some("test-model"));
    assert_eq!(h.store.chat_messages(id).unwrap(), [question, answer]);
    assert_eq!(h.worker.active_chat(), None);
}

#[test]
fn shares_the_loaded_model_between_summaries_and_chat() {
    let h = harness(None, true);
    summarize_once(&h);

    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();
    answered(&h);

    assert_eq!(count(&h.loads), 1);
}

#[test]
fn refuses_a_question_while_a_summary_runs() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    let refused = h.worker.ask(&h.store, h.meeting_id, "Ship?");

    assert!(matches!(refused, Err(WorkerError::Busy(Work::Summary))));
    assert_eq!(
        refused.unwrap_err().to_string(),
        "a summary is being written; wait for it to finish or cancel it"
    );
    assert!(!h.worker.cancel_chat(), "nothing to cancel in chat");
    release.send(()).unwrap();
    done(&h.events);
}

#[test]
fn refuses_a_summary_while_answering() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();

    let refused = h.worker.summarize(&h.store, h.meeting_id, true);

    assert!(matches!(refused, Err(WorkerError::Busy(Work::Chat))));
    assert_eq!(h.worker.active_chat(), Some(h.meeting_id));
    assert_eq!(h.worker.active_summary(), None);
    assert!(
        !h.worker.cancel_summary(),
        "a summary's cancel leaves chat alone"
    );
    release.send(()).unwrap();
    answered(&h);
}

fn second_meeting(store: &Store) -> i64 {
    let meeting = store.create_meeting("Retro").unwrap();
    store
        .insert_segment(NewSegment {
            meeting_id: meeting.id,
            source: Source::Them,
            start_ms: 0,
            end_ms: 3000,
            text: "Fix the build first.".into(),
            language: Some("en".into()),
            speaker: None,
        })
        .unwrap();
    meeting.id
}

fn drain(h: &Harness) {
    let (done, confirmed) = mpsc::channel();
    h.worker.inbox.send(super::Message::Shutdown(done)).unwrap();
    confirmed.recv_timeout(Duration::from_secs(5)).unwrap();
}

#[test]
fn summarizes_a_stopped_meeting_in_full() {
    let h = harness(None, true);

    h.worker.summarize_stopped(h.meeting_id);

    let (summary, _) = done(&h.events);
    assert!(summary.is_final);
    assert_eq!(summary.meeting_id, h.meeting_id);
    assert_eq!(summary.upto_ms, 4200);
}

#[test]
fn leaves_a_stopped_meeting_s_summary_alone() {
    let h = harness(None, true);
    summarize_once(&h);
    let other = second_meeting(&h.store);

    h.worker.summarize_stopped(h.meeting_id);
    h.worker.summarize_stopped(other);

    let first = next(&h.events);
    assert!(matches!(first, SummaryEvent::Progress { meeting_id, .. } if meeting_id == other));
    let (summary, _) = done(&h.events);
    assert_eq!(summary.meeting_id, other);
    assert_eq!(
        h.generations.load(Ordering::Relaxed),
        2,
        "one summary and its title"
    );
}

#[test]
fn counts_a_partial_summary_as_a_summary() {
    let h = harness(None, true);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();
    done(&h.events);
    let generations = h.generations.load(Ordering::Relaxed);

    h.worker.summarize_stopped(h.meeting_id);
    drain(&h);

    assert!(h.events.try_recv().is_err());
    assert_eq!(h.generations.load(Ordering::Relaxed), generations);
    assert!(
        !h.store
            .latest_summary(h.meeting_id)
            .unwrap()
            .unwrap()
            .is_final
    );
}

#[test]
fn summarizes_a_stopped_meeting_once_the_answer_is_written() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();

    h.worker.summarize_stopped(h.meeting_id);

    assert_eq!(h.worker.active_summary(), None);
    release.send(()).unwrap();
    answered(&h);
    let (summary, _) = done(&h.events);
    assert!(summary.is_final);
}

#[test]
fn a_stopped_meeting_waits_for_a_request_made_while_it_was_queued() {
    let h = harness(None, true);
    let active: Active = Arc::default();
    let hold = |work| {
        *lock(&active) = Some(Running {
            meeting_id: h.meeting_id,
            work,
            cancel: Arc::default(),
        });
    };

    hold(Work::Chat);
    assert!(matches!(
        start_stopped(&h.store, &active, h.meeting_id),
        Ok(Stopped::Wait)
    ));
    hold(Work::Summary);
    assert!(matches!(
        start_stopped(&h.store, &active, h.meeting_id),
        Ok(Stopped::Skip)
    ));
    *lock(&active) = None;
    assert!(matches!(
        start_stopped(&h.store, &active, h.meeting_id),
        Ok(Stopped::Start(_))
    ));
    assert_eq!(lock(&active).as_ref().map(|r| r.work), Some(Work::Summary));
}

#[test]
fn a_stopped_meeting_that_waited_is_summarized_after_the_answer() {
    let h = harness(None, true);
    let cancel = Arc::new(AtomicBool::new(false));
    let job = ChatJob {
        meeting_id: h.meeting_id,
        model: h.store.selected_model().unwrap().unwrap(),
        title: "Sync".into(),
        notes_markdown: String::new(),
        segments: h.store.list_segments(h.meeting_id).unwrap(),
        terms: Vec::new(),
        history: Vec::new(),
        question: "Ship?".into(),
        cancel: cancel.clone(),
    };

    let mut active = lock(&h.worker.active);
    h.worker.summarize_stopped(h.meeting_id);
    h.worker
        .inbox
        .send(super::Message::Chat(Box::new(job)))
        .unwrap();
    *active = Some(Running {
        meeting_id: h.meeting_id,
        work: Work::Chat,
        cancel,
    });
    drop(active);

    answered(&h);
    let (summary, _) = done(&h.events);
    assert_eq!(summary.meeting_id, h.meeting_id);
}

#[test]
fn reports_a_stopped_meeting_with_nothing_to_summarize() {
    let h = harness(None, true);
    let empty = h.store.create_meeting("Empty").unwrap().id;

    h.worker.summarize_stopped(empty);

    match next(&h.events) {
        SummaryEvent::Failed {
            meeting_id,
            message,
            cancelled,
        } => {
            assert_eq!(meeting_id, empty);
            assert_eq!(message, WorkerError::NothingToSummarize.to_string());
            assert!(!cancelled);
        }
        other => panic!("expected a failure, got {other:?}"),
    }
    assert_eq!(h.worker.active_summary(), None);
}

#[test]
fn skips_a_stopped_meeting_without_a_model() {
    let h = harness(None, false);

    h.worker.summarize_stopped(h.meeting_id);
    drain(&h);

    assert!(
        h.events.try_recv().is_err(),
        "the Summary tab offers to add a model instead"
    );
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), None);
}

#[test]
fn doesn_t_summarize_a_stopped_meeting_while_quitting() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    let other = second_meeting(&h.store);
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();
    while !matches!(next(&h.events), SummaryEvent::Text { .. }) {}
    h.worker.summarize_stopped(other);
    let cancelled = || {
        lock(&h.worker.active)
            .as_ref()
            .is_some_and(|running| running.cancel.load(Ordering::Relaxed))
    };

    thread::scope(|scope| {
        scope.spawn(|| h.worker.shutdown(Duration::from_secs(5)));
        assert!(eventually(cancelled));
        release.send(()).unwrap();
    });

    assert!(matches!(
        next(&h.events),
        SummaryEvent::Failed {
            cancelled: true,
            ..
        }
    ));
    assert!(h.events.try_recv().is_err());
    assert_eq!(h.store.latest_summary(other).unwrap(), None);
    assert_eq!(count(&h.loads), 1);
}

#[test]
fn cancels_an_answer_without_saving() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();

    assert!(h.worker.cancel_chat());
    release.send(()).unwrap();

    let failed = loop {
        if let event @ ChatEvent::Failed { .. } =
            h.chat.recv_timeout(Duration::from_secs(5)).unwrap()
        {
            break event;
        }
    };
    assert!(matches!(
        failed,
        ChatEvent::Failed {
            cancelled: true,
            ..
        }
    ));
    assert!(h.store.chat_messages(h.meeting_id).unwrap().is_empty());
}

#[test]
fn checks_the_question_and_the_meeting_before_asking() {
    let h = harness(None, true);
    let long = "x".repeat(MAX_QUESTION_CHARS + 1);
    let empty = h.store.create_meeting("Empty").unwrap();

    assert!(matches!(
        h.worker.ask(&h.store, h.meeting_id, " \n "),
        Err(WorkerError::EmptyQuestion)
    ));
    assert!(matches!(
        h.worker.ask(&h.store, h.meeting_id, &long),
        Err(WorkerError::QuestionTooLong)
    ));
    assert!(matches!(
        h.worker.ask(&h.store, empty.id, "Ship?"),
        Err(WorkerError::NothingToAsk)
    ));
    assert_eq!(h.worker.active_chat(), None);
    let no_model = harness(None, false);
    assert!(matches!(
        no_model
            .worker
            .ask(&no_model.store, no_model.meeting_id, "Ship?"),
        Err(WorkerError::NoModel)
    ));
}

#[test]
fn cancels_the_summary_of_a_deleted_meeting() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    h.store.delete_meeting(h.meeting_id).unwrap();
    assert!(h.worker.cancel_meeting(h.meeting_id));
    release.send(()).unwrap();

    let cancelled = loop {
        if let SummaryEvent::Failed { cancelled, .. } = next(&h.events) {
            break cancelled;
        }
    };
    assert!(cancelled);
}

#[test]
fn cancels_the_answer_of_a_deleted_meeting() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();

    h.store.delete_meeting(h.meeting_id).unwrap();
    assert!(h.worker.cancel_meeting(h.meeting_id));
    release.send(()).unwrap();

    let cancelled = loop {
        if let ChatEvent::Failed { cancelled, .. } =
            h.chat.recv_timeout(Duration::from_secs(5)).unwrap()
        {
            break cancelled;
        }
    };
    assert!(cancelled);
}

#[test]
fn keeps_a_summary_running_when_another_meeting_is_deleted() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    let other = h.store.create_meeting("Other").unwrap();
    h.worker.summarize(&h.store, h.meeting_id, false).unwrap();

    h.store.delete_meeting(other.id).unwrap();
    assert!(!h.worker.cancel_meeting(other.id));
    release.send(()).unwrap();

    let (summary, _) = done(&h.events);
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), Some(summary));
}

#[test]
fn has_nothing_to_cancel_for_a_meeting_when_idle() {
    let h = harness(None, true);

    assert!(!h.worker.cancel_meeting(h.meeting_id));
}

#[test]
fn the_next_summary_and_chat_answer_use_an_edited_line() {
    let h = harness(None, true);
    let line = h.store.list_segments(h.meeting_id).unwrap().remove(0);
    h.store.edit_segment(line.id, "Ship Monday.").unwrap();

    summarize_once(&h);
    h.worker.ask(&h.store, h.meeting_id, "When?").unwrap();
    answered(&h);

    let requests = h.requests.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for request in requests.iter() {
        assert!(request.contains("Ship Monday."), "{request}");
        assert!(!request.contains("Ship Friday."), "{request}");
    }
}

#[test]
fn guards_a_meeting_s_summary_only_while_it_is_written() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    let other = h.store.create_meeting("Other").unwrap().id;
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();

    assert!(matches!(
        h.worker.unless_summarizing(h.meeting_id, || ()),
        Err(WorkerError::Busy(Work::Summary))
    ));
    assert!(h.worker.unless_summarizing(other, || ()).is_ok());

    release.send(()).unwrap();
    done(&h.events);
    assert!(h.worker.unless_summarizing(h.meeting_id, || ()).is_ok());
}

#[test]
fn allows_summary_edits_while_an_answer_is_written() {
    let (release, gate) = mpsc::channel();
    let h = harness(Some(gate), true);
    h.worker.ask(&h.store, h.meeting_id, "Ship?").unwrap();

    assert!(h.worker.unless_summarizing(h.meeting_id, || ()).is_ok());

    release.send(()).unwrap();
    answered(&h);
}

#[test]
fn a_stop_keeps_an_edited_summary() {
    let h = harness(None, true);
    h.worker.summarize(&h.store, h.meeting_id, true).unwrap();
    let (summary, _) = done(&h.events);
    let edited = h
        .store
        .edit_summary(h.meeting_id, summary.id, "Ben ships")
        .unwrap();

    h.worker.summarize_stopped(h.meeting_id);
    drain(&h);

    assert!(h.events.try_recv().is_err());
    assert_eq!(h.store.latest_summary(h.meeting_id).unwrap(), Some(edited));
}

#[test]
fn a_mark_changes_nothing_that_a_summary_or_chat_sends_to_the_model() {
    let sent_with = |marked: bool| {
        let h = harness(None, true);
        if marked {
            h.store.insert_mark(h.meeting_id, 3_000).unwrap();
        }
        h.worker.summarize(&h.store, h.meeting_id, true).unwrap();
        done(&h.events);
        h.worker
            .ask(&h.store, h.meeting_id, "When do we ship?")
            .unwrap();
        while !matches!(
            h.chat.recv_timeout(Duration::from_secs(5)).unwrap(),
            ChatEvent::Done { .. } | ChatEvent::Failed { .. }
        ) {}
        let requests = h.requests.lock().unwrap().clone();
        let systems = h.systems.lock().unwrap().clone();
        (requests, systems)
    };

    let unmarked = sent_with(false);

    assert!(unmarked.0.len() >= 2);
    assert_eq!(sent_with(true), unmarked);
}
