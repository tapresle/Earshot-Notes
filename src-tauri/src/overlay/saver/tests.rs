use std::sync::mpsc::channel;
use std::thread;

use super::*;

const QUIET: Duration = Duration::from_millis(50);

fn point(x: i32) -> Point {
    Point { x, y: 0 }
}

#[test]
fn saves_only_the_last_position_once_the_moves_stop() {
    let (positions, received) = channel();
    let (saved_tx, saved) = channel();
    let saver =
        thread::spawn(move || save_when_still(received, QUIET, |p| saved_tx.send(p).unwrap()));

    for x in 1..=5 {
        positions.send(point(x)).unwrap();
    }

    assert_eq!(saved.recv_timeout(Duration::from_secs(5)), Ok(point(5)));
    assert!(saved.recv_timeout(QUIET * 4).is_err());
    drop(positions);
    saver.join().unwrap();
}

#[test]
fn saves_a_waiting_position_when_no_more_moves_can_come() {
    let (positions, received) = channel();
    let mut saved = Vec::new();

    positions.send(point(3)).unwrap();
    drop(positions);
    save_when_still(received, Duration::from_secs(60), |p| saved.push(p));

    assert_eq!(saved, vec![point(3)]);
}

#[test]
fn saves_nothing_when_nothing_moved() {
    let (positions, received) = channel::<Point>();
    let mut saved = Vec::new();

    drop(positions);
    save_when_still(received, QUIET, |p| saved.push(p));

    assert!(saved.is_empty());
}
