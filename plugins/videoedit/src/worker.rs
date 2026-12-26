//! One decoder processes the newest seek. Replacing a request cancels the active preview.
use crate::{engine::{Edit, Info, Tools}, gui::{HWND, PostMessageW, WM_APP}};
use std::{
    path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}, mpsc::{self, Receiver, Sender}},
    thread::{self, JoinHandle}, time::Duration,
};

pub const WAKE: u32 = WM_APP + 9;
pub const COUNT: usize = 10;
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

pub enum Event {
    Ready,
    Thumb(usize, Frame),
    End(u64, Result<(), String>),
    Progress(u32),
    Saved(PathBuf, Result<(), String>),
}

struct Job {
    id: u64,
    edit: Edit,
    task: Task,
    cancel: Arc<AtomicBool>,
}

pub enum Task {
    Still(i64),
    Play,
    Save(PathBuf),
}

type Latest = Arc<Mutex<Option<(u64, i64, Frame)>>>;

pub struct Worker {
    tx: Option<Sender<Job>>,
    pub rx: Receiver<Event>,
    pub id: u64,
    latest: Latest,
    cancel: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    handles: Vec<JoinHandle<()>>,
}

fn notify(target: usize, tx: &Sender<Event>, event: Event) {
    if tx.send(event).is_ok() {
        unsafe { PostMessageW(target as HWND, WAKE, 0, 0) };
    }
}

fn dimensions(info: &Info, edit: Edit) -> (u32, u32) {
    let (w, h) = info.frame_size(edit);
    let k = (960.0 / w as f64).min(640.0 / h as f64).min(1.);
    ((k * w as f64).round().max(1.) as u32, (k * h as f64).round().max(1.) as u32)
}

fn handle(job: Job, tools: &Tools, path: &Path, info: &Info, latest: &Latest, send: impl Fn(Event)) {
    let Job { id, edit, task, cancel } = job;
    let (width, height) = dimensions(info, edit);
    let frame = |at, data| {
        if cancel.load(Relaxed) { return; }
        let pending = latest.lock().unwrap().replace((id, at, Frame { width, height, data }));
        if pending.is_none() { send(Event::Ready); }
    };
    let result = match task {
        Task::Still(t) => tools.frame(path, edit, t, width, height, &cancel).map(|data| frame(t, data)),
        Task::Play => tools.preview(path, edit, width, height, &cancel, frame),
        Task::Save(to) => {
            let result = tools.export(path, &to, edit, &cancel, |p| send(Event::Progress(p)));
            return send(Event::Saved(to, result));
        }
    };
    if !cancel.load(Relaxed) { send(Event::End(id, result)); }
}

impl Worker {
    pub fn new(h: HWND, path: PathBuf, tools: Tools, info: Info) -> std::io::Result<Self> {
        let owner = h as usize;
        let (tx, jobs) = mpsc::channel::<Job>();
        let (events, rx) = mpsc::channel();
        let latest = Latest::default();
        let stop = Arc::new(AtomicBool::new(false));
        let mut handles = Vec::new();
        let (cache, updates, file, decoder, source) = (latest.clone(), events.clone(), path.clone(), tools.clone(), info.clone());
        handles.push(thread::Builder::new().spawn(move || {
            while let Ok(mut job) = jobs.recv() {
                // Coalesce rapid mouse moves before starting a fresh decoder process.
                while matches!(job.task, Task::Still(_)) {
                    let Ok(newest) = jobs.recv_timeout(Duration::from_millis(40)) else { break };
                    job = newest;
                }
                if job.cancel.load(Relaxed) && !matches!(job.task, Task::Save(_)) { continue; }
                handle(job, &decoder, &file, &source, &cache, |e| notify(owner, &updates, e));
            }
        })?);
        // Decode ten small source thumbnails once. The timeline never holds full-size video frames.
        let done = stop.clone();
        handles.push(thread::Builder::new().spawn(move || {
            let (width, height) = (160, 90);
            for i in 0..COUNT {
                if done.load(Relaxed) { break; }
                let at = (info.duration as f64 * (i as f64 + 0.5) / COUNT as f64) as i64;
                let Ok(data) = tools.frame(&path, Edit::default(), at, width, height, &done) else { break };
                notify(owner, &events, Event::Thumb(i, Frame { width, height, data }));
            }
        })?);
        Ok(Self { tx: Some(tx), rx, latest, stop, handles, id: 0, cancel: Arc::default() })
    }

    pub fn request(&mut self, edit: Edit, task: Task) -> Result<(), String> {
        self.cancel();
        self.cancel = Arc::default();
        self.tx.as_ref().unwrap().send(Job { id: self.id, task, edit, cancel: self.cancel.clone() })
            .map_err(|e| e.to_string())
    }

    pub fn frame(&self) -> Option<(i64, Frame)> {
        let (id, at, frame) = self.latest.lock().unwrap().take()?;
        (id == self.id).then_some((at, frame))
    }

    pub fn abort_export(&self) { self.cancel.store(true, Relaxed); }

    pub fn cancel(&mut self) {
        self.cancel.store(true, Relaxed);
        self.id = self.id.wrapping_add(1);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        self.cancel();
        self.tx.take();
        for handle in self.handles.drain(..) { let _ = handle.join(); }
    }
}
