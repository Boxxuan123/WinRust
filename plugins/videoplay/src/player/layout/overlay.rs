//! Owned popups stay above MFPlay without taking focus or moving its video child.
use crate::{draw, gui::*, player::{paint, state::*}};
use std::{cell::Cell, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Graphics::Gdi::{BeginPaint, ClientToScreen, EndPaint, HDC, InvalidateRect, PAINTSTRUCT},
    System::LibraryLoader::GetModuleHandleW, UI::Shell::DragAcceptFiles,
};

const PANELS: [Panel; 4] = [Panel::Controls, Panel::Playlist, Panel::Subtitles, Panel::Caption];
thread_local! {
    static WINDOWS: Cell<[HWND; PANELS.len()]> = const { Cell::new([null_mut(); PANELS.len()]) };
    static TRACKED: Cell<HWND> = const { Cell::new(null_mut()) };
}

fn create(owner: HWND, panel: Panel) -> HWND {
    let name = w(match panel {
        Panel::Controls => "wintools-player-controls",
        Panel::Playlist => "wintools-player-playlist",
        Panel::Subtitles => "wintools-player-subtitles",
        Panel::Caption => "wintools-player-caption",
    });
    unsafe {
        let inst = GetModuleHandleW(null());
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(), ..Default::default()
        });
        let mut ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if panel == Panel::Subtitles { ex |= WS_EX_LAYERED | WS_EX_TRANSPARENT; }
        let h = CreateWindowExW(ex, name.as_ptr(), null(), WS_POPUP,
            0, 0, 0, 0, owner, null_mut(), inst, null());
        if !h.is_null() {
            let mut windows = WINDOWS.get();
            windows[panel as usize] = h;
            WINDOWS.set(windows);
            if panel == Panel::Subtitles {
                SetLayeredWindowAttributes(h, paint::KEY, 255, LWA_COLORKEY);
            } else {
                DragAcceptFiles(h, 1);
            }
        }
        h
    }
}

pub(in crate::player) fn close() {
    TRACKED.set(null_mut());
    for h in WINDOWS.replace([null_mut(); PANELS.len()]) {
        if !h.is_null() { unsafe { DestroyWindow(h) }; }
    }
}

fn place_panel(owner: HWND, panel: Panel, rc: RECT) -> HWND {
    let mut h = WINDOWS.get()[panel as usize];
    if rc.bottom <= rc.top || rc.right <= rc.left || (panel == Panel::Subtitles && SUB_LINE.with_borrow(String::is_empty)) {
        if !h.is_null() {
            if TRACKED.get() == h { TRACKED.set(null_mut()); }
            unsafe { ShowWindow(h, SW_HIDE) };
        }
        return null_mut();
    }
    if h.is_null() {
        h = create(owner, panel);
        if h.is_null() { return h; }
    }
    unsafe {
        let mut pt = POINT { x: rc.left, y: rc.top };
        ClientToScreen(owner, &mut pt);
        // The caption buttons must stay above an open playlist in the same corner.
        let z = if panel == Panel::Caption { 0 } else { SWP_NOZORDER };
        SetWindowPos(h, HWND_TOP, pt.x, pt.y, rc.right - rc.left, rc.bottom - rc.top,
            SWP_NOACTIVATE | z | SWP_NOOWNERZORDER | SWP_SHOWWINDOW);
    }
    h
}

pub(super) fn sync(owner: HWND, g: &Geom) {
    for panel in PANELS {
        let h = place_panel(owner, panel, panel.bounds(g));
        if !h.is_null() { unsafe { InvalidateRect(h, null(), 0) }; }
    }
}

pub(in crate::player) fn reposition(owner: HWND) {
    if FULL.get().is_some() && unsafe { IsIconic(owner) } == 0 {
        let g = geom();
        if g.full { sync(owner, &g); }
    }
}

fn clip_to_panel(rect: RECT, bounds: RECT) -> Option<RECT> {
    let left = rect.left.max(bounds.left);
    let top = rect.top.max(bounds.top);
    let right = rect.right.min(bounds.right);
    let bottom = rect.bottom.min(bounds.bottom);
    (left < right && top < bottom).then(|| r(left - bounds.left, top - bounds.top, right - bounds.left, bottom - bounds.top))
}

pub(in crate::player) fn invalidate(owner: HWND, rect: RECT) {
    let g = geom();
    for panel in PANELS {
        let area = panel.bounds(&g);
        let Some(local) = clip_to_panel(rect, area) else { continue };
        let h = if panel == Panel::Subtitles {
            // Blank cues hide the entire subtitle window, leaving no strip on the picture.
            place_panel(owner, panel, area)
        } else {
            WINDOWS.get()[panel as usize]
        };
        if !h.is_null() { unsafe { InvalidateRect(h, &local, 0) }; }
    }
}

fn owner_point(panel: Panel, lp: LPARAM) -> LPARAM {
    let (x, y) = draw::point(lp);
    let rc = panel.bounds(&geom());
    ((x + rc.left) as u16 as isize) | (((y + rc.top) as u16 as isize) << 16)
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(panel) = PANELS.into_iter().find(|p| WINDOWS.get()[*p as usize] == h) else {
            return DefWindowProcW(h, msg, wp, lp);
        };
        let owner = GetWindow(h, GW_OWNER);
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
            WM_NCHITTEST if panel == Panel::Subtitles => return HTTRANSPARENT as isize,
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                paint::floating(dc, panel);
                EndPaint(h, &ps);
            }
            WM_PRINTCLIENT if wp != 0 => paint::floating(wp as HDC, panel),
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                if msg == WM_MOUSEMOVE && TRACKED.replace(h) != h { draw::track_leave(h); }
                // Mouse capture, focus and command dispatch all remain with the player.
                return SendMessageW(owner, msg, wp, owner_point(panel, lp));
            }
            WM_MOUSELEAVE => {
                if TRACKED.get() == h {
                    TRACKED.set(null_mut());
                    SendMessageW(owner, msg, wp, lp);
                }
            }
            WM_CONTEXTMENU | WM_MOUSEWHEEL | WM_DROPFILES => return SendMessageW(owner, msg, wp, lp),
            WM_SETCURSOR => return SendMessageW(owner, msg, owner as usize, lp),
            WM_NCDESTROY => {
                let mut windows = WINDOWS.get();
                windows[panel as usize] = null_mut();
                WINDOWS.set(windows);
                return DefWindowProcW(h, msg, wp, lp);
            }
            _ => return DefWindowProcW(h, msg, wp, lp),
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_only_touches_the_top_of_the_controls_popup() {
        let update = r(0, 984, 1920, 1019);
        let rc = clip_to_panel(update, r(0, 984, 1920, 1080)).unwrap();
        assert_eq!((rc.left, rc.top, rc.right, rc.bottom), (0, 0, 1920, 35));
        assert!(clip_to_panel(update, r(0, 880, 1920, 970)).is_none());
        assert!(clip_to_panel(update, r(1656, 0, 1920, 984)).is_none());
    }
}
