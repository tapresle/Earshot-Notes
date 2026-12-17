use super::*;

fn sine(rate: u32, freq: f32, seconds: f32) -> Vec<f32> {
    (0..(rate as f32 * seconds) as usize)
        .map(|i| (i as f32 * freq * std::f32::consts::TAU / rate as f32).sin())
        .collect()
}

fn zero_crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count()
}

#[test]
fn passes_16k_through_unchanged() {
    let input = sine(16_000, 440.0, 0.1);

    assert_eq!(To16k::new(16_000).unwrap().process(&input), input);
}

#[test]
fn downsamples_48k_and_preserves_pitch() {
    let mut resampler = To16k::new(48_000).unwrap();
    let input = sine(48_000, 440.0, 2.0);

    let output: Vec<f32> = input
        .chunks(480)
        .flat_map(|chunk| resampler.process(chunk))
        .collect();

    let expected = 32_000;
    assert!(
        output.len() <= expected && output.len() > expected - 1500,
        "{}",
        output.len()
    );
    let crossings = zero_crossings(&output[8_000..24_000]);
    assert!((878..=882).contains(&crossings), "{crossings}");
}

#[test]
fn finishing_makes_the_output_as_long_as_the_input() {
    for (rate, frames) in [(48_000, 48_123), (44_100, 22_051), (24_000, 777)] {
        let mut resampler = To16k::new(rate).unwrap();
        let input = sine(rate, 440.0, frames as f32 / rate as f32);

        let mut output: Vec<f32> = input
            .chunks(rate as usize / 100)
            .flat_map(|chunk| resampler.process(chunk))
            .collect();
        output.extend(resampler.finish());

        let expected = (input.len() as f64 * 16_000.0 / rate as f64).round() as usize;
        assert_eq!(output.len(), expected, "{rate} Hz");
    }
}

#[test]
fn finishing_a_passthrough_returns_nothing() {
    let mut resampler = To16k::new(16_000).unwrap();
    resampler.process(&[0.5; 100]);

    assert!(resampler.finish().is_empty());
}

#[test]
fn handles_44_1k() {
    let mut resampler = To16k::new(44_100).unwrap();

    let output = resampler.process(&sine(44_100, 1000.0, 1.0));

    let crossings = zero_crossings(&output[2_000..10_000]);
    assert!((998..=1002).contains(&crossings), "{crossings}");
}
