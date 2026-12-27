//! In tests each thread has its own language, so one that switches it does not disturb others.

use std::cell::Cell;
thread_local! {
    static ENGLISH: Cell<bool> = const { Cell::new(false) };
}
pub fn set(on: bool) {
    ENGLISH.with(|e| e.set(on));
}
pub fn get() -> bool {
    ENGLISH.with(Cell::get)
}
