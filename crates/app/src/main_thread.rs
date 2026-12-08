//! A value that never leaves the thread that made it, inside state that has to be `Send`.
//!
//! Each window is drawn by a callback of its own (egui's deferred viewports), which
//! needs what the windows share to be `Send`. eframe calls them all on the main thread,
//! but the type system doesn't know: this wrapper holds what may only live there (the
//! macOS menu bar, whose handles are `Rc`s) and checks the thread on every access.

use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::thread::{self, ThreadId};

pub struct MainThread<T> {
    value: ManuallyDrop<T>,
    thread: ThreadId,
}

// SAFETY: the value is only reached on the thread that made it (`Deref` and `DerefMut`
// panic elsewhere) and only dropped there (elsewhere it leaks), so moving the wrapper to
// another thread never moves the value's use there.
unsafe impl<T> Send for MainThread<T> {}

impl<T> MainThread<T> {
    pub fn new(value: T) -> Self {
        MainThread { value: ManuallyDrop::new(value), thread: thread::current().id() }
    }

    fn check(&self) {
        assert_eq!(thread::current().id(), self.thread, "used off the thread that made it");
    }
}

impl<T> Deref for MainThread<T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.check();
        &self.value
    }
}

impl<T> DerefMut for MainThread<T> {
    fn deref_mut(&mut self) -> &mut T {
        self.check();
        &mut self.value
    }
}

impl<T> Drop for MainThread<T> {
    fn drop(&mut self) {
        if thread::current().id() == self.thread {
            // SAFETY: dropped once, here; the value isn't touched afterwards.
            unsafe { ManuallyDrop::drop(&mut self.value) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_on_its_thread_only() {
        let mut v = MainThread::new(std::rc::Rc::new(1));
        *v = std::rc::Rc::new(2);
        assert_eq!(**v, 2);
        let elsewhere = thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| **v));
            (r.is_err(), v)
        });
        let (panicked, v) = elsewhere.join().unwrap();
        assert!(panicked, "reached from another thread");
        assert_eq!(**v, 2);
    }
}
