use super::*;

#[test]
fn watches_and_stops_watching_the_output_device() {
    let watcher = OutputDeviceWatcher::start(|| {}).unwrap();
    drop(watcher);
}
