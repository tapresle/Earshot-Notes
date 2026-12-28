use std::path::PathBuf;

pub struct Options {
    pub model: PathBuf,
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
    let mut context = None;
    let mut noisy = false;
    let mut json = false;
    let mut pad_minutes = 0;
    let mut terms = Vec::new();
    let mut meetings = Vec::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model" => model = args.next().map(PathBuf::from),
            "--context" => context = args.next().and_then(|v| v.parse().ok()),
            "--noisy" => noisy = true,
            "--json" => json = true,
            "--terms" => {
                terms = args
                    .next()
                    .map(|v| v.split(',').map(|t| t.trim().to_owned()).collect())
                    .unwrap_or_default();
            }
            "--pad" => pad_minutes = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            _ => meetings.push(PathBuf::from(arg)),
        }
    }
    Options {
        model: model.expect("--model is required"),
        context,
        noisy,
        pad_minutes,
        terms,
        json,
        meetings,
    }
}
