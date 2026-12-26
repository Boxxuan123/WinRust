#![windows_subsystem = "windows"]
//! All FFmpeg work lives in this optional companion, never in the player.
mod engine;
mod input;
mod layout;
mod paint;
mod save;
mod state;
mod strings;
mod worker;
#[allow(dead_code)]
#[path = "../../videoplay/src/player/text.rs"]
mod text;

#[allow(dead_code)]
#[path = "../../videoplay/src/gui.rs"]
mod gui;
#[allow(dead_code)]
#[path = "../../videoplay/src/draw.rs"]
mod draw;
#[path = "../../photoview/src/frame.rs"]
mod frame;
#[allow(dead_code)]
#[path = "../../videoplay/src/player/gdip.rs"]
mod gdip;
mod shared;

use engine::{Edit, Info, Tools};
use gui::*;
use layout::Layout;
use state::{Part, Timeline};
use std::{cell::RefCell, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use worker::{Event, Frame, Task, Worker};

struct App {
    file: PathBuf,
    info: Info,
    tl: Timeline,
    layout: Layout,
    worker: Worker,
    frame: Option<Frame>,
    thumbs: [Option<Frame>; worker::COUNT],
    hover: Option<Part>,
    pressed: Option<(Part, Edit)>,
    playing: bool,
    saving: Option<u32>,
    cancelling: bool,
    note: String,
}

impl App {
    fn enabled(&self, part: Part) -> bool {
        if self.saving.is_some() { return part == Part::Save && !self.cancelling; }
        match part {
            Part::Undo => self.tl.can_undo(),
            Part::Redo => self.tl.can_redo(),
            Part::Mute | Part::Volume => self.info.audio,
            Part::Slower => self.tl.edit.speed > 0.5,
            Part::Faster => self.tl.edit.speed < 2.0,
            _ => true,
        }
    }

    fn request(&mut self, edit: Edit, task: Task) {
        self.note.clear();
        if let Err(e) = self.worker.request(edit, task) {
            self.note = e;
            self.playing = false;
            self.saving = None;
        }
    }

    fn still(&mut self) {
        self.playing = false;
        self.request(self.tl.edit, Task::Still(self.tl.cursor));
    }

    fn stop(&mut self) {
        self.worker.cancel();
        self.playing = false;
    }

    fn receive(&mut self) -> Option<String> {
        let mut error = None;
        while let Ok(event) = self.worker.rx.try_recv() {
            match event {
                Event::Ready => {
                    if let Some((at, frame)) = self.worker.frame() {
                        self.tl.cursor = at;
                        self.frame = Some(frame);
                    }
                }
                Event::Thumb(i, pic) => self.thumbs[i] = Some(pic),
                Event::End(id, result) if id == self.worker.id => {
                    if self.playing && result.is_ok() {
                        self.tl.cursor = self.tl.edit.end;
                        self.still();
                    }
                    self.playing = false;
                    if let Err(e) = result { self.note = e; }
                }
                Event::End(..) => {}
                Event::Progress(percent) => self.saving = Some(percent),
                Event::Saved(to, result) => {
                    self.saving = None;
                    let cancelled = std::mem::take(&mut self.cancelling);
                    match result {
                        Ok(()) => {
                            if to.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) {
                                self.tl.saved = self.tl.edit;
                            }
                            self.note = format!("{}   {}", strings::saved(), to.display());
                        }
                        Err(e) if !cancelled => error = Some(e),
                        _ => {}
                    }
                }
            }
        }
        error
    }
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

fn with<T>(f: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(|a| f(a.as_mut().unwrap()))
}

fn redraw(h: HWND) { unsafe { InvalidateRect(h, std::ptr::null(), 0) }; }

fn main() {
    if let Err(e) = run() { info(null_mut(), &e); }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = args.next().map(PathBuf::from).or_else(|| open_file(null_mut(),
        "MP4, MKV, MOV, …|*.mp4;*.m4v;*.mkv;*.avi;*.wmv;*.mov;*.webm;*.3gp|*.*|*.*|"));
    let Some(path) = path else { return Ok(()) };
    let file = std::path::absolute(path).map_err(|e| e.to_string())?;
    let at = args.next().filter(|a| a == "--at-ms").and_then(|_| args.next()?.to_str()?.parse().ok()).unwrap_or(0);
    let tools = Tools::find()?;
    let info = tools.probe(&file)?;
    let _graphics = gdip::start();
    let title = format!("{}   —   {}", file.file_name().unwrap_or_default().to_string_lossy(), strings::title());
    let hwnd = window("WinRustVideoEdit", &title, 1120, 746, input::proc, MAIN, 0);
    let (width, height) = client(hwnd);
    let worker = Worker::new(hwnd, file.clone(), tools, info.clone()).map_err(|e| e.to_string())?;
    let mut app = App {
        tl: Timeline::new(info.duration, at), layout: Layout::new(width, height), file, info, worker,
        frame: None, thumbs: std::array::from_fn(|_| None), hover: None, pressed: None, playing: false,
        saving: None, cancelling: false, note: String::new(),
    };
    app.still();
    APP.set(Some(app));
    gui::run(hwnd, &[]);
    drop(APP.take());
    Ok(())
}
