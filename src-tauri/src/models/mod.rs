pub mod download;
pub(crate) mod file_place;
pub(crate) mod found_file;
pub mod gguf;
pub mod manager;
pub mod transcription;
pub(crate) mod unfinished_copies;
pub mod usable;
pub mod voices;

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use self::usable::UnusableModel;
use crate::llm::generator::GenerateError;
use crate::llm::llama::MAX_CONTEXT;
use crate::store::{ModelRecord, ModelSource, Store, StoreError};

pub const RUNTIME_VERSION: &str = "0.1.161";

#[derive(Debug, Clone, PartialEq)]
pub struct KnownModel {
    pub id: &'static str,
    pub display_name: &'static str,
    pub file_name: &'static str,
    pub quantization: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub sha256: &'static str,
    pub size_bytes: u64,
    pub version: &'static str,
    pub min_runtime: &'static str,
    pub description: &'static str,
    pub context_limit: usize,
}

impl KnownModel {
    pub fn url(&self) -> String {
        format!(
            "https://huggingface.co/{}/resolve/{}/{}",
            self.repo, self.revision, self.file_name
        )
    }

    pub fn page_url(&self) -> String {
        format!("https://huggingface.co/{}", self.repo)
    }

    pub fn record(&self, path: &Path) -> ModelRecord {
        ModelRecord {
            id: self.id.to_owned(),
            display_name: self.display_name.to_owned(),
            file_path: path.to_string_lossy().into_owned(),
            size_bytes: self.size_bytes as i64,
            sha256: self.sha256.to_owned(),
            source: ModelSource::Download,
            source_url: Some(self.url()),
            version: Some(self.version.to_owned()),
            min_runtime: Some(self.min_runtime.to_owned()),
            added_at: 0,
        }
    }
}

pub const QWEN_3_5_4B: KnownModel = KnownModel {
    id: "qwen3.5-4b-q4_k_m",
    display_name: "Qwen3.5 4B",
    file_name: "Qwen3.5-4B-Q4_K_M.gguf",
    quantization: "Q4_K_M",
    repo: "unsloth/Qwen3.5-4B-GGUF",
    revision: "720bb031aae5488eae5d6a78768e6d826662b2ae",
    sha256: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
    size_bytes: 2_740_937_888,
    version: "Qwen3.5-4B Q4_K_M (unsloth 720bb03)",
    min_runtime: "0.1.161",
    description: "Fast and light, with detailed summaries. A good fit for most meetings.",
    context_limit: MAX_CONTEXT,
};

pub const GEMMA_4_E4B_QAT: KnownModel = KnownModel {
    id: "gemma-4-e4b-it-qat-ud-q4_k_xl",
    display_name: "Gemma 4 E4B",
    file_name: "gemma-4-E4B-it-qat-UD-Q4_K_XL.gguf",
    quantization: "UD-Q4_K_XL",
    repo: "unsloth/gemma-4-E4B-it-qat-GGUF",
    revision: "8c5a9e4fd5482e2be20fe0bf013b4c262a8f4265",
    sha256: "df0fd4ee07072c607c29a0a1cb4f98918426cca12f45a2776bdd6ee6d09a4de3",
    size_bytes: 4_215_695_776,
    version: "gemma-4-E4B-it-qat UD-Q4_K_XL (unsloth 8c5a9e4)",
    min_runtime: "0.1.161",
    description: "Google's model, with well-organized summaries. A little slower.",
    context_limit: MAX_CONTEXT,
};

pub const MINISTRAL_3_8B: KnownModel = KnownModel {
    id: "ministral-3-8b-instruct-2512-q4_k_m",
    display_name: "Ministral 3 8B",
    file_name: "Ministral-3-8B-Instruct-2512-Q4_K_M.gguf",
    quantization: "Q4_K_M",
    repo: "unsloth/Ministral-3-8B-Instruct-2512-GGUF",
    revision: "1b83c277dcaa1f736c25cf1e3cc4b48110697df2",
    sha256: "5dbc3647eb563b9f8d3c70ec3d906cce84b86bb35c5e0b8a36e7df3937ab7174",
    size_bytes: 5_198_386_720,
    version: "Ministral-3-8B-Instruct-2512 Q4_K_M (unsloth 1b83c27)",
    min_runtime: "0.1.161",
    description: "Very complete summaries. The slowest option, and uses more memory.",
    context_limit: 16_384,
};

