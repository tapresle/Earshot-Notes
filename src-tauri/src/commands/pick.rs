use std::path::PathBuf;

use tauri::{Window, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};

use super::{CommandError, CommandResult, ErrorKind};

pub trait Picker {
    fn markdown_file(&self, file_name: &str) -> CommandResult<Option<PathBuf>>;
    fn folder(&self) -> CommandResult<Option<PathBuf>>;
    fn model_file(&self) -> CommandResult<Option<PathBuf>>;
}

pub struct Dialog(pub Window);

impl Dialog {
    fn builder(&self) -> FileDialogBuilder<Wry> {
        self.0.dialog().file().set_parent(&self.0)
    }
}

impl Picker for Dialog {
    fn markdown_file(&self, file_name: &str) -> CommandResult<Option<PathBuf>> {
        chosen(
            self.builder()
                .set_file_name(file_name)
                .add_filter("Markdown", &["md"])
                .blocking_save_file(),
        )
    }

    fn folder(&self) -> CommandResult<Option<PathBuf>> {
        chosen(self.builder().blocking_pick_folder())
    }

    fn model_file(&self) -> CommandResult<Option<PathBuf>> {
        chosen(
            self.builder()
                .add_filter("GGUF model", &["gguf"])
                .blocking_pick_file(),
        )
    }
}

fn chosen(path: Option<FilePath>) -> CommandResult<Option<PathBuf>> {
    path.map(|path| {
        path.into_path().map_err(|e| CommandError {
            kind: ErrorKind::Unavailable,
            message: format!("couldn't use the chosen location: {e}"),
        })
    })
    .transpose()
}

#[cfg(test)]
pub(crate) mod fake {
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
}
