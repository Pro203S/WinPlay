use super::{SCALE, motion::Feedback, scaled};
use crate::{WinPlay, receiver::Phase};
use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::ScreenToClient, UI::{HiDpi::GetDpiForWindow, Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass}, WindowsAndMessaging::*}};

pub(super) const HEIGHT: f32 = 32.;
const LEFT: f32 = 10.;
const DIAMETER: f32 = 12.;
const GAP: f32 = 7.;

pub(super) fn bar(cx: &mut Context<WinPlay>) -> Div {
    let dot = |id, color| Feedback::opacity(div().id(id).size(scaled(DIAMETER)).rounded_full().bg(rgb(color)), 0.78);
    div().flex().items_center().w_full().h(scaled(HEIGHT)).flex_none().pl(scaled(LEFT)).gap(scaled(GAP))
        .child(dot("close", 0xff3535).on_click(|_, window, _| unsafe { PostMessageW(hwnd(window), WM_CLOSE, 0, 0); }))
        .child(dot("minimize", 0xffcc00).on_click(|_, window, _| unsafe { PostMessageW(hwnd(window), WM_SYSCOMMAND, SC_MINIMIZE as WPARAM, 0); }))
        .child(dot("maximize", 0x77ff00).on_click(cx.listener(|app, _, window, cx| {
            if app.phase == Phase::Live {
                app.toggle_fullscreen(window, cx);
            } else {
                let action = if window.is_maximized() { SW_RESTORE } else { SW_MAXIMIZE };
                unsafe { ShowWindowAsync(hwnd(window), action); }
            }
        })))
}

pub(crate) fn hwnd(window: &Window) -> HWND {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).expect("WinPlay window handle").as_raw() else {
        unreachable!("WinPlay requires a Win32 window");
    };
    handle.hwnd.get() as HWND
}

pub(crate) fn install(window: &Window) {
    let installed = unsafe { SetWindowSubclass(hwnd(window), Some(hit_test), 1, 0) };
    assert_ne!(installed, 0, "Could not install WinPlay title bar");
}

fn is_caption(hit: u32, x: i32, y: i32, dpi: u32) -> bool {
    // GPUI marks the first few rows of the visible bar as HTTOP. Keep the
    // resize corners but let Windows drag from the very top edge too.
    if hit != HTCLIENT {
        return hit == HTTOP;
    }
    let scale = SCALE * dpi as f32 / 96.;
    let inside = |position: i32, start: f32, length: f32| ((start * scale).round() as i32..((start + length) * scale).round() as i32).contains(&position);
    let on_button = inside(y, (HEIGHT - DIAMETER) / 2., DIAMETER) && (0..3).any(|index| inside(x, LEFT + index as f32 * (DIAMETER + GAP), DIAMETER));
    inside(y, 0., HEIGHT) && !on_button
}

// GPUI's WindowControlArea uses the previous mouse move. Test the current message
// coordinates so a press on the title is draggable even before the first move.
unsafe extern "system" fn hit_test(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM, id: usize, _: usize) -> LRESULT {
    unsafe {
        // Let Windows start its move loop before GPUI can consume the press.
        if matches!(message, WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK) && wparam == HTCAPTION as WPARAM {
            return DefWindowProcW(hwnd, message, wparam, lparam);
        }
        if message == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(hit_test), id);
        }
        let result = DefSubclassProc(hwnd, message, wparam, lparam);
        if message == WM_NCHITTEST && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0 {
            let mut position = POINT { x: lparam as i16 as i32, y: (lparam >> 16) as i16 as i32 };
            if ScreenToClient(hwnd, &mut position) != 0 && is_caption(result as u32, position.x, position.y, GetDpiForWindow(hwnd)) {
                return HTCAPTION as LRESULT;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{HTCLIENT, HTTOP, HTTOPLEFT, HTTOPRIGHT, is_caption};

    #[test]
    fn top_edge_drags_while_corners_still_resize() {
        for y in -1..=4 {
            assert!(is_caption(HTTOP, 280, y, 96));
            assert!(!is_caption(HTTOPLEFT, 0, y, 96));
            assert!(!is_caption(HTTOPRIGHT, 557, y, 96));
        }
    }

    #[test]
    fn caption_excludes_controls_and_content_at_different_dpi() {
        for dpi in [96, 120, 144, 192] {
            let physical = |value: f32| (value * dpi as f32 / 96.).round() as i32;
            for x in [20., 44., 68.] {
                assert!(!is_caption(HTCLIENT, physical(x), physical(20.), dpi));
                assert!(is_caption(HTCLIENT, physical(x), physical(34.), dpi));
            }
            for x in [5., 32., 55., 80., 280., 548.] {
                assert!(is_caption(HTCLIENT, physical(x), 0, dpi));
                assert!(is_caption(HTCLIENT, physical(x), physical(20.), dpi));
                assert!(!is_caption(HTCLIENT, physical(x), physical(40.), dpi));
            }
        }
    }
}
