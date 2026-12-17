use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::generator::{GenerateError, Generator};
use crate::store::ModelRecord;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeepLoaded {
    Never,
    #[default]
    FiveMinutes,
    FifteenMinutes,
    Always,
}

impl KeepLoaded {
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("never") => KeepLoaded::Never,
            Some("15m") => KeepLoaded::FifteenMinutes,
            Some("always") => KeepLoaded::Always,
            _ => KeepLoaded::FiveMinutes,
        }
    }

    pub fn as_setting(self) -> &'static str {
        match self {
            KeepLoaded::Never => "never",
            KeepLoaded::FiveMinutes => "5m",
            KeepLoaded::FifteenMinutes => "15m",
            KeepLoaded::Always => "always",
        }
    }

    pub fn idle_limit(self) -> Option<Duration> {
        match self {
            KeepLoaded::Never => Some(Duration::ZERO),
            KeepLoaded::FiveMinutes => Some(Duration::from_secs(5 * 60)),
            KeepLoaded::FifteenMinutes => Some(Duration::from_secs(15 * 60)),
            KeepLoaded::Always => None,
        }
    }
}

pub type ModelLoader =
    Box<dyn FnMut(&ModelRecord) -> Result<Box<dyn Generator>, GenerateError> + Send>;

pub struct Resident {
    load: ModelLoader,
    loaded: Option<(Key, Box<dyn Generator>)>,
}

#[derive(PartialEq)]
struct Key {
    id: String,
    sha256: String,
}

impl Key {
    fn of(model: &ModelRecord) -> Self {
        Self {
            id: model.id.clone(),
            sha256: model.sha256.clone(),
        }
    }
}

impl Resident {
    pub fn new(load: ModelLoader) -> Self {
        Self { load, loaded: None }
    }

    pub fn get(
        &mut self,
        model: &ModelRecord,
        on_loading: impl FnOnce(),
    ) -> Result<&mut dyn Generator, GenerateError> {
        let key = Key::of(model);
        if self.loaded.as_ref().is_some_and(|(k, _)| *k != key) {
            self.unload();
        }
        if self.loaded.is_none() {
            on_loading();
            let generator = (self.load)(model)?;
            self.loaded = Some((key, generator));
        }
        let (_, generator) = self.loaded.as_mut().expect("loaded above");
        Ok(generator.as_mut())
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.is_some()
    }

    pub fn unload(&mut self) {
        if let Some((key, _)) = self.loaded.take() {
            log::info!("unloaded the local AI model {}", key.id);
        }
    }
}

#[cfg(test)]
mod tests;
