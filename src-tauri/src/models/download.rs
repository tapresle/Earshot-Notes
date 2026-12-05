use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::{KnownModel, sha256_file};
use crate::store::{ModelRecord, ModelSource, Store, StoreError};

pub struct Fetched {
    pub body: Box<dyn Read + Send>,
    pub resumed: bool,
    pub close: Option<Box<dyn FnOnce() + Send>>,
}

pub trait Fetch: Send + Sync {
    fn fetch(&self, url: &str, offset: u64) -> io::Result<Fetched>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "phase")]
pub enum Phase {
    Downloading { received: u64, total: u64 },
    Verifying,
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("the download was cancelled")]
    Cancelled,
    #[error("there isn't enough free disk space for this model")]
    DiskFull,
    #[error("the downloaded file didn't match its checksum, so it was deleted. Try again")]
    Corrupt,
    #[error("the download failed: {0}")]
    Network(String),
    #[error("couldn't save the model: {0}")]
    Io(io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<io::Error> for DownloadError {
    fn from(error: io::Error) -> Self {
        if error.kind() == io::ErrorKind::StorageFull {
            DownloadError::DiskFull
        } else {
            DownloadError::Io(error)
        }
    }
}

const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

const CANCEL_POLL: Duration = Duration::from_millis(200);

const STALL_LIMIT: Duration = Duration::from_secs(60);

pub fn download(
    model: &KnownModel,
    models_dir: &Path,
    store: &Store,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Phase),
) -> Result<ModelRecord, DownloadError> {
    if let Some(existing) = store.model_by_sha256(model.sha256)? {
        return Ok(existing);
    }
    let dest = fetch_verified(model, models_dir, fetch, cancel, on_progress)?;

    Ok(store.add_model_keeping_selection(&ModelRecord {
        id: model.id.to_owned(),
        display_name: model.display_name.to_owned(),
        file_path: dest.to_string_lossy().into_owned(),
        size_bytes: model.size_bytes as i64,
        sha256: model.sha256.to_owned(),
        source: ModelSource::Download,
        source_url: Some(model.url()),
        version: Some(model.version.to_owned()),
        min_runtime: Some(model.min_runtime.to_owned()),
        added_at: 0,
    })?)
}

pub fn fetch_verified(
    model: &KnownModel,
    models_dir: &Path,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Phase),
) -> Result<PathBuf, DownloadError> {
    std::fs::create_dir_all(models_dir)?;
    let dest = models_dir.join(model.file_name);
    let part = partial_path(&dest);

    let offset = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if offset < model.size_bytes {
        fetch_into(
            model,
            &part,
            offset,
            fetch,
            cancel,
            STALL_LIMIT,
            on_progress,
        )?;
    }

    on_progress(Phase::Verifying);
    let size = std::fs::metadata(&part)?.len();
    if size != model.size_bytes || sha256_file(&part)? != model.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(DownloadError::Corrupt);
    }
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}

pub fn partial_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

fn fetch_into(
    model: &KnownModel,
    part: &Path,
    offset: u64,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    stall_limit: Duration,
    on_progress: &mut dyn FnMut(Phase),
) -> Result<(), DownloadError> {
    let fetched = fetch
        .fetch(&model.url(), offset)
        .map_err(|e| DownloadError::Network(e.to_string()))?;
    let (mut file, mut received) = if fetched.resumed && offset > 0 {
        (OpenOptions::new().append(true).open(part)?, offset)
    } else {
        (File::create(part)?, 0)
    };
    let chunks = read_in_background(fetched.body)?;
    let close = fetched.close;
    let mut last_report = Instant::now() - PROGRESS_INTERVAL;
    let mut last_data = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            if let Some(close) = close {
                close();
            }
            file.flush()?;
            return Err(DownloadError::Cancelled);
        }
        let chunk = match chunks.recv_timeout(CANCEL_POLL) {
            Ok(Ok(chunk)) => chunk,
            Ok(Err(error)) if error.kind() == io::ErrorKind::TimedOut => {
                return Err(stalled(stall_limit));
            }
            Ok(Err(error)) => return Err(DownloadError::Network(error.to_string())),
            Err(RecvTimeoutError::Timeout) => {
                if last_data.elapsed() >= stall_limit {
                    file.flush()?;
                    return Err(stalled(stall_limit));
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(DownloadError::Network(
                    "the download stopped unexpectedly".into(),
                ));
            }
        };
        if chunk.is_empty() {
            break;
        }
        last_data = Instant::now();
        file.write_all(&chunk)?;
        received += chunk.len() as u64;
        if last_report.elapsed() >= PROGRESS_INTERVAL {
            on_progress(Phase::Downloading {
                received,
                total: model.size_bytes,
            });
            last_report = Instant::now();
        }
    }
    file.flush()?;
    on_progress(Phase::Downloading {
        received,
        total: model.size_bytes,
    });
    Ok(())
}

