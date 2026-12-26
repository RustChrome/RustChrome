//! Tabs in the title bar: drop the system caption and draw our own buttons.
//!
//! The window keeps `WS_OVERLAPPEDWINDOW`, so DWM still provides the shadow,
//! rounded corners, side/bottom resize borders, snapping and the system menu.
//! Only the caption goes away, by handing its area to the client in
//! `WM_NCCALCSIZE`. Three pieces replace it:
//!
//! * a thin strip above the chrome webview, owned by the main window, which is
//!   the top resize edge (a webview covering it would swallow the mouse),
//! * `app-region: drag` in `chrome.html`, which makes the tab strip the caption,
//! * a native child window with the minimise/maximise/close buttons. It is not
//!   HTML because Windows 11 only offers Snap Layouts to a window that answers
//!   `WM_NCHITTEST` with `HTMAXBUTTON`.
//!
//! # Unsafe contract
//!
//! Same as `window.rs`: everything runs on the UI thread. State lives in this
//! module rather than in `App` because `SetWindowPos` sends `WM_NCCALCSIZE`
//! synchronously, while `App` is already borrowed.

use std::cell::Cell;

use rc_core::themes::Palette;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetActiveWindow, TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::window;

const CLASS: PCWSTR = w!("RustChromeCaptionButtons");

/// CSS pixels, so they line up with `chrome.html`: the strip plus the header's
/// height is what the header measures under a system title bar.
const RESIZE_STRIP: f64 = 4.0;
const HEADER_HEIGHT: f64 = 36.0;
const BUTTON_WIDTH: f64 = 46.0;

const BUTTONS: [u32; 3] = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];

// Windows' own colours for the close button, the same in every theme.
const CLOSE_HOVER: COLORREF = COLORREF(0x001C_2BC4);
const CLOSE_PRESSED: COLORREF = COLORREF(0x0030_3CC8);
const WHITE: COLORREF = COLORREF(0x00FF_FFFF);

#[derive(Clone, Copy)]
struct Colors {
    bg: COLORREF,
    hover: COLORREF,
    fg: COLORREF,
    inactive: COLORREF,
}

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static BUTTON_HWND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    /// Hit-test codes of the hovered and pressed buttons; 0 is none.
    static HOVER: Cell<u32> = const { Cell::new(0) };
    static PRESSED: Cell<u32> = const { Cell::new(0) };
    static COLORS: Cell<Colors> = const { Cell::new(Colors {
        bg: COLORREF(0x00E6_E1DE),
        hover: COLORREF(0x00D9_D3CF),
        fg: COLORREF(0x0024_2120),
        inactive: COLORREF(0x0068_635F),
    }) };
}

pub fn enabled() -> bool {
    ENABLED.get()
}

/// Switch between the system title bar and tabs in the title bar.
pub fn set_enabled(hwnd: HWND, on: bool) {
    ENABLED.set(on);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
    layout(hwnd);
}

pub fn set_palette(hwnd: HWND, p: &Palette) {
    COLORS.set(Colors {
        bg: colorref(p.header),
        hover: colorref(p.header_hover),
        fg: colorref(p.fg),
        inactive: colorref(p.tab),
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
    repaint_buttons();
}

/// `#rrggbb` to `0x00BBGGRR`. The palette tests guarantee the format.
fn colorref(hex: &str) -> COLORREF {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    COLORREF((rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16) & 0xFF)
}

fn px(hwnd: HWND, css: f64) -> i32 {
    (css * window::dpi_scale(hwnd)).round() as i32
}

fn is_maximized(hwnd: HWND) -> bool {
    unsafe { IsZoomed(hwnd).as_bool() }
}

/// Where the chrome webview starts. Zero with a system title bar, and when
/// maximised, where there is no edge to drag and tabs should touch the screen top.
pub fn top_inset(hwnd: HWND) -> i32 {
    if enabled() && !is_maximized(hwnd) {
        px(hwnd, RESIZE_STRIP)
    } else {
        0
    }
}

pub fn create_buttons(parent: HWND, hinst: HINSTANCE) -> Result<()> {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(buttons_proc),
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(hinst),
            None,
        )?;
        BUTTON_HWND.set(hwnd);
    }
    Ok(())
}

