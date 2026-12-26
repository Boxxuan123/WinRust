use super::playlist::{Cue, Shown};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use crate::gui::*;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use windows::Win32::Media::MediaFoundation::IMFPMediaPlayer;

pub(super) const EXTS: [&str; 16] = ["mp3", "wav", "wma", "m4a", "aac", "flac", "ogg", "opus", "mp4", "m4v", "mkv", "avi", "wmv", "mov", "webm", "3gp"];
pub(super) const VIDEO: [&str; 8] = ["mp4", "m4v", "mkv", "avi", "wmv", "mov", "webm", "3gp"];
pub(super) const TICKS: i64 = 10_000_000; // MFPlay times are in 100 ns

/// Part of the painted window under the pointer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    None, Open, Edit, List, More, Prev, Back, Play, Forward, Next, Speed, Mute, Volume, Fullscreen, Seek, Row(usize),
    Minimize, Restore, Close,
}

pub(super) const fn r(l: i32, t: i32, rr: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: rr, bottom: b }
}

/// Where everything sits, in client pixels, worked out in `layout`.
#[derive(Clone, Copy)]
pub(super) struct Geom {
    pub(super) screen: RECT,
    pub(super) subs: RECT,
    pub(super) controls: RECT,
    pub(super) caption: RECT,
    pub(super) seek: RECT,
    pub(super) vol: RECT,
    pub(super) speed: RECT,
    pub(super) more: RECT,
    pub(super) bottom: super::transport::Bar,
    pub(super) playlist: RECT,
    pub(super) list_shown: bool,
    pub(super) full: bool,
    pub(super) visible: usize, // playlist rows in view
}

pub(super) const EMPTY_GEOM: Geom = Geom {
    screen: r(0, 0, 0, 0),
    subs: r(0, 0, 0, 0),
    controls: r(0, 0, 0, 0),
    caption: r(0, 0, 0, 0),
    seek: r(0, 0, 0, 0),
    vol: r(0, 0, 0, 0),
    speed: r(0, 0, 0, 0),
    more: r(0, 0, 0, 0),
    bottom: super::transport::Bar::EMPTY,
    playlist: r(0, 0, 0, 0),
    list_shown: false,
    full: false,
    visible: 0,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Panel { Controls, Playlist, Subtitles, Caption }

impl Panel {
    pub(super) fn bounds(self, g: &Geom) -> RECT {
        match self {
            Self::Controls => g.controls,
            Self::Playlist => g.playlist,
            Self::Subtitles => g.subs,
            Self::Caption => g.caption,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Windowed {
    pub(super) placement: WINDOWPLACEMENT,
    pub(super) style: isize,
    pub(super) playlist: bool,
}

pub(super) struct UiState {
    pub(super) hot: Part,
    pub(super) popup: bool,
    pub(super) pressed: Option<Part>,
    pub(super) drag: Option<Part>,
    pub(super) tracking: bool,
    pub(super) scroll: usize,
}

/// What the video surface shows while no video frame is there.
#[derive(Clone, PartialEq)]
pub(super) enum ScreenKind {
    Empty,
    Audio(String, String), // title, second line
    Video,
}

thread_local! {
    pub(super) static PLAYER: RefCell<Option<IMFPMediaPlayer>> = const { RefCell::new(None) };
    pub(super) static CURRENT: Cell<Option<usize>> = const { Cell::new(None) };
    static FILE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    pub(super) static SCREEN: RefCell<ScreenKind> = const { RefCell::new(ScreenKind::Empty) };
    pub(super) static GEOM: RefCell<Geom> = const { RefCell::new(EMPTY_GEOM) };
    pub(super) static UI: RefCell<UiState> = const { RefCell::new(UiState { hot: Part::None, popup: false, pressed: None, drag: None, tracking: false, scroll: 0 }) };
    pub(super) static SCREEN_HWND: Cell<isize> = const { Cell::new(0) };
    pub(super) static PROG: Cell<f32> = const { Cell::new(0.0) }; // 0..1 of the track
    pub(super) static POS: Cell<i64> = const { Cell::new(0) };
    pub(super) static DUR: Cell<i64> = const { Cell::new(0) };
    pub(super) static PLAYING: Cell<bool> = const { Cell::new(false) };
    pub(super) static SHOWN: Cell<Option<Shown>> = const { Cell::new(None) };
    pub(super) static VOL: Cell<f32> = const { Cell::new(0.8) };
    pub(super) static LIST: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    pub(super) static SUBS: RefCell<Vec<Cue>> = const { RefCell::new(Vec::new()) };
    pub(super) static SUB_LINE: RefCell<String> = const { RefCell::new(String::new()) };
    pub(super) static RATE: Cell<f32> = const { Cell::new(1.0) };
    pub(super) static LIST_SHOWN: Cell<bool> = const { Cell::new(false) };
    pub(super) static FULL: Cell<Option<Windowed>> = const { Cell::new(None) };
}

// Keep the first matching row even when a replacement list is installed before open succeeds.
fn refresh_current() {
    CURRENT.set(FILE.with_borrow(|file| {
        file.as_ref().and_then(|p| LIST.with_borrow(|files| files.iter().position(|f| f == p)))
    }));
}

pub(super) fn set_current(path: PathBuf) {
    FILE.set(Some(path));
    refresh_current();
}

pub(super) fn clear_current() {
    FILE.set(None);
    CURRENT.set(None);
}

pub(super) fn current_file() -> Option<PathBuf> {
    FILE.with_borrow(Clone::clone)
}

pub(super) fn set_list(files: Vec<PathBuf>) {
    LIST.set(files);
    refresh_current();
    UI.with_borrow_mut(|u| u.scroll = 0);
}

pub(super) const RATES: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

pub(super) fn player() -> Option<IMFPMediaPlayer> {
    PLAYER.with_borrow(Clone::clone) // COM calls may pump messages: never call under the borrow
}

pub(super) fn volume() -> f32 {
    VOL.get().clamp(0.0, 1.0)
}

pub(super) fn shown() -> Shown {
    let seek = geom().seek;
    Shown::new(POS.get(), DUR.get(), PROG.get(), seek.right - seek.left)
}

/// A clock tick only invalidates the timeline. Commands also affect the second row.
pub(super) fn redraw_progress(h: HWND) {
    let mut rc = geom().controls;
    SHOWN.set(Some(shown()));
    rc.bottom = rc.bottom.min(rc.top + px(35));
    invalidate(h, rc);
}

pub(super) fn redraw_controls(h: HWND) {
    SHOWN.set(Some(shown()));
    let g = geom();
    invalidate(h, if g.caption.bottom > 0 { g.caption } else { g.controls });
}

pub(super) fn invalidate(h: HWND, rect: RECT) {
    if !h.is_null() && rect.bottom > rect.top && unsafe { IsIconic(h) } == 0 {
        if FULL.get().is_some() {
            super::layout::invalidate_overlay(h, rect);
        } else {
            unsafe { InvalidateRect(h, &rect, 0) };
        }
    }
}

pub(super) fn redraw(h: HWND) {
    if h as isize != SCREEN_HWND.get() {
        SHOWN.set(Some(shown()));
    }
    unsafe { InvalidateRect(h, std::ptr::null(), 0) };
}

pub(super) fn geom() -> Geom {
    GEOM.with_borrow(|g| *g)
}
