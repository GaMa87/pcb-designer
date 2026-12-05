//! Windows: our own title strip, as on macOS (`title_bar.rs`), with the menus in it: app
//! icon and menus on the left, the project name in the middle, the window buttons on the
//! right.
//!
//! The window keeps its native frame (shadow, rounded corners, the resize borders outside
//! it, Snap). A subclass of winit's window procedure (`win::proc_`) makes the title bar
//! part of the client area (`WM_NCCALCSIZE`) and tells Windows what the strip's parts are
//! (`WM_NCHITTEST`, from the [`Layout`] the strip publishes each frame): the empty strip
//! is the caption (dragging, double-click, the system menu, Aero Snap), its top edge the
//! resize border, and the window buttons Windows' own (`HTMAXBUTTON` shows the Snap
//! layouts). Mouse input on those buttons comes as non-client messages egui never sees:
//! the subclass tracks hover and presses, and acts on a click; the strip paints the
//! buttons from that state.

use std::sync::Mutex;

use egui::{Color32, Pos2, Rect, Stroke, TextureHandle, pos2, vec2};

use crate::menu::{self, Cmd, Menu};
use crate::theme;

/// Height of the strip (points), as Windows 11's caption buttons.
const HEIGHT: f32 = 32.0;
/// Width of a window button (points).
const BUTTON_WIDTH: f32 = 46.0;
/// Size of the app icon (points).
const ICON: f32 = 16.0;

/// A window button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// What a point of the window is to Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// egui's: the menus, and everything below the strip.
    Client,
    /// The title bar: drags the window.
    Caption,
    Top,
    TopLeft,
    TopRight,
    Button(Button),
}

/// The strip's parts from the last frame, in physical pixels of the client area.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Height of the strip; 0 without one (full screen, before the first frame).
    pub height: f32,
    /// Width of the window.
    pub width: f32,
    /// Parts egui handles (the menus).
    pub client: Vec<Rect>,
    pub buttons: Vec<(Button, Rect)>,
    /// A menu is open: a click anywhere but the window buttons goes to egui (and closes
    /// it), not to Windows.
    pub menu_open: bool,
}

impl Layout {
    const EMPTY: Layout = Layout { height: 0.0, width: 0.0, client: Vec::new(), buttons: Vec::new(), menu_open: false };

    /// What `p` is, with a resize border `border` high along the top (0 when maximized).
    pub fn hit(&self, p: Pos2, border: f32) -> Hit {
        if p.y >= self.height {
            return Hit::Client;
        }
        if p.y < border {
            let corner = 2.0 * border;
            return if p.x < corner {
                Hit::TopLeft
            } else if p.x >= self.width - corner {
                Hit::TopRight
            } else {
                Hit::Top
            };
        }
        if let Some((b, _)) = self.buttons.iter().find(|(_, r)| r.contains(p)) {
            return Hit::Button(*b);
        }
        if self.menu_open || self.client.iter().any(|r| r.contains(p)) { Hit::Client } else { Hit::Caption }
    }
}

/// Between the strip (egui) and the window procedure; both run on the main thread.
struct Shared {
    layout: Layout,
    hover: Option<Button>,
    pressed: Option<Button>,
    /// To repaint when the hover or press changes.
    ctx: Option<egui::Context>,
}

static SHARED: Mutex<Shared> = Mutex::new(Shared { layout: Layout::EMPTY, hover: None, pressed: None, ctx: None });

