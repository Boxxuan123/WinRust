//! Native window and file dialogs for the standalone player.
use std::{
    ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf,
    ptr::{null, null_mut}, sync::atomic::{AtomicUsize, Ordering},
};
pub use windows_sys::Win32::{
    Foundation::*,
    UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleW, UI::HiDpi::GetDpiForSystem};

pub static ICON: AtomicUsize = AtomicUsize::new(1);
pub const MAIN: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;

pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn from_w(buf: &[u16]) -> OsString {
    OsString::from_wide(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())])
}

pub fn px(v: i32) -> i32 {
    // The manifest declares system DPI awareness. Cache the scale for the painted controls.
    static DPI: std::sync::OnceLock<i32> = std::sync::OnceLock::new();
    v * *DPI.get_or_init(|| unsafe { GetDpiForSystem() } as i32) / 96
}

pub fn info(owner: HWND, text: &str) {
    unsafe { MessageBoxW(owner, w(text).as_ptr(), windows_sys::w!("WinRust"), MB_ICONINFORMATION) };
}

pub fn set_text(h: HWND, text: &str) {
    unsafe { SetWindowTextW(h, w(text).as_ptr()) };
}

pub fn client(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) };
    (r.right, r.bottom)
}

pub fn place(h: HWND, x: i32, y: i32, cx: i32, cy: i32) {
    unsafe { MoveWindow(h, x, y, cx.max(0), cy.max(0), 1) };
}

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

pub fn window(class: &str, title: &str, width: i32, height: i32, proc: Proc, style: u32, ex: u32) -> HWND {
    let class = w(class);
    let p = winrust_common::place::centered(px(width), px(height));
    unsafe {
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hIcon: LoadIconW(instance, ICON.load(Ordering::Relaxed) as *const u16),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let h = CreateWindowExW(ex, class.as_ptr(), w(title).as_ptr(), style, p.x, p.y, p.w, p.h, null_mut(), null_mut(), instance, null());
        if h.is_null() {
            info(null_mut(), &std::io::Error::last_os_error().to_string());
            std::process::exit(1);
        }
        crate::frame::apply(h);
        h
    }
}

pub fn run(main: HWND, keys: &[(bool, u16, usize)]) {
    let style_changed = winrust_common::style::msg();
    unsafe {
        ShowWindow(main, SW_SHOW);
        let mut m = MSG::default();
        while winrust_common::msg::next(&mut m) {
            if m.hwnd == main && m.message == style_changed {
                crate::frame::refresh(main);
                continue;
            }
            if m.message == WM_KEYDOWN && GetAncestor(m.hwnd, GA_ROOT) == main {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0 && GetKeyState(VK_MENU as i32) >= 0;
                if let Some(key) = keys.iter().find(|k| k.0 == ctrl && k.1 as usize == m.wParam) {
                    if !ctrl || m.lParam & (1 << 30) == 0 {
                        SendMessageW(main, WM_COMMAND, key.2, 0);
                    }
                    continue;
                }
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

pub fn open_file(owner: HWND, filter: &str) -> Option<PathBuf> {
    file_dialog(owner, None, filter)
}

pub fn save_file(owner: HWND, initial: &str, filter: &str) -> Option<PathBuf> {
    file_dialog(owner, Some(initial), filter)
}

fn file_dialog(owner: HWND, initial: Option<&str>, filter: &str) -> Option<PathBuf> {
    use Dialogs::*;
    let mut buf = vec![0u16; 32768];
    if let Some(name) = initial {
        for (out, c) in buf.iter_mut().zip(name.encode_utf16().take(32767)) {
            *out = c;
        }
    }
    let ext = initial.and_then(|_| filter.split('|').nth(1)?.strip_prefix("*.")).map(w);
    let mut filter = w(&filter.trim_end_matches('|').replace('|', "\0"));
    filter.push(0);
    let mut opts = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrDefExt: ext.as_ref().map_or(null(), |s| s.as_ptr()),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if initial.is_some() { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = unsafe { if initial.is_some() { GetSaveFileNameW(&mut opts) } else { GetOpenFileNameW(&mut opts) } };
    (ok != 0).then(|| from_w(&buf).into())
}
