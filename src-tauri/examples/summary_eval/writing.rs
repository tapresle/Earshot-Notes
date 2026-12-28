use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use earshot_lib::llm::generator::Generator;
use earshot_lib::summarize::run::{Progress, Request, summarize};

use crate::recorder::Recorder;

pub struct Written {
    pub notes: String,
    pub condensed: String,
    pub parts: usize,
    pub first_text: Option<Duration>,
    pub total: Duration,
}

pub fn write_notes(generator: &mut dyn Generator, request: &Request) -> Written {
    let mut recorder = Recorder {
        inner: generator,
        outputs: Vec::new(),
    };
    let mut parts_read = 0;
    let mut parts = 0;
    let mut first_text = None;
    let started = Instant::now();
    let notes = summarize(
        &mut recorder,
        request,
        &AtomicBool::new(false),
        &mut |progress| {
            if let Progress::Reading { parts: n, .. } = progress {
                parts_read += 1;
                parts = n;
            }
        },
        &mut |_| {
            first_text.get_or_insert_with(|| started.elapsed());
        },
    )
    .expect("summary failed");
    let total = started.elapsed();
    let last_round = parts_read - parts..parts_read;
    let condensed = recorder.outputs[last_round].join("\n");
    if std::env::var_os("SHOW_PARTS").is_some() {
        eprintln!("{condensed}");
    }
    Written {
        notes,
        condensed,
        parts,
        first_text,
        total,
    }
}

#[cfg(test)]
#[path = "writing/tests.rs"]
mod tests;
