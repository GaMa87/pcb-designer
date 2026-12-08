//! Ids for widgets and for state kept in egui's memory.
//!
//! Ids made from a `Ui` are a window's own (every OS window has its own root), but an id
//! made from a name alone is the same in all of them: two windows of a project would
//! share the scroll position of their project trees and the caret of their search
//! fields. [`unique`] mixes the window being drawn into the name.

use std::cell::Cell;

thread_local! {
    static WINDOW: Cell<egui::ViewportId> = const { Cell::new(egui::ViewportId::ROOT) };
}

/// The window whose frame begins: ids made from now on are its own.
pub fn set_window(id: egui::ViewportId) {
    WINDOW.set(id);
}

/// An id from a name, for the window being drawn. Use it instead of `egui::Id::unique`.
pub fn unique(source: impl std::hash::Hash + std::fmt::Debug) -> egui::Id {
    egui::Id::unique((WINDOW.get(), source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_per_window() {
        let first = unique("search");
        assert_eq!(first, unique("search"));
        set_window(egui::ViewportId::from_hash_of("second"));
        assert_ne!(first, unique("search"));
        set_window(egui::ViewportId::ROOT);
        assert_eq!(first, unique("search"));
    }
}
