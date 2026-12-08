//! A tab dragged out of its window: dropped outside, it opens in a new window there.
//!
//! The window the drag started in keeps getting the pointer while the button is down
//! (the OS hands it the drag), with positions outside its rect, so it decides alone.

use egui::{Pos2, Rect, Vec2};

/// How far outside the window a tab has to be to leave it (points): a drag that only
/// overshoots the edge stays.
const MARGIN: f32 = 24.0;

/// Where the new window's top left goes relative to the pointer: its tab bar under it.
const GRAB: Vec2 = Vec2::new(80.0, 20.0);

/// The pointer (window points) is far enough outside the window (`window`, its content
/// rect) to take a tab out.
pub fn outside(window: Rect, pointer: Pos2) -> bool {
    !window.expand(MARGIN).contains(pointer)
}

/// The new window's position on the screen (points) for a drop at `pointer`, given
/// where the dragged-from window's content is on the screen (`None` where the system
/// doesn't say, e.g. Wayland: the new window goes where the system puts it).
pub fn new_window_at(window_on_screen: Option<Pos2>, pointer: Pos2) -> Option<Pos2> {
    window_on_screen.map(|origin| origin + pointer.to_vec2() - GRAB)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn a_tab_leaves_past_the_margin() {
        let window = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 800.0));
        assert!(!outside(window, pos2(500.0, 400.0)));
        assert!(!outside(window, pos2(1010.0, 400.0)), "just past the edge stays");
        assert!(outside(window, pos2(1100.0, 400.0)));
        assert!(outside(window, pos2(500.0, -60.0)));
    }

    #[test]
    fn the_new_window_opens_under_the_pointer() {
        let at = new_window_at(Some(pos2(100.0, 50.0)), pos2(1200.0, 300.0)).unwrap();
        assert_eq!(at, pos2(100.0 + 1200.0 - GRAB.x, 50.0 + 300.0 - GRAB.y));
        assert_eq!(new_window_at(None, pos2(1200.0, 300.0)), None);
    }
}
