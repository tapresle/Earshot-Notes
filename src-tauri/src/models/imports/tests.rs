use super::*;

fn is_cancelled(import: &RunningImport) -> bool {
    import.cancelled.load(Ordering::Relaxed)
}

#[test]
fn a_cancel_stops_only_the_import_that_it_names() {
    let imports = Imports::default();
    let first = imports.start(1);
    let second = imports.start(2);

    assert!(imports.cancel(2));

    assert!(!is_cancelled(&first));
    assert!(is_cancelled(&second));
}

#[test]
fn a_cancel_after_the_import_ended_does_nothing() {
    let imports = Imports::default();
    drop(imports.start(1));

    assert!(!imports.cancel(1));
}
