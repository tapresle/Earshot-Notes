use super::testing::blocked_writer;
use super::*;

fn read_wav(path: &Path) -> (hound::WavSpec, Vec<i16>) {
    let mut reader = hound::WavReader::open(path).unwrap();
    let samples = reader.samples::<i16>().map(Result::unwrap).collect();
    (reader.spec(), samples)
}

#[test]
fn saves_16k_mono_wav_named_by_offset_and_source() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));

    let mut kept = recordings.keep(3, 1500, Source::Them).unwrap();
    kept.push(&[0.5; 1600]);
    kept.push(&[-1.0; 1600]);
    kept.finish();

    let path = dir.path().join("recordings/3/1500-them.wav");
    assert_eq!(recordings.file_path(3, 1500, Source::Them), path);
    let (spec, samples) = read_wav(&path);
    assert_eq!(
        (spec.channels, spec.sample_rate, spec.bits_per_sample),
        (1, 16_000, 16)
    );
    assert_eq!(samples.len(), 3200);
    assert_eq!(samples[0], 16_384);
    assert_eq!(samples[3199], -i16::MAX);
}

#[test]
fn never_replaces_an_earlier_recording() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    recordings.keep(1, 0, Source::Me).unwrap().finish();

    let error = recordings.keep(1, 0, Source::Me).err().unwrap();

    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
}

#[test]
fn a_crash_leaves_a_readable_file() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().to_path_buf());
    let mut kept = recordings.keep(1, 0, Source::Me).unwrap();
    kept.push(&vec![0.25; FLUSH_EVERY as usize]);
    let path = recordings.file_path(1, 0, Source::Me);
    let flushed = || {
        hound::WavReader::open(&path)
            .map(|reader| reader.len() as u64 >= FLUSH_EVERY)
            .unwrap_or(false)
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !flushed() {
        assert!(std::time::Instant::now() < deadline, "never flushed");
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(read_wav(&path).1.len(), FLUSH_EVERY as usize);
    kept.finish();
}

#[test]
fn sizes_and_deletes_recordings() {
    let dir = tempfile::tempdir().unwrap();
    let recordings = Recordings::new(dir.path().join("recordings"));
    assert_eq!(recordings.total_size().unwrap(), 0);
    for (meeting, source) in [(1, Source::Me), (1, Source::Them), (2, Source::Me)] {
        let mut kept = recordings.keep(meeting, 0, source).unwrap();
        kept.push(&[0.1; 16_000]);
        kept.finish();
    }
    assert_eq!(recordings.total_size().unwrap(), 3 * (44 + 32_000));

    recordings.delete_meeting(1).unwrap();
    assert!(!recordings.file_path(1, 0, Source::Me).exists());
    assert!(recordings.file_path(2, 0, Source::Me).exists());

    recordings.delete_all().unwrap();
    assert_eq!(recordings.total_size().unwrap(), 0);
    recordings.delete_all().unwrap();
    recordings.delete_meeting(9).unwrap();
}

#[test]
fn a_slow_writer_never_blocks_and_keeps_time_with_silence() {
    let (writer, release, written) = blocked_writer();
    let mut kept = KeptAudio::spawn(writer).unwrap();

    let pushes = BACKLOG + 500;
    for _ in 0..pushes {
        kept.push(&[0.25; 160]);
    }
    release.send(()).unwrap();
    kept.finish();

    let written = written.lock().unwrap();
    assert_eq!(written.len(), pushes * 160);
    assert_eq!(written[0], 0.25);
    assert!(written.contains(&0.0));
}
