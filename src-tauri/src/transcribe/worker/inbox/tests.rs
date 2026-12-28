use super::*;
use crate::chunker::Speech;
use crate::transcribe::worker::Engine;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

fn inbox() -> (Sender<Message>, Inbox) {
    let (sender, receiver) = mpsc::channel();
    (sender, Inbox::new(receiver))
}

fn job(source: Source, start_ms: i64) -> Job {
    Job {
        meeting_id: 1,
        source,
        start_ms,
        end_ms: start_ms + 1000,
        samples: Vec::new(),
        speech: Speech {
            ms: 1000,
            margin: 10.0,
        },
        keywords: None,
        engine: Engine::Whistle,
    }
}

fn segment(source: Source, start_ms: i64) -> Message {
    Message::Request(Request::Segment(job(source, start_ms)))
}

fn preview(source: Source, start_ms: i64) -> (Message, Arc<AtomicBool>) {
    let pending = Arc::new(AtomicBool::new(true));
    let message = Message::Request(Request::Preview {
        job: job(source, start_ms),
        pending: pending.clone(),
    });
    (message, pending)
}

#[test]
fn a_segment_that_arrives_during_its_preview_closes_it_and_is_still_delivered() {
    let (sender, mut inbox) = inbox();
    let running = AtomicBool::new(false);
    sender.send(preview(Source::Me, 0).0).unwrap();
    assert!(matches!(inbox.next(&running), Next::Preview(..)));
    assert!(!inbox.closes(Source::Me));

    sender.send(segment(Source::Me, 0)).unwrap();

    assert!(inbox.closes(Source::Me));
    assert!(!inbox.closes(Source::Them));
    let Next::Message(Message::Request(Request::Segment(delivered))) = inbox.next(&running) else {
        panic!("expected the segment");
    };
    assert_eq!(delivered.start_ms, 0);
}

#[test]
fn a_shutdown_drops_a_waiting_preview_and_clears_its_flag() {
    let (sender, mut inbox) = inbox();
    let (message, pending) = preview(Source::Me, 0);
    sender.send(message).unwrap();
    sender.send(Message::UnloadWhisper).unwrap();
    let shutting_down = AtomicBool::new(false);
    assert!(matches!(
        inbox.next(&shutting_down),
        Next::Message(Message::UnloadWhisper)
    ));
    let (done, _confirmed) = mpsc::channel();

    shutting_down.store(true, Ordering::Release);
    std::thread::scope(|scope| {
        let next = scope.spawn(|| inbox.next(&shutting_down));
        let deadline = Instant::now() + Duration::from_secs(5);
        while pending.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::yield_now();
        }
        sender.send(Message::Shutdown(done)).unwrap();
        assert!(matches!(
            next.join().unwrap(),
            Next::Message(Message::Shutdown(_))
        ));
    });
    assert!(!pending.load(Ordering::Acquire));
}