/// Keep the buttons in the top right corner, above the webviews.
pub fn layout(parent: HWND) {
    let hwnd = BUTTON_HWND.get();
    if hwnd.is_invalid() {
        return;
    }
    unsafe {
        if !enabled() {
            let _ = ShowWindow(hwnd, SW_HIDE);
            return;
        }
        let (client_w, _) = window::client_size(parent);
        let width = px(parent, BUTTON_WIDTH) * BUTTONS.len() as i32;
        let height = top_inset(parent) + px(parent, HEADER_HEIGHT);
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOP),
            client_w - width,
            0,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    repaint_buttons();
}

fn repaint_buttons() {
    let hwnd = BUTTON_HWND.get();
    if !hwnd.is_invalid() {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }
}

fn point(lp: LPARAM) -> POINT {
    POINT {
        x: lp.0 as i16 as i32,
        y: (lp.0 >> 16) as i16 as i32,
    }
}

/// Main-window messages. `None` means "not ours, carry on".
pub fn handle_frame_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !enabled() {
        return None;
    }
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp.0 != 0 => {
                let params = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                let top = params.rgrc[0].top;
                let res = DefWindowProcW(hwnd, msg, wp, lp);
                // Keep the side and bottom borders, reclaim the caption. A
                // maximised window hangs over the screen edge by its frame.
                params.rgrc[0].top = top;
                if is_maximized(hwnd) {
                    let dpi = GetDpiForWindow(hwnd);
                    params.rgrc[0].top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                        + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                }
                Some(res)
            }
            WM_NCHITTEST => {
                let mut p = point(lp);
                let _ = ScreenToClient(hwnd, &mut p);
                let (w, h) = window::client_size(hwnd);
                if p.x < 0 || p.x >= w || p.y < 0 || p.y >= h {
                    return None;
                }
                let corner = px(hwnd, 8.0);
                let hit = if p.y >= top_inset(hwnd) {
                    HTCLIENT
                } else if p.x < corner {
                    HTTOPLEFT
                } else if p.x >= w - corner {
                    HTTOPRIGHT
                } else {
                    HTTOP
                };
                Some(LRESULT(hit as isize))
            }
            WM_ERASEBKGND => {
                let hdc = HDC(wp.0 as *mut _);
                let (w, h) = window::client_size(hwnd);
                let split = top_inset(hwnd);
                fill(hdc, &rect(0, 0, w, split), COLORS.get().bg);
                FillRect(hdc, &rect(0, split, w, h), GetSysColorBrush(COLOR_WINDOW));
                Some(LRESULT(1))
            }
            WM_ACTIVATE => {
                repaint_buttons();
                None
            }
            _ => None,
        }
    }
}

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

unsafe fn fill(hdc: HDC, r: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, r, brush);
    let _ = DeleteObject(brush.into());
}

/// Button under a client point, or the resize edge above them.
fn button_at(hwnd: HWND, parent: HWND, p: POINT) -> u32 {
    if p.y < top_inset(parent) {
        return HTTOP;
    }
    let (w, _) = window::client_size(hwnd);
    let i = p.x * BUTTONS.len() as i32 / w.max(1);
    BUTTONS[i.clamp(0, BUTTONS.len() as i32 - 1) as usize]
}

