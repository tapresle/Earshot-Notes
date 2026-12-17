use super::*;
use std::sync::{Arc, Mutex};

struct BlockedWriter {
    release: Option<Receiver<()>>,
    written: Written,
}

impl SampleWriter for BlockedWriter {
    fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        if let Some(release) = self.release.take() {
            let _ = release.recv();
        }
        self.written.lock().unwrap().extend_from_slice(samples);
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn finish(self: Box<Self>) -> io::Result<()> {
        Ok(())
    }
}

pub type Written = Arc<Mutex<Vec<f32>>>;

pub fn blocked_writer() -> (Box<dyn SampleWriter>, SyncSender<()>, Written) {
    let (release, released) = sync_channel(1);
    let written = Arc::new(Mutex::new(Vec::new()));
    let writer = BlockedWriter {
        release: Some(released),
        written: written.clone(),
    };
    (Box::new(writer), release, written)
}
