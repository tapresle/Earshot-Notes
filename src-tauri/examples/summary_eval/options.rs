use std::path::PathBuf;

use earshot_lib::llm::llama::Sampling;

pub struct Options {
    pub model: PathBuf,
    pub sampling: Sampling,
    pub sampling_name: String,
    pub context: Option<usize>,
    pub noisy: bool,
    pub pad_minutes: u64,
    pub terms: Vec<String>,
    pub json: bool,
    pub meetings: Vec<PathBuf>,
}

pub fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut model = None;
    let mut sampling = (Sampling::FAITHFUL, "faithful".to_owned());
    let mut context = None;
    let mut noisy = false;
    let mut json = false;
    let mut pad_minutes = 0;
    let mut terms = Vec::new();
    let mut meetings = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => model = args.next().map(PathBuf::from),
            "--sampling" => {
                let name = args.next().expect("--sampling needs a value");
                let chosen = match name.as_str() {
                    "faithful" => Sampling::FAITHFUL,
                    "gemma4" => Sampling::GEMMA_4,
                    other => panic!("unknown sampling {other}"),
                };
                sampling = (chosen, name);
            }
            "--context" => {
                context = args.next().and_then(|v| v.parse().ok());
            }
            "--noisy" => noisy = true,
            "--json" => json = true,
            "--terms" => {
                terms = args
                    .next()
                    .map(|v| v.split(',').map(|t| t.trim().to_owned()).collect())
                    .unwrap_or_default();
            }
            "--pad" => {
                pad_minutes = args.next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
            _ => meetings.push(PathBuf::from(arg)),
        }
    }
    Options {
        model: model.expect("--model is required"),
        sampling: sampling.0,
        sampling_name: sampling.1,
        context,
        noisy,
        pad_minutes,
        terms,
        json,
        meetings,
    }
}