fn stalled(stall_limit: Duration) -> DownloadError {
    DownloadError::Network(format!(
        "the server sent nothing for {} seconds",
        stall_limit.as_secs()
    ))
}

fn read_in_background(mut body: Box<dyn Read + Send>) -> io::Result<Receiver<io::Result<Vec<u8>>>> {
    let (sender, receiver) = mpsc::sync_channel(4);
    std::thread::Builder::new()
        .name("model-download".into())
        .spawn(move || {
            let mut buffer = vec![0u8; 1 << 20];
            loop {
                let chunk = match body.read(&mut buffer) {
                    Ok(read) => Ok(buffer[..read].to_vec()),
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => Err(error),
                };
                let more = matches!(&chunk, Ok(bytes) if !bytes.is_empty());
                if sender.send(chunk).is_err() || !more {
                    break;
                }
            }
        })?;
    Ok(receiver)
}

pub struct HttpFetch {
    config: ureq::config::Config,
}

impl HttpFetch {
    fn with_stall_limit(stall_limit: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_per_read(Some(stall_limit))
            .http_status_as_error(false)
            .build();
        Self { config }
    }
}

impl Default for HttpFetch {
    fn default() -> Self {
        Self::with_stall_limit(STALL_LIMIT)
    }
}

impl Fetch for HttpFetch {
    fn fetch(&self, url: &str, offset: u64) -> io::Result<Fetched> {
        let agent = ureq::Agent::new_with_config(self.config.clone());
        let mut request = agent.get(url);
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }
        let response = request.call().map_err(io::Error::other)?;
        let status = response.status().as_u16();
        if !(status == 200 || status == 206) {
            return Err(io::Error::other(format!(
                "the server answered HTTP {status}"
            )));
        }
        Ok(Fetched {
            resumed: status == 206,
            body: Box::new(HttpBody(response.into_body().into_reader())),
            close: Some(Box::new(move || agent.shutdown())),
        })
    }
}

