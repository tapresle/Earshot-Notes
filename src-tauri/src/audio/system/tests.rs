use super::*;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;

type Slot = Arc<Mutex<Option<OnSamples>>>;
type Start = Result<(u32, u16), String>;
type Stopped = Arc<Mutex<Vec<&'static str>>>;

#[derive(Clone, Default)]
struct FakeTaps {
    taps: Arc<Mutex<Vec<Slot>>>,
    running: Arc<AtomicUsize>,
    script: Arc<Mutex<Vec<Start>>>,
    stopped: Stopped,
}

struct FakeTap {
    slot: Slot,
    running: Arc<AtomicUsize>,
    stopped: Stopped,
}

impl Drop for FakeTap {
    fn drop(&mut self) {
        self.slot.lock().unwrap().take();
        self.running.fetch_sub(1, Ordering::SeqCst);
        self.stopped.lock().unwrap().push("tap");
    }
}

impl TapStarter for FakeTaps {
    fn start(&mut self, on_samples: OnSamples) -> Result<(Box<dyn Send>, Format), String> {
        let (rate, channels) = self.script.lock().unwrap().remove(0)?;
        let slot = Arc::new(Mutex::new(Some(on_samples)));
        self.taps.lock().unwrap().push(slot.clone());
        self.running.fetch_add(1, Ordering::SeqCst);
        let format = Format {
            sample_rate: rate,
            tap_sample_rate: rate,
            channels,
            device_name: format!("Device {}", self.taps.lock().unwrap().len()),
        };
        let tap = FakeTap {
            slot,
            running: self.running.clone(),
            stopped: self.stopped.clone(),
        };
        Ok((Box::new(tap), format))
    }
}

impl FakeTaps {
    fn scripted(script: Vec<Start>) -> Self {
        let taps = FakeTaps::default();
        *taps.script.lock().unwrap() = script;
        taps
    }

    fn started(&self) -> usize {
        self.taps.lock().unwrap().len()
    }

    fn deliver(&self, index: usize, samples: &[f32], rate: u32) {
        let slot = self.taps.lock().unwrap()[index].clone();
        let mut callback = slot.lock().unwrap();
        (callback.as_mut().expect("that tap was stopped"))(samples, rate);
    }

    fn wait_for_starts(&self, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.started() < count {
            assert!(
                Instant::now() < deadline,
                "only {} taps started",
                self.started()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }
}

#[derive(Clone, Default)]
struct FakeWatch {
    on_change: Arc<Mutex<Option<OnChange>>>,
    watching: Arc<AtomicUsize>,
    stopped: Stopped,
}

struct WatchHandle(FakeWatch);

impl Drop for WatchHandle {
    fn drop(&mut self) {
        self.0.on_change.lock().unwrap().take();
        self.0.watching.fetch_sub(1, Ordering::SeqCst);
        self.0.stopped.lock().unwrap().push("watcher");
    }
}

impl FakeWatch {
    fn starter(&self) -> WatchStarter {
        let this = self.clone();
        Box::new(move |on_change| {
            *this.on_change.lock().unwrap() = Some(on_change);
            this.watching.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(WatchHandle(this.clone())) as Box<dyn Send>)
        })
    }

    fn change(&self) {
        (self.on_change.lock().unwrap().as_ref().unwrap())();
    }
}

fn collect_issues() -> (ErrorSink, Arc<Mutex<Vec<String>>>) {
    let issues = Arc::new(Mutex::new(Vec::new()));
    let sink = issues.clone();
    (
        Arc::new(move |message| sink.lock().unwrap().push(message)),
        issues,
    )
}

fn follow(
    taps: &FakeTaps,
    watch: &FakeWatch,
) -> (SystemCapture, Receiver<Buffer>, Arc<Mutex<Vec<String>>>) {
    let (frames, received) = sync_channel(64);
    let (sink, issues) = collect_issues();
    let (capture, format) = start_following(taps.clone(), watch.starter(), frames, sink).unwrap();
    assert_eq!(
        format,
        CaptureFormat {
            sample_rate: 48_000,
            channels: 2
        }
    );
    (capture, received, issues)
}

#[test]
fn moves_to_the_new_output_device_and_fills_the_gap_with_silence() {
    let taps = FakeTaps::scripted(vec![Ok((48_000, 2)), Ok((24_000, 2))]);
    let watch = FakeWatch::default();
    let (capture, received, issues) = follow(&taps, &watch);
    taps.deliver(0, &[0.5; 960], 48_000);

    watch.change();
    watch.change();
    taps.wait_for_starts(2);
    taps.deliver(1, &[0.25; 480], 24_000);

    assert_eq!(
        taps.running.load(Ordering::SeqCst),
        1,
        "the old tap is stopped"
    );
    let old = received.recv().unwrap();
    assert_eq!((old.samples.len(), old.sample_rate), (960, 48_000));
    let gap = received.recv().unwrap();
    assert_eq!(gap.sample_rate, 24_000);
    assert!(gap.samples.iter().all(|&s| s == 0.0));
    let gap_ms = gap.samples.len() as u64 / 2 * 1000 / 24_000;
    assert!(
        (SETTLE.as_millis() as u64..2_000).contains(&gap_ms),
        "{gap_ms} ms"
    );
    let new = received.recv().unwrap();
    assert_eq!((new.samples[0], new.sample_rate), (0.25, 24_000));
    assert_eq!(taps.started(), 2, "two notifications rebuild once");
    assert!(issues.lock().unwrap().is_empty());
    drop(capture);
}

#[test]
fn reports_an_issue_when_capture_cant_move_and_recovers_on_the_next_change() {
    let taps = FakeTaps::scripted(vec![
        Ok((48_000, 2)),
        Err("Couldn't create the capture device (OSStatus 1)".into()),
        Ok((48_000, 2)),
    ]);
    let watch = FakeWatch::default();
    let (_capture, received, issues) = follow(&taps, &watch);

    watch.change();
    let deadline = Instant::now() + Duration::from_secs(5);
    while issues.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "no issue reported");
        thread::sleep(Duration::from_millis(10));
    }
    let issue = issues.lock().unwrap()[0].clone();
    assert!(
        issue.contains("so Meeting Participants stopped transcribing"),
        "{issue}"
    );
    assert!(!issue.ends_with('.'), "the UI adds the period: {issue}");
    assert!(issue.contains("OSStatus 1"), "{issue}");
    assert_eq!(taps.running.load(Ordering::SeqCst), 0);

    watch.change();
    taps.wait_for_starts(2);
    taps.deliver(1, &[0.1; 96], 48_000);
    assert_eq!(received.recv().unwrap().sample_rate, 48_000);
}

