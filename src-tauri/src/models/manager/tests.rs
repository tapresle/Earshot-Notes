use super::*;
use crate::models::download::{Fetch, Fetched, download};
use crate::models::sha256_file;
use crate::store::{ModelRecord, Store};
use std::io::{self, Read};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

struct GatedServer {
    data: Vec<u8>,
    gate: Mutex<Option<mpsc::Receiver<()>>>,
}

struct GatedReader {
    inner: io::Cursor<Vec<u8>>,
    gate: Option<mpsc::Receiver<()>>,
}

impl Read for GatedReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(gate) = self.gate.take() {
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        self.inner.read(buf)
    }
}

impl Fetch for GatedServer {
    fn fetch(&self, _url: &str, _offset: u64) -> io::Result<Fetched> {
        Ok(Fetched {
            body: Box::new(GatedReader {
                inner: io::Cursor::new(self.data.clone()),
                gate: self.gate.lock().unwrap().take(),
            }),
            resumed: false,
            close: None,
        })
    }
}

fn known(data: &[u8]) -> &'static KnownModel {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    std::fs::write(&path, data).unwrap();
    Box::leak(Box::new(KnownModel {
        id: "test-model",
        display_name: "Test",
        file_name: "test.gguf",
        quantization: "Q4_K_M",
        repo: "example/test",
        revision: "abc",
        sha256: Box::leak(sha256_file(&path).unwrap().into_boxed_str()),
        size_bytes: data.len() as u64,
        version: "v1",
        min_runtime: "0.1.158",
        description: "Test model.",
        context_limit: 4096,
    }))
}

fn summary_job(
    model: &'static KnownModel,
    dir: PathBuf,
    store: Arc<Store>,
    server: Arc<GatedServer>,
) -> Job<ModelRecord> {
    Box::new(move |cancel, progress| {
        download(model, &dir, &store, server.as_ref(), cancel, progress)
    })
}

fn collect() -> (
    EventSink<ModelRecord>,
    mpsc::Receiver<DownloadEvent<ModelRecord>>,
) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    (Arc::new(move |e| tx.lock().unwrap().send(e).unwrap()), rx)
}

fn until_finished(
    events: &mpsc::Receiver<DownloadEvent<ModelRecord>>,
) -> DownloadEvent<ModelRecord> {
    loop {
        match events.recv_timeout(Duration::from_secs(5)).unwrap() {
            DownloadEvent::Progress { .. } => continue,
            finished => return finished,
        }
    }
}

#[test]
fn downloads_in_the_background_and_reports_progress() {
    let data = vec![7u8; 100_000];
    let (release, gate) = mpsc::channel();
    let server = Arc::new(GatedServer {
        data: data.clone(),
        gate: Mutex::new(Some(gate)),
    });
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::open_in_memory().unwrap());
    let downloads = Downloads::default();
    let (sink, events) = collect();
    let model = known(&data);

    let job = || {
        summary_job(
            model,
            dir.path().to_path_buf(),
            store.clone(),
            server.clone(),
        )
    };
    downloads.start(model, job(), sink.clone()).unwrap();

    assert_eq!(
        downloads.status(),
        Some((
            "test-model".to_owned(),
            Phase::Downloading {
                received: 0,
                total: 100_000
            }
        ))
    );
    assert!(matches!(
        downloads.start(model, job(), sink),
        Err(StartError::Busy(id)) if id == "test-model"
    ));

    release.send(()).unwrap();
    let DownloadEvent::Done(model) = until_finished(&events) else {
        panic!("expected Done");
    };
    assert_eq!(model.id, "test-model");
    assert_eq!(downloads.status(), None);
    assert_eq!(store.selected_model().unwrap(), Some(model));
}

#[test]
fn cancels_a_running_download() {
    let data = vec![7u8; 100_000];
    let (release, gate) = mpsc::channel();
    let server = Arc::new(GatedServer {
        data: data.clone(),
        gate: Mutex::new(Some(gate)),
    });
    let dir = tempfile::tempdir().unwrap();
    let downloads = Downloads::default();
    let (sink, events) = collect();
    let model = known(&data);
    let store = Arc::new(Store::open_in_memory().unwrap());
    downloads
        .start(
            model,
            summary_job(model, dir.path().to_path_buf(), store, server),
            sink,
        )
        .unwrap();

    assert!(downloads.cancel());
    release.send(()).unwrap();

    assert!(matches!(
        until_finished(&events),
        DownloadEvent::Failed {
            cancelled: true,
            ..
        }
    ));
    assert!(!downloads.cancel());
}
