use std::cell::RefCell;
use std::path::PathBuf;

use super::Picker;
use crate::commands::CommandResult;

pub struct FakePicker {
    choice: Option<PathBuf>,
    pub asked: RefCell<Vec<String>>,
}

impl FakePicker {
    pub fn choosing(path: impl Into<PathBuf>) -> Self {
        Self {
            choice: Some(path.into()),
            asked: RefCell::default(),
        }
    }

    pub fn cancelling() -> Self {
        Self {
            choice: None,
            asked: RefCell::default(),
        }
    }

    fn answer(&self, question: String) -> CommandResult<Option<PathBuf>> {
        self.asked.borrow_mut().push(question);
        Ok(self.choice.clone())
    }
}

impl Picker for FakePicker {
    fn markdown_file(&self, file_name: &str) -> CommandResult<Option<PathBuf>> {
        self.answer(format!("markdown file {file_name}"))
    }

    fn folder(&self) -> CommandResult<Option<PathBuf>> {
        self.answer("folder".into())
    }

    fn model_file(&self) -> CommandResult<Option<PathBuf>> {
        self.answer("model file".into())
    }
}