#[test]
fn refuses_a_new_device_with_a_different_channel_layout() {
    let taps = FakeTaps::scripted(vec![Ok((48_000, 2)), Ok((48_000, 1))]);
    let watch = FakeWatch::default();
    let (_capture, _received, issues) = follow(&taps, &watch);

    watch.change();
    taps.wait_for_starts(2);
    let deadline = Instant::now() + Duration::from_secs(5);
    while issues.lock().unwrap().is_empty() {
        assert!(Instant::now() < deadline, "no issue reported");
        thread::sleep(Duration::from_millis(10));
    }

    assert!(issues.lock().unwrap()[0].contains("1 channels instead of 2"));
    assert_eq!(taps.running.load(Ordering::SeqCst), 0);
}

#[test]
fn stopping_stops_watching_and_the_tap_and_closes_the_stream() {
    let taps = FakeTaps::scripted(vec![Ok((48_000, 2))]);
    let watch = FakeWatch::default();
    let (capture, received, _issues) = follow(&taps, &watch);
    assert_eq!(watch.watching.load(Ordering::SeqCst), 1);

    drop(capture);

    assert_eq!(watch.watching.load(Ordering::SeqCst), 0);
    assert_eq!(taps.running.load(Ordering::SeqCst), 0);
    assert!(received.recv().is_err());
}

#[test]
fn stopping_stops_watching_before_the_tap() {
    let taps = FakeTaps::scripted(vec![Ok((48_000, 2))]);
    let watch = FakeWatch {
        stopped: taps.stopped.clone(),
        ..FakeWatch::default()
    };
    let (capture, _received, _issues) = follow(&taps, &watch);

    let (done, finished) = std::sync::mpsc::channel();
    thread::spawn(move || {
        drop(capture);
        let _ = done.send(());
    });

    assert!(
        finished.recv_timeout(Duration::from_secs(5)).is_ok(),
        "stopping never finished after {:?}",
        taps.stopped.lock().unwrap()
    );
    assert_eq!(*taps.stopped.lock().unwrap(), ["watcher", "tap"]);
}

#[test]
fn keeps_capturing_when_the_device_watcher_cant_start() {
    let taps = FakeTaps::scripted(vec![Ok((48_000, 2))]);
    let (frames, received) = sync_channel(4);
    let (sink, _issues) = collect_issues();
    let watch: WatchStarter = Box::new(|_| Err("no watching".into()));

    let (capture, _) = start_following(taps.clone(), watch, frames, sink).unwrap();
    taps.deliver(0, &[0.3; 96], 48_000);

    assert_eq!(received.recv().unwrap().samples.len(), 96);
    drop(capture);
}

fn never_asked() -> Option<bool> {
    panic!("shouldn't ask");
}

#[test]
fn starts_when_allowed_or_unknown() {
    assert!(check_access(Some(Permission::Authorized), never_asked).is_ok());
    assert!(check_access(None, never_asked).is_ok());
}

#[test]
fn asks_when_undecided_and_follows_the_answer() {
    assert!(check_access(Some(Permission::NotDetermined), || Some(true)).is_ok());
    assert!(matches!(
        check_access(Some(Permission::NotDetermined), || Some(false)),
        Err(CaptureError::SystemAudioPermissionDenied)
    ));
    assert!(check_access(Some(Permission::NotDetermined), || None).is_ok());
}

#[test]
fn refuses_when_denied_or_restricted() {
    for status in [Permission::Denied, Permission::Restricted] {
        assert!(matches!(
            check_access(Some(status), never_asked),
            Err(CaptureError::SystemAudioPermissionDenied)
        ));
    }
}
