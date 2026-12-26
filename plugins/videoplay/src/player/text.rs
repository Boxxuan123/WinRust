//! Draw player labels on the existing GDI surface without creating a second GPU context.
use crate::{draw::Font, gui::{RECT, w}};
use windows_sys::Win32::Graphics::Gdi::*;

pub(super) fn draw(dc: HDC, s: &str, mut rect: RECT, colour: u32, font: &Font, flags: u32) {
    unsafe {
        let old = SelectObject(dc, font.0);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, colour);
        DrawTextW(dc, w(s).as_ptr(), -1, &mut rect, flags | DT_NOPREFIX);
        SelectObject(dc, old);
    }
}

pub(super) fn measure(dc: HDC, s: &str, width: i32, font: &Font, flags: u32) -> (i32, i32) {
    let mut rect = RECT { right: width, ..Default::default() };
    unsafe {
        let old = SelectObject(dc, font.0);
        DrawTextW(dc, w(s).as_ptr(), -1, &mut rect, flags | DT_CALCRECT | DT_NOPREFIX);
        SelectObject(dc, old);
    }
    (rect.right - rect.left, rect.bottom - rect.top)
}
