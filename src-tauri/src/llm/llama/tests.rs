use super::*;

#[test]
fn uses_no_more_threads_than_cores() {
    let cores = std::thread::available_parallelism().unwrap().get();

    assert_eq!(threads() as usize, cores.min(DEFAULT_THREADS));
}
