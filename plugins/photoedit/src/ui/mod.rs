mod input;
mod layout;
mod paint;
mod save;
mod strings;

use crate::{Launch, codec::Image, edit::{Edit, History, Preview}};
use layout::{Handle, Layout, Point, Rect, Sweep};
use std::{cell::RefCell, path::PathBuf, ptr::{null, null_mut}, sync::{Arc, mpsc::Receiver}};
use windows_sys::Win32::{
    Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::{shortcuts, style};

const WM_EDITOR_READY: u32 = WM_APP + 4;
const WM_EDITOR_CLOSING: u32 = WM_APP + 5;
const WM_SAVED: u32 = WM_APP + 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button { Undo, Redo, Crop, Rotate, Left, Mirror, Adjust, Cancel, Apply, Save }

#[derive(Clone, Copy)]
enum Drag { Press(Button), Select(Sweep), Slider(usize, Edit) }

struct App {
    file: PathBuf,
    viewer: HWND,
    source: Arc<Image>,
    history: History,
    preview: Preview,
    layout: Layout,
    adjusting: bool,
    crop: Option<Rect>,
    drag: Option<Drag>,
    hover: Option<Button>,
    saving: Option<Receiver<Result<(), String>>>,
}

impl App {
    fn resize(&mut self, w: i32, h: i32) {
        self.layout = Layout::new(w, h, self.layout.dpi, self.history.current(), self.crop.is_some(), self.adjusting);
    }

    fn view(&self) -> Edit {
        if let Some(Drag::Slider(_, view)) = self.drag { view } else { self.history.current() }
    }

    fn enabled(&self, b: Button) -> bool {
        if self.saving.is_some() { return false; }
        match b {
            Button::Cancel | Button::Save => true,
            Button::Apply => self.crop.is_some(),
            _ if self.crop.is_some() => false,
            Button::Undo => self.history.can_undo(),
            Button::Redo => self.history.can_redo(),
            _ => true,
        }
    }
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

// Keep the borrow scoped to state changes. Windows dialogs and capture can re-enter the window procedure.
fn state<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|slot| f(slot.as_mut().unwrap()))
}

fn wide(text: &str) -> Vec<u16> { text.encode_utf16().chain([0]).collect() }
fn redraw(hwnd: HWND) { unsafe { InvalidateRect(hwnd, null(), 0) }; }

pub(crate) fn error(hwnd: HWND, detail: &str) {
    unsafe { MessageBoxW(hwnd, wide(detail).as_ptr(), wide(strings::title()).as_ptr(), MB_ICONERROR) };
}

fn viewer_position(viewer: HWND) -> Option<(winrust_common::place::Place, bool)> {
    let mut name = [0u16; 64];
    let mut r = RECT::default();
    unsafe {
        let n = GetClassNameW(viewer, name.as_mut_ptr(), name.len() as i32);
        if !name[..n as usize].iter().copied().eq("WinRustPhoto".encode_utf16())
            || IsIconic(viewer) != 0 || GetWindowRect(viewer, &mut r) == 0 {
            return None;
        }
        Some((winrust_common::place::Place { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }, IsZoomed(viewer) != 0))
    }
}

fn caption(hwnd: HWND) {
    let title = state(|a| format!("{}  –  {}", a.file.file_name().unwrap_or_default().to_string_lossy(), strings::title()));
    let dark = u32::from(!style::style().light());
    unsafe {
        SetWindowTextW(hwnd, wide(&title).as_ptr());
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&raw const dark).cast(), 4);
    }
}

// Transfer activation while it still belongs to this process. The viewer also watches our
// process handle, so a crash or a timeout cannot strand a hidden viewer.
fn close_window(hwnd: HWND, saved: bool) {
    let viewer = state(|a| a.viewer);
    unsafe {
        if !viewer.is_null() && viewer_position(viewer).is_some() {
            let mut ack = 0;
            let ok = SendMessageTimeoutW(viewer, WM_EDITOR_CLOSING, std::process::id() as usize, saved as isize,
                SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 300, &mut ack);
            if ok != 0 && ack == 1 && GetForegroundWindow() == hwnd { SetForegroundWindow(viewer); }
        }
        DestroyWindow(hwnd);
    }
}

pub(super) fn run(job: Launch, image: Image) -> Result<(), String> {
    unsafe {
        SetProcessDPIAware();
        let viewer = job.viewer as HWND;
        let parent = viewer_position(viewer);
        let (p, maximized) = parent.unwrap_or_else(|| (winrust_common::place::centered(1280, 800), false));
        let view = Edit::new(&image, job.turns);
        let dpi = GetDpiForSystem() as i32;
        APP.set(Some(App {
            file: job.file, viewer: if parent.is_some() { viewer } else { null_mut() },
            source: Arc::new(image), history: History::new(view), preview: Preview::default(),
            layout: Layout::new(p.w, p.h, dpi, view, false, false), adjusting: false, crop: None,
            drag: None, hover: None, saving: None,
        }));
        let class = wide("WinRustPhotoEdit");
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst, hIcon: LoadIconW(inst, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(0, class.as_ptr(), null(), WS_OVERLAPPEDWINDOW, p.x, p.y, p.w, p.h,
            null_mut(), null_mut(), inst, null());
        if hwnd.is_null() { return Err(std::io::Error::last_os_error().to_string()); }
        caption(hwnd);
        ShowWindow(hwnd, if maximized { SW_MAXIMIZE } else { SW_SHOW });
        UpdateWindow(hwnd);
        if parent.is_some() {
            PostMessageW(viewer, WM_EDITOR_READY, std::process::id() as usize, 0);
        }
        let mut m = MSG::default();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        APP.set(None);
        Ok(())
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let p = ((lp & 0xffff) as i16 as i32, (lp >> 16) as i16 as i32);
        match msg {
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForSystem() as i32;
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 480 * dpi / 96, y: 360 * dpi / 96 };
            }
            WM_ERASEBKGND => return 1,
            WM_SIZE if wp != SIZE_MINIMIZED as usize => {
                let mut r = RECT::default();
                GetClientRect(hwnd, &mut r);
                state(|a| a.resize(r.right, r.bottom));
                redraw(hwnd);
            }
            WM_PAINT => paint::draw(hwnd),
            WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
                let mut point = POINT::default();
                GetCursorPos(&mut point);
                ScreenToClient(hwnd, &mut point);
                let cursor = state(|a| input::cursor(a, (point.x, point.y)));
                SetCursor(LoadCursorW(null_mut(), cursor));
                return 1;
            }
            WM_MOUSEMOVE => input::motion(hwnd, p),
            windows_sys::Win32::UI::Controls::WM_MOUSELEAVE => {
                if state(|a| a.hover.take().is_some()) { redraw(hwnd); }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => input::press(hwnd, p, msg == WM_LBUTTONDBLCLK),
            WM_LBUTTONUP => input::release(hwnd, p),
            WM_CAPTURECHANGED => {
                if state(|a| a.drag.take().is_some()) { redraw(hwnd); }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if let Some(b) = input::key(&shortcuts::snapshot(), wp as u32, shortcuts::current_mods()) {
                    if lp & (1 << 30) == 0 { input::execute(hwnd, b); }
                } else {
                    return DefWindowProcW(hwnd, msg, wp, lp);
                }
            }
            WM_CLOSE => input::close(hwnd),
            WM_SAVED => save::finish(hwnd),
            WM_DESTROY => PostQuitMessage(0),
            m if m == shortcuts::msg() => { shortcuts::reload(); redraw(hwnd); }
            m if m == style::msg() => { style::reload(); caption(hwnd); redraw(hwnd); }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}
