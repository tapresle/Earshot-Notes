use super::*;
use crate::llm::template::Message;
use crate::store::ModelSource;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Logged {
    id: String,
    log: Arc<Mutex<Vec<String>>>,
}

impl Drop for Logged {
    fn drop(&mut self) {
        self.log.lock().unwrap().push(format!("drop {}", self.id));
    }
}

impl Generator for Logged {
    fn context_size(&self) -> usize {
        1
    }
    fn prompt_tokens(&mut self, _: &[Message]) -> Result<usize, GenerateError> {
        Ok(0)
    }
    fn count_tokens(&mut self, _: &str) -> Result<usize, GenerateError> {
        Ok(0)
    }
    fn generate(
        &mut self,
        _: &[Message],
        _: usize,
        _: &AtomicBool,
        _: &mut dyn FnMut(&str),
    ) -> Result<String, GenerateError> {
        Ok(String::new())
    }
}

fn model(id: &str, sha256: &str) -> ModelRecord {
    ModelRecord {
        id: id.into(),
        display_name: id.into(),
        file_path: format!("/models/{id}.gguf"),
        size_bytes: 1,
        sha256: sha256.into(),
        source: ModelSource::Import,
        source_url: None,
        version: None,
        min_runtime: None,
        added_at: 0,
    }
}

fn resident() -> (Resident, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let shared = log.clone();
    let load: ModelLoader = Box::new(move |model| {
        if model.id == "broken" {
            return Err(GenerateError::Model("bad file".into()));
        }
        shared.lock().unwrap().push(format!("load {}", model.id));
        Ok(Box::new(Logged {
            id: model.id.clone(),
            log: shared.clone(),
        }))
    });
    (Resident::new(load), log)
}

fn entries(log: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    log.lock().unwrap().clone()
}

#[test]
fn reads_and_writes_each_choice() {
    for keep in [
        KeepLoaded::Never,
        KeepLoaded::FiveMinutes,
        KeepLoaded::FifteenMinutes,
        KeepLoaded::Always,
    ] {
        assert_eq!(KeepLoaded::from_setting(Some(keep.as_setting())), keep);
    }
    assert_eq!(KeepLoaded::from_setting(None), KeepLoaded::FiveMinutes);
    assert_eq!(
        KeepLoaded::from_setting(Some("tuesday")),
        KeepLoaded::FiveMinutes
    );
    assert_eq!(KeepLoaded::default(), KeepLoaded::FiveMinutes);
}

#[test]
fn idles_for_each_choice() {
    assert_eq!(KeepLoaded::Never.idle_limit(), Some(Duration::ZERO));
    assert_eq!(
        KeepLoaded::FiveMinutes.idle_limit(),
        Some(Duration::from_secs(300))
    );
    assert_eq!(
        KeepLoaded::FifteenMinutes.idle_limit(),
        Some(Duration::from_secs(900))
    );
    assert_eq!(KeepLoaded::Always.idle_limit(), None);
}

#[test]
fn loads_once_and_reuses_the_model() {
    let (mut resident, log) = resident();
    let mut loads = 0;

    resident.get(&model("a", "1"), || loads += 1).unwrap();
    resident.get(&model("a", "1"), || loads += 1).unwrap();

    assert_eq!(loads, 1);
    assert_eq!(entries(&log), ["load a"]);
    assert!(resident.is_loaded());
}

#[test]
fn frees_the_old_model_before_loading_another() {
    let (mut resident, log) = resident();

    resident.get(&model("a", "1"), || ()).unwrap();
    resident.get(&model("b", "2"), || ()).unwrap();

    assert_eq!(entries(&log), ["load a", "drop a", "load b"]);
}

#[test]
fn reloads_a_different_file_under_the_same_id() {
    let (mut resident, log) = resident();

    resident.get(&model("a", "1"), || ()).unwrap();
    resident.get(&model("a", "2"), || ()).unwrap();

    assert_eq!(entries(&log), ["load a", "drop a", "load a"]);
}

#[test]
fn unloads_on_request() {
    let (mut resident, log) = resident();
    resident.get(&model("a", "1"), || ()).unwrap();

    resident.unload();

    assert_eq!(entries(&log), ["load a", "drop a"]);
    assert!(!resident.is_loaded());
}

#[test]
fn holds_nothing_after_a_failed_load() {
    let (mut resident, log) = resident();
    resident.get(&model("a", "1"), || ()).unwrap();

    assert!(resident.get(&model("broken", "x"), || ()).is_err());

    assert_eq!(entries(&log), ["load a", "drop a"]);
    assert!(!resident.is_loaded());
}
