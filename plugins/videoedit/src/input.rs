use super::*;
use state::Part::*;

fn ask(h: HWND, prompt: &str) -> bool {
    unsafe { MessageBoxW(h, w(prompt).as_ptr(), w(strings::title()).as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES }
}

fn cancel(h: HWND) {
    if !with(|a| a.cancelling) && ask(h, strings::cancel_export()) {
        with(|a| {
            if a.saving.is_some() {
                a.cancelling = true;
                a.worker.abort_export();
            }
        });
        redraw(h);
    }
}

fn close(h: HWND) {
    if with(|a| a.saving.is_some()) { return cancel(h); }
    if with(|a| a.tl.saved != a.tl.edit) && !ask(h, shared::discard()) { return; }
    unsafe { DestroyWindow(h) };
}

fn activate(h: HWND, part: Part) {
    if !with(|a| a.enabled(part)) { return; }
    match part {
        Save if with(|a| a.saving.is_some()) => cancel(h),
        Save | Snapshot => save::start(h, part == Snapshot),
        Preview => with(|a| {
            if a.playing {
                a.still();
            } else {
                a.playing = true;
                a.request(a.tl.preview(), Task::Play);
            }
        }),
        _ => with(|a| {
            a.tl.action(part);
            a.still();
        }),
    }
    redraw(h);
}

fn key(h: HWND, vk: u16) {
    let ctrl = unsafe { GetKeyState(VK_CONTROL as i32) } < 0;
    if vk == VK_ESCAPE { return close(h); }
    if with(|a| a.saving.is_some() || a.pressed.is_some()) { return; }
    let part = match (ctrl, vk) {
        (true, VK_Z) => Undo,
        (true, VK_Y) => Redo,
        (true, VK_S) => Save,
        (false, VK_SPACE) => Preview,
        (false, VK_I) => SetIn,
        (false, VK_O) => SetOut,
        (false, VK_M) => Mute,
        (false, VK_R) => Right,
        (false, VK_S) => Snapshot,
        (_, VK_LEFT | VK_RIGHT | VK_HOME | VK_END) => {
            with(|a| {
                let t = &mut a.tl;
                let step = if ctrl { 1000 } else { 100 };
                let at = match vk {
                    VK_HOME => t.edit.start,
                    VK_END => t.edit.end,
                    VK_LEFT => t.cursor.saturating_sub(step),
                    _ => t.cursor.saturating_add(step),
                };
                t.drag(Seek, at);
                a.still();
            });
            return redraw(h);
        }
        _ => return,
    };
    activate(h, part);
}

fn hit(x: i32, y: i32) -> Option<Part> {
    with(|a| a.layout.hit(&a.tl, x, y).filter(|&p| a.enabled(p)))
}

fn drag(a: &mut App, part: Part, x: i32) {
    a.tl.drag(part, a.layout.value(part, x, a.tl.duration));
    if part != Volume { a.still(); }
}

fn mouse(h: HWND, msg: u32, lp: LPARAM) {
    let (x, y) = draw::point(lp);
    let part = hit(x, y);
    match msg {
        WM_MOUSEMOVE => {
            let changed = with(|a| {
                let old = a.hover;
                a.hover = part;
                if let Some((p, _)) = a.pressed {
                    if p.draggable() {
                        drag(a, p, x);
                        return true;
                    }
                }
                old != a.hover
            });
            if changed { draw::track_leave(h); redraw(h); }
        }
        WM_LBUTTONDOWN => {
            let Some(p) = part else { return };
            unsafe { SetCapture(h) };
            with(|a| {
                a.pressed = Some((p, a.tl.edit));
                if p.draggable() { drag(a, p, x); }
            });
            redraw(h);
        }
        WM_LBUTTONUP => {
            let Some((p, before)) = with(|a| a.pressed.take()) else { return };
            unsafe { ReleaseCapture() };
            if p.draggable() {
                with(|a| {
                    drag(a, p, x);
                    a.tl.commit(before);
                });
            } else if part == Some(p) {
                activate(h, p);
            }
            redraw(h);
        }
        _ => {}
    }
}

pub unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_GETMINMAXINFO {
        let size = unsafe { &mut *(lp as *mut MINMAXINFO) };
        size.ptMinTrackSize = POINT { x: px(796), y: px(610) };
        return 0;
    }
    if !APP.with_borrow(Option::is_some) { return unsafe { DefWindowProcW(h, msg, wp, lp) }; }
    match msg {
        WM_SIZE if wp != SIZE_MINIMIZED as usize => {
            let (w, hgt) = client(h);
            with(|a| a.layout = Layout::new(w, hgt));
            redraw(h);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => draw::paint(h, |dc, _| with(|a| paint::all(dc, a))),
        WM_PRINTCLIENT if wp != 0 => with(|a| paint::all(wp as _, a)),
        WM_KEYDOWN => key(h, wp as u16),
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => mouse(h, msg, lp),
        WM_MOUSELEAVE => {
            with(|a| a.hover = None);
            redraw(h);
        }
        WM_CAPTURECHANGED => with(|a| {
            if let Some((_, before)) = a.pressed.take() { a.tl.commit(before); }
        }),
        WM_SETCURSOR if lp & 0xffff == HTCLIENT as isize => {
            let mut pt = POINT::default();
            unsafe {
                GetCursorPos(&mut pt);
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(h, &mut pt);
                let cursor = match hit(pt.x, pt.y) {
                    Some(In | Out) => IDC_SIZEWE,
                    Some(_) => IDC_HAND,
                    None => IDC_ARROW,
                };
                SetCursor(LoadCursorW(null_mut(), cursor));
            }
            return 1;
        }
        worker::WAKE => {
            let error = with(App::receive);
            redraw(h);
            if let Some(e) = error { info(h, &e); }
        }
        WM_CLOSE => close(h),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}