unsafe extern "system" fn buttons_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let parent = GetParent(hwnd).unwrap_or_default();
    let hit = wp.0 as u32;
    match msg {
        WM_NCHITTEST => {
            let mut p = point(lp);
            let _ = ScreenToClient(hwnd, &mut p);
            LRESULT(button_at(hwnd, parent, p) as isize)
        }
        WM_NCMOUSEMOVE => {
            if HOVER.replace(hit) != hit {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut track);
                repaint_buttons();
            }
            LRESULT(0)
        }
        WM_NCMOUSELEAVE => {
            HOVER.set(0);
            PRESSED.set(0);
            repaint_buttons();
            LRESULT(0)
        }
        // Never reaches DefWindowProc: that would run its own caption-button
        // loop against this child window instead of the browser window.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
            if BUTTONS.contains(&hit) {
                PRESSED.set(hit);
                repaint_buttons();
            } else {
                let _ = PostMessageW(Some(parent), msg, wp, lp);
            }
            LRESULT(0)
        }
        WM_NCLBUTTONUP => {
            if PRESSED.replace(0) == hit {
                let command = match hit {
                    HTMINBUTTON => Some(SC_MINIMIZE),
                    HTMAXBUTTON if is_maximized(parent) => Some(SC_RESTORE),
                    HTMAXBUTTON => Some(SC_MAXIMIZE),
                    HTCLOSE => Some(SC_CLOSE),
                    _ => None,
                };
                if let Some(c) = command {
                    let _ =
                        PostMessageW(Some(parent), WM_SYSCOMMAND, WPARAM(c as usize), LPARAM(0));
                }
            }
            repaint_buttons();
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint_buttons(hwnd, parent);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn paint_buttons(hwnd: HWND, parent: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let (w, h) = window::client_size(hwnd);
    let colors = COLORS.get();
    let active = GetActiveWindow() == parent;

    // Segoe Fluent Icons is Windows 11 only; MDL2 has the same code points.
    let mut font = HFONT::default();
    let mut old = HGDIOBJ::default();
    for face in ["Segoe Fluent Icons", "Segoe MDL2 Assets"] {
        font = CreateFontW(
            -px(parent, 10.0),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            &HSTRING::from(face),
        );
        old = SelectObject(hdc, font.into());
        let mut got = [0u16; 32];
        let n = GetTextFaceW(hdc, Some(&mut got)).max(1) as usize;
        if String::from_utf16_lossy(&got[..n.min(32)]).trim_end_matches('\0') == face {
            break;
        }
        if face != "Segoe MDL2 Assets" {
            SelectObject(hdc, old);
            let _ = DeleteObject(font.into());
        }
    }

    SetBkMode(hdc, TRANSPARENT);
    let each = w / BUTTONS.len() as i32;
    for (i, &button) in BUTTONS.iter().enumerate() {
        let left = i as i32 * each;
        let mut r = rect(left, 0, left + each, h);
        let hot = HOVER.get() == button;
        let pressed = hot && PRESSED.get() == button;
        let (bg, fg) = match (button, hot) {
            (HTCLOSE, true) if pressed => (CLOSE_PRESSED, WHITE),
            (HTCLOSE, true) => (CLOSE_HOVER, WHITE),
            (_, true) => (colors.hover, colors.fg),
            _ if active => (colors.bg, colors.fg),
            _ => (colors.bg, colors.inactive),
        };
        fill(hdc, &r, bg);
        SetTextColor(hdc, fg);
        let glyph = match button {
            HTMINBUTTON => 0xE921u16,
            HTMAXBUTTON if is_maximized(parent) => 0xE923,
            HTMAXBUTTON => 0xE922,
            _ => 0xE8BB,
        };
        DrawTextW(
            hdc,
            &mut [glyph],
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }

    SelectObject(hdc, old);
    let _ = DeleteObject(font.into());
    let _ = EndPaint(hwnd, &ps);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_colours_become_bgr() {
        assert_eq!(colorref("#dee1e6"), COLORREF(0x00E6_E1DE));
        assert_eq!(colorref("#ff0000"), COLORREF(0x0000_00FF));
    }

    #[test]
    fn negative_screen_coordinates_survive_unpacking() {
        // A monitor left of or above the primary one.
        let lp = LPARAM(((-20i32 as u16 as u32) << 16 | (-300i32 as u16 as u32)) as isize);
        let p = point(lp);
        assert_eq!((p.x, p.y), (-300, -20));
    }
}
