//! The interface language, shared by the whole program.

use std::sync::atomic::{AtomicBool, Ordering};
static ENGLISH: AtomicBool = AtomicBool::new(false);
pub fn set(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}
pub fn get() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
