use std::sync::Mutex;

use macos_audio::NotificationAnswers;
use tauri::{AppHandle, Manager};

use super::app_calls::AppCalls;
use super::detector::Detector;
use super::follow::Follow;
use super::runner::Runner;
use super::{Calls, READ_EVERY};

pub trait Watch: Send {
    fn recheck(&self);
}

#[derive(Default)]
pub struct CallWatch(Mutex<Watched>);

#[derive(Default)]
struct Watched {
    running: Option<Box<dyn Watch>>,
    stopped: bool,
}

impl CallWatch {
    pub fn set(
        &self,
        on: impl FnOnce() -> bool,
        start: impl FnOnce() -> Result<Box<dyn Watch>, String>,
    ) -> Result<(), String> {
        let mut watched = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let on = !watched.stopped && on();
        if let (true, Some(watch)) = (on, watched.running.as_ref()) {
            watch.recheck();
        }
        match (on, watched.running.is_some()) {
            (true, false) => watched.running = Some(start()?),
            (false, true) => drop(watched.running.take()),
            _ => {}
        }
        Ok(())
    }

    pub fn stop(&self) {
        let mut watched = self.0.lock().unwrap_or_else(|e| e.into_inner());
        watched.stopped = true;
        drop(watched.running.take());
    }
}

pub fn watch_wanted(calls: &impl Calls) -> bool {
    calls.record_calls() || (calls.recording().is_some() && calls.stop_when_call_ends())
}

pub fn sync(app: &AppHandle) -> Result<(), String> {
    app.state::<CallWatch>()
        .set(|| watch_wanted(&AppCalls(app.clone())), || watch(app))
}

pub(super) struct Watching<R, A> {
    runner: Option<R>,
    answers: Option<A>,
}

impl<R, A> Watching<R, A> {
    pub(super) fn new(runner: R, answers: A) -> Self {
        Self {
            runner: Some(runner),
            answers: Some(answers),
        }
    }
}

impl<A: Send> Watch for Watching<Runner, A> {
    fn recheck(&self) {
        if let Some(runner) = &self.runner {
            runner.recheck();
        }
    }
}

impl<R, A> Drop for Watching<R, A> {
    fn drop(&mut self) {
        drop(self.answers.take());
        drop(self.runner.take());
    }
}

pub fn watch(app: &AppHandle) -> Result<Box<dyn Watch>, String> {
    let detector = Detector::default();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let runner = Runner::spawn(
        Follow::new(detector, format!("earshot-call-{started}")),
        Box::new(macos_audio::mic_users),
        AppCalls(app.clone()),
        READ_EVERY,
    )
    .map_err(|e| e.to_string())?;
    let answers = NotificationAnswers::start(runner.on_answer());
    macos_audio::request_notifications();
    Ok(Box::new(Watching::new(runner, answers)))
}
