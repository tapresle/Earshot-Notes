use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use super::placement::Point;

pub fn save_when_still(
    positions: Receiver<Point>,
    quiet: Duration,
    held: impl Fn() -> bool,
    mut save: impl FnMut(Point),
) {
    let mut waiting = None;
    loop {
        let Some(position) = waiting else {
            match positions.recv() {
                Ok(first) => waiting = Some(first),
                Err(_) => return,
            }
            continue;
        };
        match positions.recv_timeout(quiet) {
            Ok(newer) => waiting = Some(newer),
            Err(RecvTimeoutError::Timeout) if held() => {}
            Err(RecvTimeoutError::Timeout) => {
                save(position);
                waiting = None;
            }
            Err(RecvTimeoutError::Disconnected) => {
                save(position);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
