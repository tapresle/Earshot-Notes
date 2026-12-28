use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Default)]
pub struct Imports {
    running: Mutex<HashMap<u64, Arc<AtomicBool>>>,
}

pub struct RunningImport<'a> {
    imports: &'a Imports,
    id: u64,
    pub cancelled: Arc<AtomicBool>,
}

impl Imports {
    pub fn start(&self, id: u64) -> RunningImport<'_> {
        let cancelled = Arc::new(AtomicBool::new(false));
        self.lock().insert(id, Arc::clone(&cancelled));
        RunningImport {
            imports: self,
            id,
            cancelled,
        }
    }

    pub fn cancel(&self, id: u64) -> bool {
        match self.lock().get(&id) {
            Some(cancelled) => {
                cancelled.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u64, Arc<AtomicBool>>> {
        self.running.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Drop for RunningImport<'_> {
    fn drop(&mut self) {
        self.imports.lock().remove(&self.id);
    }
}

#[cfg(test)]
mod tests;
