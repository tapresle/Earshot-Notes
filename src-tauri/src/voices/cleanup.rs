use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::store::Store;

use super::job::delete_expired;

const TIME_BETWEEN_CHECKS: Duration = Duration::from_secs(60 * 60);

pub fn spawn(store: Arc<Store>) -> std::io::Result<()> {
    thread::Builder::new()
        .name("voiceprint-cleanup".into())
        .spawn(move || {
            loop {
                delete_after_wait(
                    &store,
                    || jiff::Timestamp::now().as_millisecond(),
                    || thread::sleep(TIME_BETWEEN_CHECKS),
                );
            }
        })
        .map(drop)
}

fn delete_after_wait(store: &Store, now_ms: impl Fn() -> i64, wait: impl FnOnce()) {
    let wait_began_ms = now_ms();
    wait();
    delete_expired(store, now_ms(), wait_began_ms);
}

#[cfg(test)]
mod tests;
