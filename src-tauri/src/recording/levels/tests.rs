use super::*;

const INTERVAL: usize = 800;

#[test]
fn measures_one_level_for_each_twentieth_of_a_second() {
    let mut meter = LevelMeter::default();

    let levels = meter.push(&vec![0.5; INTERVAL * 3]);

    assert_eq!(levels.len(), 3);
    for level in levels {
        assert!((level - 0.5).abs() < 1e-6, "{level}");
    }
}

#[test]
fn measures_nothing_until_a_whole_interval_arrives() {
    let mut meter = LevelMeter::default();

    assert!(meter.push(&vec![0.5; INTERVAL - 1]).is_empty());
}

#[test]
fn carries_a_partial_interval_into_the_next_push() {
    let mut meter = LevelMeter::default();
    meter.push(&vec![0.6; 500]);

    let levels = meter.push(&vec![0.6; INTERVAL - 500 + 10]);

    assert_eq!(levels.len(), 1);
    assert!((levels[0] - 0.6).abs() < 1e-6, "{}", levels[0]);
}

#[test]
fn measures_silence_as_zero() {
    let mut meter = LevelMeter::default();

    assert_eq!(meter.push(&vec![0.0; INTERVAL]), vec![0.0]);
}

#[test]
fn measures_the_root_mean_square_of_each_interval() {
    let mut meter = LevelMeter::default();
    let alternating: Vec<f32> = (0..INTERVAL)
        .map(|i| if i % 2 == 0 { 0.3 } else { -0.4 })
        .collect();

    let levels = meter.push(&alternating);

    let expected = ((0.09_f32 + 0.16) / 2.0).sqrt();
    assert!((levels[0] - expected).abs() < 1e-6, "{}", levels[0]);
}
