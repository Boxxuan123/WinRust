//! Native drawing and hit testing shared by the portable player and the video editor.
use crate::gui::*;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Gdi::*;

pub struct Font(pub HFONT);

impl Font {
    pub fn new(face: &str, pt: i32, weight: i32) -> Self {
        let height = -px(pt) * 4 / 3;
        Font(unsafe { CreateFontW(height, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w(face).as_ptr()) })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { DeleteObject(self.0) };
    }
}

pub fn fill(dc: HDC, r: &RECT, colour: u32) {
    unsafe {
        let b = CreateSolidBrush(colour);
        FillRect(dc, r, b);
        DeleteObject(b);
    }
}

/// Black or white, whichever reads on `c`.
pub fn on(c: u32) -> u32 {
    let (r, g, b) = (c & 255, (c >> 8) & 255, (c >> 16) & 255);
    if r * 299 + g * 587 + b * 114 > 150_000 { 0 } else { 0xFF_FFFF }
}

/// WM_PAINT of a whole window through a back buffer; `f` draws in client coordinates.
pub fn paint(h: HWND, f: impl FnOnce(HDC, RECT)) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        buffered(dc, r, f);
        EndPaint(h, &ps);
    }
}

/// Draws `r` of `dc` off screen first, so nothing flickers.
pub fn buffered(dc: HDC, r: RECT, f: impl FnOnce(HDC, RECT)) {
    let (cx, cy) = (r.right - r.left, r.bottom - r.top);
    if cx <= 0 || cy <= 0 {
        return;
    }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, cx, cy);
        let old = SelectObject(mem, bmp);
        SetViewportOrgEx(mem, -r.left, -r.top, null_mut());
        f(mem, r);
        SetViewportOrgEx(mem, 0, 0, null_mut());
        BitBlt(dc, r.left, r.top, cx, cy, mem, 0, 0, SRCCOPY);
        SelectObject(mem, old);
        DeleteObject(bmp);
        DeleteDC(mem);
    }
}

pub fn point(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32)
}

pub fn inside(r: &RECT, (x, y): (i32, i32)) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// Asks for WM_MOUSELEAVE once the pointer leaves `h`.
pub fn track_leave(h: HWND) {
    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
    unsafe { TrackMouseEvent(&mut t) };
}

pub fn hand() {
    unsafe { SetCursor(LoadCursorW(null_mut(), IDC_HAND)) };
}