fn shared<R>(f: impl FnOnce(&mut Shared) -> R) -> R {
    f(&mut SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Sets the hover and press state, repainting when it changed.
fn set_state(hover: Option<Button>, pressed: Option<Option<Button>>) {
    let ctx = shared(|s| {
        let pressed = pressed.unwrap_or(s.pressed);
        let changed = s.hover != hover || s.pressed != pressed;
        s.hover = hover;
        s.pressed = pressed;
        changed.then(|| s.ctx.clone()).flatten()
    });
    // Outside the lock: a repaint request may wake the event loop.
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
}

#[derive(Default)]
pub struct TitleBar {
    icon: Option<TextureHandle>,
    installed: bool,
}

impl TitleBar {
    /// Draws the strip (`gap` below it, in the window background) and returns the menu
    /// command picked.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        frame: &eframe::Frame,
        menus: &[Menu],
        name: &str,
        edited: bool,
        gap: f32,
    ) -> Option<Cmd> {
        let ctx = ui.ctx().clone();
        if !self.installed {
            self.installed = true;
            shared(|s| s.ctx = Some(ctx.clone()));
            win::install(frame);
        }
        let icon = self.icon(&ctx).id();
        let (fullscreen, maximized, focused) = ctx.input(|i| {
            let v = i.viewport();
            (v.fullscreen.unwrap_or(false), v.maximized.unwrap_or(false), v.focused.unwrap_or(true))
        });
        let (hover, pressed) = shared(|s| (s.hover, s.pressed));
        egui::Panel::top("title bar")
            .frame(egui::Frame::NONE.fill(theme::window_bg()))
            .show_separator_line(false)
            .exact_size(HEIGHT + gap)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let strip = Rect::from_min_size(rect.min, vec2(rect.width(), HEIGHT));
                let text = if focused { ui.visuals().text_color() } else { theme::text_dim() };

                let icon_rect = Rect::from_center_size(pos2(strip.left() + 18.0, strip.center().y), vec2(ICON, ICON));
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let tint = if focused { Color32::WHITE } else { Color32::from_white_alpha(160) };
                ui.painter().image(icon, icon_rect, uv, tint);

                let buttons: Vec<(Button, Rect)> = if fullscreen {
                    Vec::new()
                } else {
                    [Button::Close, Button::Maximize, Button::Minimize]
                        .into_iter()
                        .enumerate()
                        .map(|(i, b)| {
                            let right = strip.right() - i as f32 * BUTTON_WIDTH;
                            (
                                b,
                                Rect::from_min_max(
                                    pos2(right - BUTTON_WIDTH, strip.top()),
                                    pos2(right, strip.bottom()),
                                ),
                            )
                        })
                        .collect()
                };
                let buttons_left = buttons.iter().map(|(_, r)| r.left()).fold(strip.right(), f32::min);

                let menu_rect =
                    Rect::from_min_max(pos2(icon_rect.right() + 8.0, strip.top()), pos2(buttons_left, strip.bottom()));
                let menu_ui = ui.scope_builder(
                    egui::UiBuilder::new().max_rect(menu_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| menu::bar_ui(ui, menus),
                );
                let (picked, menu_buttons) = menu_ui.inner;
                // The menus' buttons only: the bar itself is as wide as the room it gets.
                let menu_buttons = if menu_buttons.is_positive() {
                    Rect::from_x_y_ranges(menu_buttons.x_range(), strip.y_range())
                } else {
                    Rect::from_min_size(menu_rect.min, vec2(0.0, HEIGHT))
                };
                let menus_right = menu_buttons.right();

                title(ui, strip, menus_right, buttons_left, name, edited, text);
                for (b, r) in &buttons {
                    paint_button(ui, *b, *r, maximized, hover == Some(*b), pressed == Some(*b), text);
                }

                let ppp = ctx.pixels_per_point();
                let px =
                    |r: Rect| Rect::from_min_max((r.min.to_vec2() * ppp).to_pos2(), (r.max.to_vec2() * ppp).to_pos2());
                let layout = Layout {
                    height: if fullscreen { 0.0 } else { rect.bottom() * ppp },
                    width: rect.right() * ppp,
                    client: vec![px(menu_buttons)],
                    buttons: buttons.iter().map(|(b, r)| (*b, px(*r))).collect(),
                    menu_open: egui::Popup::is_any_open(&ctx),
                };
                shared(|s| s.layout = layout);
                picked
            })
            .inner
    }

    fn icon(&mut self, ctx: &egui::Context) -> &TextureHandle {
        // 64² (4× the drawn size): sharp at high DPI with linear filtering.
        self.icon.get_or_insert_with(|| crate::icons::app_icon(ctx, 64))
    }
}

