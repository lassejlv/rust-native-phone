use std::cell::Cell;

#[derive(Default)]
pub(crate) struct Stack {
    pub(crate) screens: Cell<usize>,
    pub(crate) transitioning: Cell<bool>,
}

impl Stack {
    pub(crate) fn did_show(&self, depth: impl Fn() -> usize, mut back: impl FnMut()) {
        self.transitioning.set(false);
        loop {
            let described = self.screens.get();
            if depth() >= described {
                break;
            }
            back();
            if self.screens.get() >= described {
                break;
            }
        }
    }
}
