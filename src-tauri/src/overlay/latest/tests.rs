use super::*;

#[test]
fn applies_the_newest_decision() {
    let latest = Latest::default();
    latest.next();
    let newest = latest.next();

    assert!(latest.is_newest(newest));
}

#[test]
fn ignores_a_decision_that_a_newer_one_replaced() {
    let latest = Latest::default();
    let older = latest.next();
    latest.next();

    assert!(!latest.is_newest(older));
}
