use super::{commands, layout, media, paint, state::*};
use crate::{draw, gui::*};
use std::cell::Cell;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
};

const MEDIA_EVENT: u32 = WM_APP + 1;
const CLICK_TIMER: usize = 3;

unsafe extern "system" fn screen_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let parent = unsafe { GetParent(h) };
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint::paint_screen(h),
        WM_MOUSEMOVE => {
            let (x, y) = draw::point(lp);
            layout::motion(parent, x, y);
            if geom().caption.bottom > 0 && !UI.with_borrow(|u| u.tracking) {
                UI.with_borrow_mut(|u| u.tracking = true);
                draw::track_leave(h);
            }
        }
        WM_MOUSELEAVE if FULL.get().is_some() => {
            UI.with_borrow_mut(|u| u.tracking = false);
            layout::arm_hide(parent);
        }
        WM_LBUTTONDOWN => unsafe {
            SetFocus(parent);
            if player().is_none() {
                PostMessageW(parent, WM_COMMAND, commands::PLAY, 0);
            } else {
                // A double-click only changes full screen. It must not toggle playback as well.
                SetTimer(parent, CLICK_TIMER, GetDoubleClickTime(), None);
            }
        },
        WM_LBUTTONDBLCLK => unsafe {
            KillTimer(parent, CLICK_TIMER);
            PostMessageW(parent, WM_COMMAND, commands::FULLSCREEN, 0);
        },
        WM_SETCURSOR if player().is_none() => {
            draw::hand();
            return 1;
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

fn create(h: HWND) -> HWND {
    unsafe {
        let inst = GetModuleHandleW(std::ptr::null());
        let cls = w("wintools-player-screen");
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(screen_proc),
            hInstance: inst,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: cls.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        DragAcceptFiles(h, 1);
        CreateWindowExW(0, cls.as_ptr(), std::ptr::null(), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0, 0, 0, 0, h, std::ptr::null_mut(), inst, std::ptr::null())
    }
}

fn hover(h: HWND, part: Part) {
    let old = UI.with_borrow_mut(|u| std::mem::replace(&mut u.hot, part));
    if old != part {
        if matches!(old, Part::Row(_)) || matches!(part, Part::Row(_)) {
            invalidate(h, geom().playlist);
        }
        redraw_controls(h);
    }
}

fn drag(h: HWND, x: i32, g: &Geom) {
    match UI.with_borrow(|u| u.drag) {
        Some(Part::Seek) => {
            PROG.set(media::frac(&g.seek, x));
            redraw_progress(h);
        }
        Some(Part::Volume) => {
            media::set_vol(media::frac(&g.vol, x));
            redraw_controls(h);
        }
        _ => {}
    }
}

fn pointer(h: HWND, msg: u32, lp: LPARAM) {
    let (x, y) = draw::point(lp);
    if msg == WM_MOUSEMOVE { layout::motion(h, x, y); }
    let g = geom();
    let part = layout::hit(&g, x, y);
    hover(h, part);
    match msg {
        WM_MOUSEMOVE => {
            if !g.full && !UI.with_borrow(|u| u.tracking) {
                UI.with_borrow_mut(|u| u.tracking = true);
                draw::track_leave(h);
            }
            drag(h, x, &g);
        }
        WM_LBUTTONDOWN => {
            unsafe { SetFocus(h) };
            if part == Part::None || (part == Part::Seek && DUR.get() == 0) { return; }
            UI.with_borrow_mut(|u| {
                if matches!(part, Part::Seek | Part::Volume) {
                    u.drag = Some(part);
                } else {
                    u.pressed = Some(part);
                }
            });
            unsafe { SetCapture(h) };
            drag(h, x, &g);
            redraw_controls(h);
        }
        WM_LBUTTONUP => {
            let (drag, pressed) = UI.with_borrow_mut(|u| (u.drag.take(), u.pressed.take()));
            if unsafe { GetCapture() } == h { unsafe { ReleaseCapture() }; }
            match drag {
                Some(Part::Seek) => media::seek_to(media::frac(&g.seek, x)),
                Some(Part::Volume) => media::set_vol(media::frac(&g.vol, x)),
                _ if pressed == Some(part) => commands::activate(h, part),
                _ => {}
            }
            redraw_controls(h);
        }
        _ => {}
    }
}

fn wheel(h: HWND, wp: WPARAM, lp: LPARAM) {
    thread_local! { static REMAINDER: Cell<i32> = const { Cell::new(0) }; }
    let delta = REMAINDER.get() + (wp >> 16) as i16 as i32;
    REMAINDER.set(delta % 120);
    let steps = delta / 120;
    if steps == 0 { return; }
    let g = geom();
    let (x, y) = draw::point(lp);
    let mut pt = POINT { x, y };
    unsafe { ScreenToClient(h, &mut pt) };
    if g.list_shown && draw::inside(&g.playlist, (pt.x, pt.y)) {
        let max = LIST.with_borrow(Vec::len).saturating_sub(g.visible) as i32;
        UI.with_borrow_mut(|u| u.scroll = (u.scroll as i32 - 3 * steps).clamp(0, max) as usize);
        invalidate(h, g.playlist);
    } else {
        commands::volume_steps(h, steps);
    }
}

fn drop_files(h: HWND, drop: HDROP) {
    let mut b = vec![0u16; 32768];
    let count = unsafe { DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) };
    let mut files: Vec<_> = (0..count)
        .filter_map(|i| (unsafe { DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32) } > 0).then(|| from_w(&b).into()))
        .collect();
    unsafe { DragFinish(drop) };
    files.dedup();
    if !files.is_empty() {
        media::open_all(h, files);
    }
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let screen = create(h);
            if screen.is_null() { return -1; }
            SCREEN_HWND.set(screen as isize);
        }
        WM_GETMINMAXINFO if FULL.get().is_none() => {
            let mm = unsafe { &mut *(lp as *mut MINMAXINFO) };
            mm.ptMinTrackSize = POINT { x: px(560), y: px(340) };
        }
        WM_SIZE if SCREEN_HWND.get() != 0 => layout::layout(h),
        WM_MOVE => layout::reposition(h),
        WM_PAINT => paint::paint_main(h),
        WM_PRINTCLIENT if wp != 0 => paint::panels(wp as HDC),
        WM_ERASEBKGND => return 1,
        MEDIA_EVENT => media::events(h),
        WM_TIMER => match wp {
            1 => media::tick(h),
            layout::HIDE_TIMER => layout::hide(h),
            CLICK_TIMER => {
                unsafe { KillTimer(h, CLICK_TIMER) };
                commands::command(h, commands::PLAY);
            }
            _ => {}
        },
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => pointer(h, msg, lp),
        WM_MOUSELEAVE => {
            UI.with_borrow_mut(|u| u.tracking = false);
            hover(h, Part::None);
            layout::arm_hide(h);
        }
        WM_CAPTURECHANGED => {
            let cancelled = UI.with_borrow_mut(|u| {
                u.pressed = None;
                u.drag.take()
            });
            if cancelled == Some(Part::Seek) && DUR.get() > 0 {
                PROG.set((POS.get() as f64 / DUR.get() as f64) as f32);
            }
            layout::arm_hide(h);
            redraw_controls(h);
        }
        WM_MOUSEWHEEL => wheel(h, wp, lp),
        WM_SETCURSOR if wp as HWND == h && (lp & 0xffff) == HTCLIENT as isize => {
            let mut pt = POINT::default();
            unsafe { GetCursorPos(&mut pt); ScreenToClient(h, &mut pt) };
            if layout::hit(&geom(), pt.x, pt.y) != Part::None {
                draw::hand();
                return 1;
            }
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        WM_CONTEXTMENU => {
            if lp == -1 {
                commands::activate(h, Part::More);
            } else {
                let (x, y) = draw::point(lp);
                commands::popup(h, false, POINT { x, y });
            }
        }
        WM_COMMAND => commands::command(h, wp & 0xffff),
        WM_DROPFILES => drop_files(h, wp as HDROP),
        WM_DESTROY => unsafe {
            KillTimer(h, layout::HIDE_TIMER);
            KillTimer(h, CLICK_TIMER);
            layout::close_overlays();
            media::shutdown();
            SCREEN_HWND.set(0);
            PostQuitMessage(0);
        },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
