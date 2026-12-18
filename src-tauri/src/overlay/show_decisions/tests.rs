use super::*;

#[test]
fn applies_the_newest_decision() {
    let show_decisions = ShowDecisions::default();
    show_decisions.next();
    let newest = show_decisions.next();

    assert!(show_decisions.is_newest(newest));
}

#[test]
fn ignores_a_decision_that_a_newer_one_replaced() {
    let show_decisions = ShowDecisions::default();
    let older = show_decisions.next();
    show_decisions.next();

    assert!(!show_decisions.is_newest(older));
}