pub const QWEN_3_5_9B: KnownModel = KnownModel {
    id: "qwen3.5-9b-q4_k_m",
    display_name: "Qwen3.5 9B",
    file_name: "Qwen3.5-9B-Q4_K_M.gguf",
    quantization: "Q4_K_M",
    repo: "unsloth/Qwen3.5-9B-GGUF",
    revision: "99a1b2185534379e6e8b5ec869da25d3e7b3f73c",
    sha256: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
    size_bytes: 5_680_522_464,
    version: "Qwen3.5-9B Q4_K_M (unsloth 99a1b21)",
    min_runtime: "0.1.161",
    description: "The most detailed summaries. Slower, and uses more memory.",
    context_limit: MAX_CONTEXT,
};

pub const WHISPER_TURBO: KnownModel = KnownModel {
    id: "whisper-large-v3-turbo-q5_0",
    display_name: "Whisper",
    file_name: "ggml-large-v3-turbo-q5_0.bin",
    quantization: "Q5_0",
    repo: "ggerganov/whisper.cpp",
    revision: "98aa99a0a9db05ae2342309f5096248665f7cba3",
    sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    size_bytes: 574_041_195,
    version: "ggml-large-v3-turbo-q5_0 (ggerganov/whisper.cpp 98aa99a)",
    min_runtime: "whisper.cpp 1.9.5",
    description: "More accurate, especially for the other side of calls and technical terms. Heavier: it stays loaded while the app is open, using about 1 GB of memory.",
    context_limit: 0,
};

pub const VOICE_CAMPPLUS: KnownModel = KnownModel {
    id: "campplus-en-voxceleb-16k",
    display_name: "Voice model",
    file_name: "3dspeaker_speech_campplus_sv_en_voxceleb_16k.onnx",
    quantization: "FP32",
    repo: "csukuangfj/speaker-embedding-models",
    revision: "3b5eb92b942ace929e479b6987108d291438547f",
    sha256: "98daf9bcf1c8abf3db374fec4c27a5eda7c58705bb3f180d057b085a72a88bb5",
    size_bytes: 29_596_979,
    version: "CAM++ English VoxCeleb (csukuangfj/speaker-embedding-models 3b5eb92)",
    min_runtime: "sherpa-onnx 2.0.4",
    description: "Groups the other people on a call by the sound of their voices.",
    context_limit: 0,
};

pub const KNOWN_MODELS: &[KnownModel] =
    &[QWEN_3_5_4B, GEMMA_4_E4B_QAT, MINISTRAL_3_8B, QWEN_3_5_9B];

pub fn display_order(id: &str, size_bytes: u64) -> (bool, u64) {
    (id != QWEN_3_5_4B.id, size_bytes)
}

pub fn sort_for_display(models: &mut [ModelRecord]) {
    models.sort_by_key(|m| display_order(&m.id, m.size_bytes.max(0) as u64));
}

pub fn known_by_id(id: &str) -> Option<&'static KnownModel> {
    KNOWN_MODELS
        .iter()
        .chain(std::iter::once(&WHISPER_TURBO))
        .find(|k| k.id == id)
}

fn known_context_limit(sha256: &str) -> Option<usize> {
    KNOWN_MODELS
        .iter()
        .find(|k| k.sha256 == sha256)
        .map(|k| k.context_limit)
}

pub fn resolve_context_limit(path: &Path, sha256: &str) -> Result<usize, GenerateError> {
    if let Some(limit) = known_context_limit(sha256) {
        return Ok(limit);
    }
    usable::measured_context_limit(path).map_err(|e| GenerateError::Unusable(e.to_string()))
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("that file isn't a GGUF model")]
    NotAModel,
    #[error(transparent)]
    Unusable(#[from] UnusableModel),
    #[error("couldn't read or copy the model: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn import(
    source: &Path,
    models_dir: &Path,
    store: &Store,
    known: &[KnownModel],
) -> Result<ModelRecord, ImportError> {
    if !has_gguf_header(source)? {
        return Err(ImportError::NotAModel);
    }
    let sha256 = checksum_of_usable_model(source, known)?;
    let _importing = file_place::import_alone();
    if let Some(known) = known.iter().find(|k| k.sha256 == sha256)
        && found_file::needs_check(known, store, models_dir)?
        && let Some(found) = found_file::check(known, store, models_dir)?
    {
        return Ok(found);
    }
    if let Some(existing) = store.model_by_sha256(&sha256)? {
        return Ok(existing);
    }
    copy_and_save(source, sha256, models_dir, store, known)
}

