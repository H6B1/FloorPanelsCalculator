//! Tests of private parts of the `app` module.

// `super` is the parent module, so private items are visible here.
use super::*;

#[test]
fn steps_follow_the_specification() {
    // Order taken from the UX section of the specification (IDEA.md).
    assert_eq!(STEPS.first(), Some(&"Plan"));
    assert_eq!(STEPS.last(), Some(&"Results"));
    assert_eq!(STEPS.len(), 6);
}
