use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use super::{KnownModel, file_place, sha256_file};
use crate::store::{ModelRecord, Store, StoreError};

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
    let part = fetch_verified_part(model, models_dir, fetch, cancel, on_progress)?;
    let _saving = file_place::save_alone();
    let dest = file_place::for_download(model, models_dir, store)?;
    std::fs::rename(&part, &dest)?;

    Ok(store.save_model_keeping_selection(&model.record(&dest))?)
}

pub fn fetch_verified(
    model: &KnownModel,
    models_dir: &Path,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Phase),
) -> Result<PathBuf, DownloadError> {
    let part = fetch_verified_part(model, models_dir, fetch, cancel, on_progress)?;
    let dest = models_dir.join(model.file_name);
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}

fn fetch_verified_part(
    model: &KnownModel,
    models_dir: &Path,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(Phase),
) -> Result<PathBuf, DownloadError> {
    std::fs::create_dir_all(models_dir)?;
    let part = partial_path(&models_dir.join(model.file_name));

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
    Ok(part)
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
mod tests;