fn checksum_of_usable_model(source: &Path, known: &[KnownModel]) -> Result<String, ImportError> {
    let Err(unusable) = usable::measured_context_limit(source) else {
        return Ok(sha256_file(source)?);
    };
    if !has_the_size_of_a_known_model(source, known)? {
        return Err(unusable.into());
    }
    let sha256 = sha256_file(source)?;
    if known.iter().any(|k| k.sha256 == sha256) {
        Ok(sha256)
    } else {
        Err(unusable.into())
    }
}

fn has_the_size_of_a_known_model(source: &Path, known: &[KnownModel]) -> io::Result<bool> {
    let size = std::fs::metadata(source)?.len();
    Ok(known.iter().any(|k| k.size_bytes == size))
}

fn copy_and_save(
    source: &Path,
    sha256: String,
    models_dir: &Path,
    store: &Store,
    known: &[KnownModel],
) -> Result<ModelRecord, ImportError> {
    let known = known.iter().find(|k| k.sha256 == sha256);
    let id = known.map_or_else(|| local_id(&sha256), |k| k.id.to_owned());
    let file_name = match known {
        Some(k) => k.file_name.to_owned(),
        None => source
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model.gguf".into()),
    };
    std::fs::create_dir_all(models_dir)?;
    let copying = copying_path(&id, models_dir);
    let size_bytes = std::fs::metadata(source)?.len();
    let record_at = |dest: &Path| ModelRecord {
        id: id.clone(),
        display_name: known.map_or_else(
            || {
                source
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Imported model".into())
            },
            |k| k.display_name.to_owned(),
        ),
        file_path: dest.to_string_lossy().into_owned(),
        size_bytes: size_bytes as i64,
        sha256: sha256.clone(),
        source: ModelSource::Import,
        source_url: known.map(KnownModel::url),
        version: known.map(|k| k.version.to_owned()),
        min_runtime: known.map(|k| k.min_runtime.to_owned()),
        added_at: 0,
    };
    let saved = std::fs::copy(source, &copying)
        .map_err(ImportError::from)
        .and_then(|_| {
            let _saving = file_place::save_alone();
            let dest = file_place::for_import(&id, &file_name, models_dir, store)?;
            save_import(&copying, &dest, &record_at(&dest), store)
        });
    if saved.is_err() {
        let _ = std::fs::remove_file(&copying);
    }
    saved
}

fn save_import(
    copying: &Path,
    dest: &Path,
    record: &ModelRecord,
    store: &Store,
) -> Result<ModelRecord, ImportError> {
    let is_new = !dest.exists();
    std::fs::rename(copying, dest)?;
    let saved = store.save_model_keeping_selection(record);
    if saved.is_err() && is_new {
        let _ = std::fs::remove_file(dest);
    }
    Ok(saved?)
}

fn local_id(sha256: &str) -> String {
    format!("local-{}", &sha256[..12])
}

fn copying_path(id: &str, models_dir: &Path) -> PathBuf {
    models_dir.join(unfinished_copies::name(id))
}

#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    #[error("couldn't delete the model file: {0}")]
    Io(#[from] io::Error),
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub fn remove(id: &str, models_dir: &Path, store: &Store) -> Result<ModelRecord, RemoveError> {
    let _saving = file_place::save_alone();
    let model = store
        .model_by_id(id)?
        .ok_or_else(|| StoreError::ModelNotFound(id.to_owned()))?;
    let path = Path::new(&model.file_path);
    if is_inside(path, models_dir) {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    store.delete_model(id)?;
    Ok(model)
}

fn is_inside(path: &Path, dir: &Path) -> bool {
    match (path.canonicalize(), dir.canonicalize()) {
        (Ok(path), Ok(dir)) => path.starts_with(dir),
        _ => false,
    }
}

fn has_gguf_header(path: &Path) -> io::Result<bool> {
    let mut magic = [0u8; 4];
    match File::open(path)?.read_exact(&mut magic) {
        Ok(()) => Ok(&magic == b"GGUF"),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[cfg(test)]
mod tests;
