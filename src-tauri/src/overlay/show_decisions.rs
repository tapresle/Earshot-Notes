use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub struct ShowDecisions {
    newest: AtomicU64,
}

impl ShowDecisions {
    pub fn next(&self) -> u64 {
        self.newest.fetch_add(1, Ordering::SeqCst) + 1
    }

    pub fn is_newest(&self, decision: u64) -> bool {
        self.newest.load(Ordering::SeqCst) == decision
    }
}

#[cfg(test)]
mod tests;
