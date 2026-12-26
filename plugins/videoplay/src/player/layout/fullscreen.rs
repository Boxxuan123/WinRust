use super::{layout, overlay, update_overlays};
use crate::{draw, gui::*, player::state::*};
use std::cell::Cell;
use windows_sys::Win32::Graphics::Gdi::*;

pub(in crate::player) const HIDE_TIMER: usize = 2;
const LEAVE_MS: u32 = 350;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge { Hidden, Top, Bottom }

thread_local! {
    static VISIBLE: Cell<Edge> = const { Cell::new(Edge::Hidden) };
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static LAST: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
}

pub(super) fn visible() -> Edge { VISIBLE.get() }

fn cursor(h: HWND) -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe { (GetCursorPos(&mut pt) != 0 && ScreenToClient(h, &mut pt) != 0).then_some((pt.x, pt.y)) }
}

pub(in crate::player) fn fullscreen(h: HWND, on: bool) {
    if on == FULL.get().is_some() { return; }
    reset(h);
    unsafe {
        if GetCapture() == h { ReleaseCapture(); }
        UI.with_borrow_mut(|u| { u.hot = Part::None; u.tracking = false; });
        if on {
            let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetWindowPlacement(h, &mut placement) == 0 ||
                GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0 {
                return;
            }
            let style = GetWindowLongPtrW(h, GWL_STYLE);
            FULL.set(Some(Windowed { placement, style, playlist: LIST_SHOWN.replace(false) }));
            let s = monitor.rcMonitor;
            SetWindowLongPtrW(h, GWL_STYLE, style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE) as isize));
            SetWindowPos(h, HWND_TOP, s.left, s.top, s.right - s.left, s.bottom - s.top, SWP_FRAMECHANGED);
            // Changing the frame can generate WM_MOUSEMOVE even with a stationary pointer.
            LAST.set(cursor(h));
        } else if let Some(saved) = FULL.take() {
            overlay::close();
            LIST_SHOWN.set(saved.playlist);
            if saved.playlist { crate::player::media::ensure_list(); }
            SetWindowLongPtrW(h, GWL_STYLE, saved.style & !(WS_MAXIMIZE as isize));
            SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER);
            // Maximizing directly can make Windows remember the full monitor as the restore bounds.
            if saved.placement.showCmd == SW_SHOWMAXIMIZED as u32 {
                let normal = WINDOWPLACEMENT { showCmd: SW_SHOWNORMAL as u32, ..saved.placement };
                SetWindowPlacement(h, &normal);
            }
            SetWindowPlacement(h, &saved.placement);
        }
    }
    layout(h);
}

pub(super) fn reset(h: HWND) {
    disarm(h);
    VISIBLE.set(Edge::Hidden);
    LAST.set(None);
    UI.with_borrow_mut(|u| u.hot = Part::None);
}

fn edge(width: i32, height: i32, zone: i32, (x, y): (i32, i32)) -> Edge {
    if !(0..width).contains(&x) || !(0..height).contains(&y) { return Edge::Hidden; }
    if y < zone { Edge::Top } else if y >= height - zone { Edge::Bottom } else { Edge::Hidden }
}

// Keep the whole top strip active so the pointer can travel sideways to the buttons.
fn over(g: &Geom, pos: (i32, i32)) -> bool {
    match visible() {
        Edge::Top => draw::inside(&RECT { left: 0, ..g.caption }, pos),
        Edge::Bottom => draw::inside(&g.controls, pos),
        Edge::Hidden => false,
    }
}

fn busy() -> bool {
    UI.with_borrow(|u| u.popup || u.drag.is_some() || u.pressed.is_some())
}

/// Both edges share one leave timer. Moving directly between them swaps the panels.
pub(in crate::player) fn motion(h: HWND, x: i32, y: i32) {
    if FULL.get().is_none() { return; }
    let pos = (x, y);
    if LAST.replace(Some(pos)) == Some(pos) { return; }
    let g = geom();
    let next = edge(g.screen.right, g.screen.bottom, px(28), pos);
    if next != Edge::Hidden && next != visible() && !busy() {
        disarm(h);
        VISIBLE.set(next);
        UI.with_borrow_mut(|u| u.hot = Part::None);
        update_overlays(h);
        arm_hide(h);
    } else if over(&g, pos) {
        disarm(h);
    } else {
        arm_hide(h);
    }
}

fn disarm(h: HWND) {
    if ARMED.replace(false) { unsafe { KillTimer(h, HIDE_TIMER) }; }
}

pub(in crate::player) fn arm_hide(h: HWND) {
    if visible() != Edge::Hidden && !ARMED.get() {
        ARMED.set(unsafe { SetTimer(h, HIDE_TIMER, LEAVE_MS, None) } != 0);
    }
}

pub(in crate::player) fn hide(h: HWND) {
    if !ARMED.get() { return; }
    disarm(h);
    if visible() == Edge::Hidden || busy() || cursor(h).is_some_and(|pt| over(&geom(), pt)) { return; }
    VISIBLE.set(Edge::Hidden);
    UI.with_borrow_mut(|u| {
        if !matches!(u.hot, Part::Row(_)) { u.hot = Part::None; }
    });
    update_overlays(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_top_and_bottom_edges_wake_their_respective_controls() {
        use Edge::*;
        for (x, y, expected) in [
            (0, 0, Top), (1919, 0, Top), (960, 27, Top), (960, 28, Hidden),
            (960, 540, Hidden), (960, 1051, Hidden), (960, 1052, Bottom),
            (0, 1079, Bottom), (1919, 1079, Bottom), (-1, 1079, Hidden),
            (1920, 1079, Hidden), (960, 1080, Hidden), (1920, 0, Hidden), (0, -1, Hidden),
        ] {
            assert_eq!(edge(1920, 1080, 28, (x, y)), expected);
        }
    }
}
