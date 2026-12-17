use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::follow::Follow;
use super::{Calls, MicUser};

pub type ListMicUsers = Box<dyn Fn() -> Result<Vec<MicUser>, String> + Send>;

enum Signal {
    Changed,
    Answer { id: String, record: bool },
    Stop,
}

pub struct Runner {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl Runner {
    pub fn spawn(
        follow: Follow,
        list: ListMicUsers,
        calls: impl Calls,
        read_every: Duration,
    ) -> std::io::Result<Self> {
        let (signals, received) = channel();
        let thread = thread::Builder::new()
            .name("call-detection".into())
            .spawn(move || run(follow, list, calls, read_every, received))?;
        Ok(Self {
            signals,
            thread: Some(thread),
        })
    }

    pub fn recheck(&self) {
        let _ = self.signals.send(Signal::Changed);
    }

    pub fn on_answer(&self) -> impl Fn(&str, bool) + Send + Sync + 'static {
        let signals = self.signals.clone();
        move |id, record| {
            let _ = signals.send(Signal::Answer {
                id: id.to_owned(),
                record,
            });
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("the call detection thread panicked");
        }
    }
}

fn run(
    mut follow: Follow,
    list: ListMicUsers,
    calls: impl Calls,
    read_every: Duration,
    signals: Receiver<Signal>,
) {
    loop {
        match list() {
            Ok(users) => follow.update(&users, Instant::now(), &calls),
            Err(error) => log::warn!("couldn't list the apps using the microphone: {error}"),
        }
        let next_read = Instant::now() + read_every;
        loop {
            follow.expire(Instant::now(), &calls);
            let wake = follow
                .next_deadline()
                .map_or(next_read, |at| at.min(next_read));
            let signal = match signals.recv_timeout(wake.saturating_duration_since(Instant::now()))
            {
                Ok(signal) => signal,
                Err(RecvTimeoutError::Timeout) => Signal::Changed,
                Err(RecvTimeoutError::Disconnected) => Signal::Stop,
            };
            match signal {
                Signal::Changed => break,
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
        for signal in signals.try_iter() {
            match signal {
                Signal::Changed => {}
                Signal::Answer { id, record } => follow.answer(&id, record, Instant::now(), &calls),
                Signal::Stop => return follow.finish(&calls),
            }
        }
    }
}