/// The project name, centred in the window like a native title but clear of the menus
/// and buttons (left out when there's no room), with a dot for unsaved changes.
fn title(ui: &egui::Ui, strip: Rect, left: f32, right: f32, name: &str, edited: bool, text: Color32) {
    let painter = ui.painter();
    let font = egui::FontId::proportional(13.0);
    let name = painter.layout_no_wrap(name.to_string(), font.clone(), text);
    let dot = edited.then(|| painter.layout_no_wrap(" •".to_string(), font, theme::text_dim()));
    let width = name.size().x + dot.as_ref().map_or(0.0, |d| d.size().x);
    let x = (strip.center().x - width / 2.0).max(left + 16.0);
    if x + width > right - 16.0 {
        return;
    }
    let y = strip.center().y - name.size().y / 2.0;
    let name_w = name.size().x;
    painter.galley(pos2(x, y), name, text);
    if let Some(d) = dot {
        painter.galley(pos2(x + name_w, y), d, theme::text_dim());
    }
}

/// A window button with its glyph, as Windows 11 draws them (10 points, hairline).
fn paint_button(ui: &egui::Ui, b: Button, r: Rect, maximized: bool, hover: bool, pressed: bool, text: Color32) {
    let painter = ui.painter();
    let (bg, fg) = match (b, hover, pressed) {
        (Button::Close, true, false) => (theme::CLOSE_HOVER, Color32::WHITE),
        (Button::Close, _, true) => (theme::CLOSE_PRESSED, Color32::WHITE),
        (_, true, false) => (theme::caption_hover(), text),
        (_, _, true) => (theme::caption_pressed(), text),
        _ => (Color32::TRANSPARENT, text),
    };
    painter.rect_filled(r, 0.0, bg);
    let stroke = Stroke::new(1.0, fg);
    // Hairlines on pixel centres stay sharp.
    let c = pos2(painter.round_to_pixel_center(r.center().x), painter.round_to_pixel_center(r.center().y));
    let s = 5.0;
    match b {
        Button::Minimize => {
            painter.line_segment([pos2(c.x - s, c.y), pos2(c.x + s, c.y)], stroke);
        }
        Button::Maximize if maximized => {
            // Restore: a window in front of another.
            let front = Rect::from_min_max(pos2(c.x - s, c.y - s + 2.0), pos2(c.x + s - 2.0, c.y + s));
            painter.rect_stroke(front, 1.0, stroke, egui::StrokeKind::Middle);
            let back = vec![
                pos2(c.x - s + 2.0, front.top()),
                pos2(c.x - s + 2.0, c.y - s),
                pos2(c.x + s, c.y - s),
                pos2(c.x + s, c.y + s - 2.0),
                pos2(front.right(), c.y + s - 2.0),
            ];
            painter.add(egui::Shape::line(back, stroke));
        }
        Button::Maximize => {
            let rect = Rect::from_center_size(c, vec2(2.0 * s, 2.0 * s));
            painter.rect_stroke(rect, 1.0, stroke, egui::StrokeKind::Middle);
        }
        Button::Close => {
            painter.line_segment([pos2(c.x - s, c.y - s), pos2(c.x + s, c.y + s)], stroke);
            painter.line_segment([pos2(c.x - s, c.y + s), pos2(c.x + s, c.y - s)], stroke);
        }
    }
}

