//! UIKit only commits an interactive pop once its final controller is visible.

#[path = "../src/navigation/stack.rs"]
mod stack;

#[test]
fn reversing_an_edge_swipe_keeps_the_bar_and_stack_owned_by_the_current_screen() {
    let stack = stack::Stack::default();
    stack.screens.set(2);
    stack.transitioning.set(true);
    stack.did_show(|| 2, || panic!("a cancelled gesture must not send Back"));
    assert!(!stack.transitioning.get());
    assert_eq!(stack.screens.get(), 2);

    let mut messages = 0;
    stack.transitioning.set(true);
    stack.did_show(
        || 1,
        || {
            assert!(!stack.transitioning.get());
            messages += 1;
            stack.screens.set(1);
        },
    );
    assert_eq!(messages, 1);
    stack.did_show(|| 1, || panic!("the update already removed the screen"));
}

#[test]
fn a_back_handler_that_keeps_the_screen_does_not_loop() {
    let stack = stack::Stack::default();
    stack.screens.set(2);
    let mut messages = 0;
    stack.did_show(|| 1, || messages += 1);
    assert_eq!(messages, 1);
}