struct HttpBody(ureq::BodyReader<'static>);

impl Read for HttpBody {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf).map_err(|error| {
            match error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<ureq::Error>())
            {
                Some(ureq::Error::Timeout(_)) => io::Error::new(io::ErrorKind::TimedOut, error),
                _ => error,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeServer {
        data: Vec<u8>,
        honor_range: bool,
        fail_after: Option<usize>,
        requests: Mutex<Vec<u64>>,
    }

    impl FakeServer {
        fn new(data: &[u8]) -> Self {
            Self {
                data: data.to_vec(),
                honor_range: true,
                fail_after: None,
                requests: Mutex::default(),
            }
        }
    }

    struct FailingReader {
        inner: io::Cursor<Vec<u8>>,
        remaining: usize,
    }

    impl Read for FailingReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionReset,
                    "connection reset",
                ));
            }
            let limit = buf.len().min(self.remaining);
            let read = self.inner.read(&mut buf[..limit])?;
            self.remaining -= read;
            Ok(read)
        }
    }

    impl Fetch for FakeServer {
        fn fetch(&self, _url: &str, offset: u64) -> io::Result<Fetched> {
            self.requests.lock().unwrap().push(offset);
            let start = if self.honor_range { offset as usize } else { 0 };
            let bytes = self.data[start..].to_vec();
            let body: Box<dyn Read + Send> = match self.fail_after {
                Some(n) => Box::new(FailingReader {
                    inner: io::Cursor::new(bytes),
                    remaining: n,
                }),
                None => Box::new(io::Cursor::new(bytes)),
            };
            Ok(Fetched {
                body,
                resumed: self.honor_range && offset > 0,
                close: None,
            })
        }
    }

    fn model_for(data: &[u8]) -> KnownModel {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, data).unwrap();
        KnownModel {
            id: "test-model",
            display_name: "Test model",
            file_name: "test.gguf",
            quantization: "Q4_K_M",
            repo: "example/test",
            revision: "abc",
            sha256: Box::leak(sha256_file(&path).unwrap().into_boxed_str()),
            size_bytes: data.len() as u64,
            version: "test v1",
            min_runtime: "0.1.158",
            description: "Test model.",
            context_limit: 4096,
        }
    }

    fn data(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    fn run(
        model: &KnownModel,
        dir: &Path,
        store: &Store,
        server: &FakeServer,
    ) -> (Result<ModelRecord, DownloadError>, Vec<Phase>) {
        let mut phases = Vec::new();
        let result = download(
            model,
            dir,
            store,
            server,
            &AtomicBool::new(false),
            &mut |p| phases.push(p),
        );
        (result, phases)
    }

    #[test]
    fn downloads_verifies_records_and_selects_a_first_model() {
        let bytes = data(3_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();

        let (result, phases) = run(&model, dir.path(), &store, &FakeServer::new(&bytes));

        let record = result.unwrap();
        assert_eq!(std::fs::read(&record.file_path).unwrap(), bytes);
        assert_eq!(record.source, ModelSource::Download);
        assert_eq!(record.version.as_deref(), Some("test v1"));
        assert_eq!(record.source_url, Some(model.url()));
        assert_eq!(store.selected_model().unwrap(), Some(record));
        assert!(!partial_path(&dir.path().join("test.gguf")).exists());
        assert_eq!(
            phases[phases.len() - 2..],
            [
                Phase::Downloading {
                    received: 3_000_000,
                    total: 3_000_000
                },
                Phase::Verifying
            ]
        );
    }

    fn installed(store: &Store, id: &str) -> ModelRecord {
        store
            .add_model(&ModelRecord {
                id: id.into(),
                display_name: id.into(),
                file_path: format!("/models/{id}.gguf"),
                size_bytes: 1,
                sha256: id.repeat(64)[..64].into(),
                source: ModelSource::Import,
                source_url: None,
                version: None,
                min_runtime: None,
                added_at: 0,
            })
            .unwrap()
    }

    #[test]
    fn keeps_the_selected_model_when_another_downloads() {
        let bytes = data(1_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        installed(&store, "a");
        let selected = installed(&store, "b");
        store.select_model(&selected.id).unwrap();

        run(&model, dir.path(), &store, &FakeServer::new(&bytes))
            .0
            .unwrap();

        assert_eq!(store.selected_model().unwrap(), Some(selected));
    }

    #[test]
    fn keeps_the_only_model_in_use_even_without_an_explicit_selection() {
        let bytes = data(1_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let existing = installed(&store, "a");

        run(&model, dir.path(), &store, &FakeServer::new(&bytes))
            .0
            .unwrap();

        assert_eq!(store.selected_model().unwrap(), Some(existing));
    }

    #[test]
    fn keeps_the_partial_file_after_a_network_failure_and_resumes() {
        let bytes = data(3_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let mut flaky = FakeServer::new(&bytes);
        flaky.fail_after = Some(1_200_000);

        let (first, _) = run(&model, dir.path(), &store, &flaky);
        assert!(matches!(first, Err(DownloadError::Network(_))), "{first:?}");
        let part = partial_path(&dir.path().join("test.gguf"));
        assert_eq!(std::fs::metadata(&part).unwrap().len(), 1_200_000);

        let server = FakeServer::new(&bytes);
        let (second, _) = run(&model, dir.path(), &store, &server);

        assert_eq!(std::fs::read(second.unwrap().file_path).unwrap(), bytes);
        assert_eq!(*server.requests.lock().unwrap(), vec![1_200_000]);
    }

    #[test]
    fn starts_over_when_the_server_ignores_the_range() {
        let bytes = data(2_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        std::fs::create_dir_all(dir.path()).unwrap();
        std::fs::write(
            partial_path(&dir.path().join("test.gguf")),
            &bytes[..500_000],
        )
        .unwrap();
        let mut server = FakeServer::new(&bytes);
        server.honor_range = false;

        let (result, _) = run(&model, dir.path(), &store, &server);

        assert_eq!(std::fs::read(result.unwrap().file_path).unwrap(), bytes);
    }

    #[test]
    fn deletes_a_download_that_fails_verification() {
        let bytes = data(1_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let mut tampered = bytes.clone();
        tampered[500] ^= 0xFF;

        let (result, phases) = run(&model, dir.path(), &store, &FakeServer::new(&tampered));

        assert!(matches!(result, Err(DownloadError::Corrupt)));
        assert_eq!(phases.last(), Some(&Phase::Verifying));
        assert!(!partial_path(&dir.path().join("test.gguf")).exists());
        assert!(!dir.path().join("test.gguf").exists());
        assert!(store.list_models().unwrap().is_empty());
    }

    #[test]
    fn stops_when_cancelled_and_keeps_the_partial_file() {
        let bytes = data(3_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let cancel = AtomicBool::new(false);

        let result = download(
            &model,
            dir.path(),
            &store,
            &FakeServer::new(&bytes),
            &cancel,
            &mut |phase| {
                if matches!(phase, Phase::Downloading { received, .. } if received > 0) {
                    cancel.store(true, Ordering::Relaxed);
                }
            },
        );

        assert!(matches!(result, Err(DownloadError::Cancelled)));
        assert!(partial_path(&dir.path().join("test.gguf")).exists());
        assert!(store.list_models().unwrap().is_empty());
    }

    struct LocalHttp {
        url: String,
        http: HttpFetch,
    }

    impl LocalHttp {
        fn new(listener: &std::net::TcpListener, http: HttpFetch) -> Self {
            Self {
                url: format!("http://{}/test.gguf", listener.local_addr().unwrap()),
                http,
            }
        }
    }

    impl Fetch for LocalHttp {
        fn fetch(&self, _url: &str, offset: u64) -> io::Result<Fetched> {
            self.http.fetch(&self.url, offset)
        }
    }

    fn send_part_of(
        listener: std::net::TcpListener,
        bytes: &[u8],
        sent: usize,
    ) -> std::net::TcpStream {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut byte = [0u8; 1];
        while !request.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            request.push(byte[0]);
        }
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream.write_all(&bytes[..sent]).unwrap();
        stream.flush().unwrap();
        stream
    }

    #[test]
    fn cancel_closes_a_stalled_http_download_and_keeps_the_partial_file() {
        let bytes = data(3_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        let part = partial_path(&dir.path().join("test.gguf"));
        let sent = 200_000;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let fetch = LocalHttp::new(&listener, HttpFetch::default());
        let server = std::thread::spawn({
            let bytes = bytes.clone();
            move || {
                let mut stream = send_part_of(listener, &bytes, sent);
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let read = stream.read(&mut [0u8; 1]);
                (read, Instant::now())
            }
        });
        let cancel = AtomicBool::new(false);

        let (result, cancelled_at, cancel_took) = std::thread::scope(|scope| {
            let canceller = scope.spawn(|| {
                let deadline = Instant::now() + Duration::from_secs(10);
                while std::fs::metadata(&part).map_or(0, |m| m.len()) < sent as u64 {
                    assert!(Instant::now() < deadline, "the first bytes never arrived");
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(Duration::from_millis(500));
                cancel.store(true, Ordering::Relaxed);
                Instant::now()
            });
            let result = download(&model, dir.path(), &store, &fetch, &cancel, &mut |_| {});
            let finished = Instant::now();
            let cancelled_at = canceller.join().unwrap();
            (result, cancelled_at, finished - cancelled_at)
        });
        let (client_closed, closed_at) = server.join().unwrap();

        assert!(
            matches!(result, Err(DownloadError::Cancelled)),
            "{result:?}"
        );
        assert!(
            cancel_took < Duration::from_secs(2),
            "cancelling took {cancel_took:?}"
        );
        assert!(
            matches!(client_closed, Ok(0)),
            "the connection stayed open after the cancel: {client_closed:?}"
        );
        assert!(
            closed_at.saturating_duration_since(cancelled_at) < Duration::from_secs(2),
            "the connection closed {:?} after the cancel",
            closed_at.saturating_duration_since(cancelled_at)
        );
        assert_eq!(std::fs::metadata(&part).unwrap().len(), sent as u64);
        assert!(store.list_models().unwrap().is_empty());
    }

    struct StallingReader {
        data: io::Cursor<Vec<u8>>,
        release: Receiver<()>,
    }

    impl Read for StallingReader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let read = self.data.read(buf)?;
            if read > 0 {
                return Ok(read);
            }
            let _ = self.release.recv();
            Err(io::ErrorKind::ConnectionAborted.into())
        }
    }

    struct StallingServer(Mutex<Option<StallingReader>>);

    impl Fetch for StallingServer {
        fn fetch(&self, _url: &str, _offset: u64) -> io::Result<Fetched> {
            Ok(Fetched {
                body: Box::new(self.0.lock().unwrap().take().unwrap()),
                resumed: false,
                close: None,
            })
        }
    }

    #[test]
    fn fails_when_the_server_stops_sending_and_keeps_the_partial_file() {
        let bytes = data(1_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let part = partial_path(&dir.path().join("test.gguf"));
        let (release, released) = mpsc::channel();
        let server = StallingServer(Mutex::new(Some(StallingReader {
            data: io::Cursor::new(bytes[..300_000].to_vec()),
            release: released,
        })));

        let started = Instant::now();
        let result = fetch_into(
            &model,
            &part,
            0,
            &server,
            &AtomicBool::new(false),
            Duration::from_millis(500),
            &mut |_| {},
        );
        let took = started.elapsed();
        drop(release);

        assert!(
            matches!(&result, Err(DownloadError::Network(message)) if message.contains("sent nothing")),
            "{result:?}"
        );
        assert!(took < Duration::from_secs(2), "giving up took {took:?}");
        assert_eq!(std::fs::metadata(&part).unwrap().len(), 300_000);
    }

    #[test]
    fn a_stalled_http_download_fails_and_closes_its_connection() {
        let bytes = data(1_000_000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let part = partial_path(&dir.path().join("test.gguf"));
        let sent = 300_000;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let fetch = LocalHttp::new(
            &listener,
            HttpFetch::with_stall_limit(Duration::from_millis(500)),
        );
        let server = std::thread::spawn({
            let bytes = bytes.clone();
            move || {
                let mut stream = send_part_of(listener, &bytes, sent);
                stream
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                stream.read(&mut [0u8; 1])
            }
        });

        let result = fetch_into(
            &model,
            &part,
            0,
            &fetch,
            &AtomicBool::new(false),
            Duration::from_secs(10),
            &mut |_| {},
        );
        let client_closed = server.join().unwrap();

        assert!(
            matches!(&result, Err(DownloadError::Network(message)) if message.contains("sent nothing")),
            "{result:?}"
        );
        assert!(
            matches!(client_closed, Ok(0)),
            "the connection stayed open after the download gave up: {client_closed:?}"
        );
        assert_eq!(std::fs::metadata(&part).unwrap().len(), sent as u64);
    }

    #[test]
    fn reuses_a_model_that_is_already_installed() {
        let bytes = data(1000);
        let model = model_for(&bytes);
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open_in_memory().unwrap();
        run(&model, dir.path(), &store, &FakeServer::new(&bytes))
            .0
            .unwrap();
        let server = FakeServer::new(&bytes);

        let (again, _) = run(&model, dir.path(), &store, &server);

        assert!(again.is_ok());
        assert!(server.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn reports_a_full_disk_in_plain_words() {
        let error = DownloadError::from(io::Error::from(io::ErrorKind::StorageFull));

        assert_eq!(
            error.to_string(),
            "there isn't enough free disk space for this model"
        );
    }

    #[test]
    #[ignore = "needs the network"]
    fn resumes_from_hugging_face() {
        let local = std::fs::read("tests/models/smollm2-135m-instruct-q4_k_m.gguf").unwrap();
        let offset = local.len() as u64 - 1024;
        let url = "https://huggingface.co/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/09816acd5d99df7be770d85ea30822623dab342c/SmolLM2-135M-Instruct-Q4_K_M.gguf";

        let fetched = HttpFetch::default().fetch(url, offset).unwrap();
        let mut tail = Vec::new();
        fetched.body.take(4096).read_to_end(&mut tail).unwrap();

        assert!(
            fetched.resumed,
            "the CDN should honor the range after redirecting"
        );
        assert_eq!(tail, local[offset as usize..]);
    }
}
