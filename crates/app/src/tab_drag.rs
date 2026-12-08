//! A tab dragged out of its window: dropped onto another window of the project, it goes
//! there; dropped elsewhere, it opens in a new window there.
//!
//! The window the drag started in keeps getting the pointer while the button is down
//! (the OS hands it the drag), with positions outside its rect, so it decides: it finds
//! the window under the pointer from where the windows say they are on the screen, and
//! tells it ([`TabDrag`]) so it shows where the tab would go.

use egui::{Pos2, Rect, Vec2, ViewportId};

/// A tab dragged over another window of the project, for that window to show where it
/// goes.
#[derive(Clone, Debug, PartialEq)]
pub struct TabDrag {
    pub from: ViewportId,
    pub to: ViewportId,
    /// The pointer on the screen (points).
    pub at: Pos2,
    pub title: String,
}

/// Where a tab dragged out of its window goes when dropped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drop {
    /// Into a new window, its top left here on the screen if known.
    NewWindow(Option<Pos2>),
    /// Into that window, into the tab group under this point (on the screen).
    Window(ViewportId, Pos2),
}

/// The window under `at` (on the screen) among `windows` (id, where it is, when it last
/// had the keyboard): the one used last where they overlap.
pub fn window_at<I: Copy>(at: Pos2, windows: impl IntoIterator<Item = (I, Option<Rect>, u64)>) -> Option<I> {
    windows
        .into_iter()
        .filter(|(_, rect, _)| rect.is_some_and(|r| r.contains(at)))
        .max_by_key(|(_, _, used)| *used)
        .map(|(id, _, _)| id)
}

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
    fn the_window_under_the_pointer_used_last_takes_it() {
        let r = |x: f32, y: f32| Some(Rect::from_min_size(pos2(x, y), egui::vec2(100.0, 100.0)));
        let windows = [(1, r(0.0, 0.0), 5), (2, r(50.0, 50.0), 7), (3, None, 9)];
        assert_eq!(window_at(pos2(10.0, 10.0), windows), Some(1));
        assert_eq!(window_at(pos2(70.0, 70.0), windows), Some(2), "overlap: the one used last");
        assert_eq!(window_at(pos2(500.0, 500.0), windows), None);
    }

    #[test]
    fn the_new_window_opens_under_the_pointer() {
        let at = new_window_at(Some(pos2(100.0, 50.0)), pos2(1200.0, 300.0)).unwrap();
        assert_eq!(at, pos2(100.0 + 1200.0 - GRAB.x, 50.0 + 300.0 - GRAB.y));
        assert_eq!(new_window_at(None, pos2(1200.0, 300.0)), None);
    }
}