mod win {
    use super::{Button, Hit, set_state, shared};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, GetWindowRect, HTCAPTION, HTCLIENT, HTCLOSE, HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT,
        HTTOPRIGHT, IsZoomed, NCCALCSIZE_PARAMS, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE,
        SM_CXPADDEDBORDER, SM_CYSIZEFRAME, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SetWindowPlacement, SetWindowPos, WINDOWPLACEMENT, WM_LBUTTONUP, WM_NCCALCSIZE, WM_NCHITTEST,
        WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_SYSCOMMAND,
    };

    /// Subclasses the window, and keeps its client size (the title bar becomes client
    /// area, which would make the window taller than the size it was opened with).
    pub fn install(frame: &eframe::Frame) {
        let Ok(handle) = frame.window_handle() else { return };
        let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
        let hwnd = h.hwnd.get() as HWND;
        // SAFETY: a window of this thread, alive while the app runs; plain Win32 calls on
        // local structs.
        unsafe {
            let grown = caption_height(hwnd);
            if SetWindowSubclass(hwnd, Some(proc_), 1, 0) == 0 {
                log::warn!("title bar: can't subclass the window");
                return;
            }
            let flags = SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, flags);
            if grown <= 0 {
                return;
            }
            if IsZoomed(hwnd) != 0 {
                let mut p: WINDOWPLACEMENT = std::mem::zeroed();
                p.length = size_of::<WINDOWPLACEMENT>() as u32;
                if GetWindowPlacement(hwnd, &mut p) != 0 {
                    p.rcNormalPosition.bottom -= grown;
                    SetWindowPlacement(hwnd, &p);
                }
            } else {
                let mut r: RECT = std::mem::zeroed();
                GetWindowRect(hwnd, &mut r);
                let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, r.right - r.left, r.bottom - r.top - grown, flags);
            }
        }
    }

    /// Distance from the window's top to its client area's (the system title bar).
    unsafe fn caption_height(hwnd: HWND) -> i32 {
        // SAFETY: as `install`'s.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            let mut p = POINT { x: 0, y: 0 };
            if GetWindowRect(hwnd, &mut r) == 0 || ClientToScreen(hwnd, &mut p) == 0 {
                return 0;
            }
            p.y - r.top
        }
    }

    /// Height of the resize frame at the window's DPI (physical pixels).
    unsafe fn frame_height(hwnd: HWND) -> i32 {
        // SAFETY: plain Win32 calls.
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
        }
    }

    fn button(hit: WPARAM) -> Option<Button> {
        match hit as u32 {
            HTMINBUTTON => Some(Button::Minimize),
            HTMAXBUTTON => Some(Button::Maximize),
            HTCLOSE => Some(Button::Close),
            _ => None,
        }
    }

    unsafe extern "system" fn proc_(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: messages of our window; `lparam` points to what each message says.
        unsafe {
            match msg {
                // Windows' frame on the left, right and bottom; the top is ours (inset by
                // the frame when maximized: the window then reaches past the screen's edge).
                WM_NCCALCSIZE if wparam != 0 => {
                    let params = lparam as *mut NCCALCSIZE_PARAMS;
                    let top = (*params).rgrc[0].top;
                    let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                    if r != 0 {
                        return r;
                    }
                    (*params).rgrc[0].top = top + if IsZoomed(hwnd) != 0 { frame_height(hwnd) } else { 0 };
                    return 0;
                }
                WM_NCHITTEST => {
                    let r = DefSubclassProc(hwnd, msg, wparam, lparam);
                    if r != HTCLIENT as LRESULT {
                        return r;
                    }
                    let mut p =
                        POINT { x: (lparam & 0xffff) as i16 as i32, y: ((lparam >> 16) & 0xffff) as i16 as i32 };
                    ScreenToClient(hwnd, &mut p);
                    let border = if IsZoomed(hwnd) != 0 { 0.0 } else { frame_height(hwnd) as f32 };
                    let hit = shared(|s| s.layout.hit(egui::pos2(p.x as f32, p.y as f32), border));
                    return match hit {
                        Hit::Client => HTCLIENT,
                        Hit::Caption => HTCAPTION,
                        Hit::Top => HTTOP,
                        Hit::TopLeft => HTTOPLEFT,
                        Hit::TopRight => HTTOPRIGHT,
                        Hit::Button(Button::Minimize) => HTMINBUTTON,
                        Hit::Button(Button::Maximize) => HTMAXBUTTON,
                        Hit::Button(Button::Close) => HTCLOSE,
                    } as LRESULT;
                }
                WM_NCMOUSEMOVE => {
                    // For WM_NCMOUSELEAVE.
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                    set_state(button(wparam), None);
                }
                WM_NCMOUSELEAVE => set_state(None, Some(None)),
                // Windows' own handling would draw its classic buttons.
                WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button(wparam).is_some() => {
                    set_state(button(wparam), Some(button(wparam)));
                    return 0;
                }
                WM_NCLBUTTONUP if button(wparam).is_some() => {
                    let b = button(wparam);
                    let pressed = shared(|s| s.pressed);
                    set_state(b, Some(None));
                    if pressed == b {
                        let command = match b {
                            Some(Button::Minimize) => SC_MINIMIZE,
                            Some(Button::Maximize) if IsZoomed(hwnd) != 0 => SC_RESTORE,
                            Some(Button::Maximize) => SC_MAXIMIZE,
                            _ => SC_CLOSE,
                        };
                        PostMessageW(hwnd, WM_SYSCOMMAND, command as WPARAM, 0);
                    }
                    return 0;
                }
                // A press on a button released elsewhere.
                WM_NCLBUTTONUP | WM_LBUTTONUP => {
                    let hover = shared(|s| s.hover);
                    set_state(hover, Some(None));
                }
                _ => {}
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1000×40 px strip: menus at 30..200, the buttons on the right.
    fn layout() -> Layout {
        Layout {
            height: 40.0,
            width: 1000.0,
            client: vec![Rect::from_min_max(pos2(30.0, 0.0), pos2(200.0, 32.0))],
            buttons: vec![
                (Button::Close, Rect::from_min_max(pos2(954.0, 0.0), pos2(1000.0, 32.0))),
                (Button::Maximize, Rect::from_min_max(pos2(908.0, 0.0), pos2(954.0, 32.0))),
                (Button::Minimize, Rect::from_min_max(pos2(862.0, 0.0), pos2(908.0, 32.0))),
            ],
            menu_open: false,
        }
    }

    #[test]
    fn the_strip_is_caption_menus_and_buttons() {
        let l = layout();
        assert_eq!(l.hit(pos2(500.0, 16.0), 0.0), Hit::Caption);
        assert_eq!(l.hit(pos2(10.0, 16.0), 0.0), Hit::Caption, "the icon");
        assert_eq!(l.hit(pos2(100.0, 16.0), 0.0), Hit::Client, "a menu");
        assert_eq!(l.hit(pos2(930.0, 16.0), 0.0), Hit::Button(Button::Maximize));
        assert_eq!(l.hit(pos2(990.0, 2.0), 0.0), Hit::Button(Button::Close), "the corner, maximized");
        assert_eq!(l.hit(pos2(500.0, 36.0), 0.0), Hit::Caption, "the gap below");
        assert_eq!(l.hit(pos2(500.0, 40.0), 0.0), Hit::Client, "below the strip");
    }

    #[test]
    fn the_top_edge_resizes() {
        let l = layout();
        assert_eq!(l.hit(pos2(500.0, 3.0), 8.0), Hit::Top);
        assert_eq!(l.hit(pos2(100.0, 3.0), 8.0), Hit::Top, "over a menu");
        assert_eq!(l.hit(pos2(5.0, 3.0), 8.0), Hit::TopLeft);
        assert_eq!(l.hit(pos2(995.0, 3.0), 8.0), Hit::TopRight);
        assert_eq!(l.hit(pos2(995.0, 10.0), 8.0), Hit::Button(Button::Close));
    }

    #[test]
    fn an_open_menu_takes_the_clicks() {
        let l = Layout { menu_open: true, ..layout() };
        assert_eq!(l.hit(pos2(500.0, 16.0), 0.0), Hit::Client);
        assert_eq!(l.hit(pos2(980.0, 16.0), 0.0), Hit::Button(Button::Close));
    }

    #[test]
    fn no_strip_is_all_client() {
        let l = Layout::default();
        assert_eq!(l.hit(pos2(500.0, 3.0), 8.0), Hit::Client);
    }
}
