use super::*;
use crate::store::ModelSource;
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

fn record(id: &str) -> ModelRecord {
    ModelRecord {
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
    }
}

fn installed(store: &Store, id: &str) -> ModelRecord {
    store.save_model(&record(id)).unwrap()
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

fn send_part_of(listener: std::net::TcpListener, bytes: &[u8], sent: usize) -> std::net::TcpStream {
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

fn imported(store: &Store, path: &Path, contents: &[u8]) -> ModelRecord {
    std::fs::write(path, contents).unwrap();
    store
        .save_model(&ModelRecord {
            file_path: path.to_string_lossy().into_owned(),
            ..record("imported")
        })
        .unwrap()
}

#[test]
fn a_download_keeps_an_imported_model_with_the_same_file_name() {
    let bytes = data(1000);
    let model = model_for(&bytes);
    let dir = tempfile::tempdir().unwrap();
    for name in ["test.gguf", "TEST.gguf"] {
        let store = Store::open_in_memory().unwrap();
        let import = imported(&store, &dir.path().join(name), b"imported");

        let downloaded = run(&model, dir.path(), &store, &FakeServer::new(&bytes))
            .0
            .unwrap();

        assert_eq!(std::fs::read(&import.file_path).unwrap(), b"imported");
        assert_eq!(std::fs::read(&downloaded.file_path).unwrap(), bytes);
        assert!(downloaded.file_path.ends_with("test-2.gguf"));
        assert_eq!(store.model_by_id("imported").unwrap(), Some(import));
    }
}

#[test]
fn a_download_keeps_a_model_that_was_saved_while_it_waited() {
    let bytes = data(1000);
    let model = model_for(&bytes);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let part = partial_path(&dir.path().join("test.gguf"));

    let (import, downloaded) = std::thread::scope(|scope| {
        let saving = file_place::save_alone();
        let download = scope.spawn(|| {
            run(&model, dir.path(), &store, &FakeServer::new(&bytes))
                .0
                .unwrap()
        });
        let started = Instant::now();
        while !part.exists() {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "no download started"
            );
            std::thread::yield_now();
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(part.exists(), "the download did not wait for its turn");
        let import = imported(&store, &dir.path().join("test.gguf"), b"imported");
        drop(saving);
        (import, download.join().unwrap())
    });

    assert_eq!(std::fs::read(&import.file_path).unwrap(), b"imported");
    assert_eq!(std::fs::read(&downloaded.file_path).unwrap(), bytes);
}

#[test]
fn a_download_never_takes_the_name_of_an_installed_model_whose_file_is_missing() {
    let bytes = data(1000);
    let model = model_for(&bytes);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let missing = imported(&store, &dir.path().join("test.gguf"), b"imported");
    std::fs::remove_file(&missing.file_path).unwrap();

    let downloaded = run(&model, dir.path(), &store, &FakeServer::new(&bytes))
        .0
        .unwrap();

    assert_ne!(downloaded.file_path, missing.file_path);
}

#[test]
fn a_download_replaces_a_file_that_no_model_uses() {
    let bytes = data(1000);
    let model = model_for(&bytes);
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let leftover = dir.path().join("test.gguf");
    std::fs::write(&leftover, b"leftover").unwrap();

    let downloaded = run(&model, dir.path(), &store, &FakeServer::new(&bytes))
        .0
        .unwrap();

    assert_eq!(Path::new(&downloaded.file_path), leftover);
    assert_eq!(std::fs::read(&leftover).unwrap(), bytes);
}

struct MovedPin {
    dir: tempfile::TempDir,
    store: Store,
    old: ModelRecord,
    old_bytes: Vec<u8>,
    new: KnownModel,
    new_bytes: Vec<u8>,
}

fn moved_pin() -> MovedPin {
    let (old_bytes, new_bytes) = (data(1000), data(2000));
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let old = run(
        &model_for(&old_bytes),
        dir.path(),
        &store,
        &FakeServer::new(&old_bytes),
    )
    .0
    .unwrap();
    installed(&store, "other");
    let new = KnownModel {
        version: "test v2",
        ..model_for(&new_bytes)
    };
    MovedPin {
        dir,
        store,
        old,
        old_bytes,
        new,
        new_bytes,
    }
}

#[test]
fn a_new_file_for_a_known_model_replaces_the_old_one() {
    let pin = moved_pin();
    let server = FakeServer::new(&pin.new_bytes);

    let saved = run(&pin.new, pin.dir.path(), &pin.store, &server)
        .0
        .unwrap();

    assert_eq!(saved.file_path, pin.old.file_path);
    assert_eq!(std::fs::read(&saved.file_path).unwrap(), pin.new_bytes);
    assert_eq!(saved.version.as_deref(), Some("test v2"));
    assert_eq!(pin.store.list_models().unwrap().len(), 2);
    assert_eq!(pin.store.selected_model().unwrap(), Some(saved));
}

#[test]
fn a_new_file_that_does_not_arrive_leaves_the_old_model_in_place() {
    let pin = moved_pin();
    let mut failing = FakeServer::new(&pin.new_bytes);
    failing.fail_after = Some(1500);
    let wrong_contents = FakeServer::new(&vec![7; pin.new_bytes.len()]);

    for server in [failing, wrong_contents] {
        let result = run(&pin.new, pin.dir.path(), &pin.store, &server).0;

        assert!(result.is_err());
        assert_eq!(std::fs::read(&pin.old.file_path).unwrap(), pin.old_bytes);
        assert_eq!(pin.store.selected_model().unwrap(), Some(pin.old.clone()));
    }
}

#[test]
fn a_cancelled_new_file_leaves_the_old_model_in_place() {
    let pin = moved_pin();

    let result = download(
        &pin.new,
        pin.dir.path(),
        &pin.store,
        &FakeServer::new(&pin.new_bytes),
        &AtomicBool::new(true),
        &mut |_| {},
    );

    assert!(matches!(result, Err(DownloadError::Cancelled)));
    assert_eq!(std::fs::read(&pin.old.file_path).unwrap(), pin.old_bytes);
    assert_eq!(pin.store.selected_model().unwrap(), Some(pin.old));
}

#[test]
fn a_model_found_by_its_file_name_always_gets_that_name() {
    let bytes = data(1000);
    let dir = tempfile::tempdir().unwrap();
    let usual = dir.path().join("test.gguf");
    std::fs::write(&usual, b"older").unwrap();

    let path = fetch_verified(
        &model_for(&bytes),
        dir.path(),
        &FakeServer::new(&bytes),
        &AtomicBool::new(false),
        &mut |_| {},
    )
    .unwrap();

    assert_eq!(path, usual);
    assert_eq!(std::fs::read(&usual).unwrap(), bytes);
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
