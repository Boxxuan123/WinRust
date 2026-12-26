use super::{clear_screen, notify, queue::{self, Command, Queue}, step, update_subtitles};
use super::super::state::*;
use crate::gui::{HWND, IsIconic, KillTimer, SetTimer, info};
use std::{cell::{Cell, RefCell}, ptr::null_mut, time::Instant};
use windows::Win32::{Media::MediaFoundation::*, System::Com::StructuredStorage::PROPVARIANT};
use winrust_common::t;

thread_local! {
    static OWNER: Cell<HWND> = const { Cell::new(null_mut()) };
    static REQUESTS: RefCell<Queue> = RefCell::new(Queue::default());
    static SENT: Cell<Option<Instant>> = const { Cell::new(None) };
    static UNMUTED: Cell<f32> = const { Cell::new(0.8) };
}

const OPEN_MS: u32 = 10_000;
const COMMAND_MS: u32 = 4_000;

pub(super) fn begin(h: HWND, player: IMFPMediaPlayer) {
    OWNER.set(h);
    PLAYER.set(Some(player));
    REQUESTS.set(Queue::opening(RATE.replace(1.0)));
    SENT.set(Some(Instant::now()));
    unsafe { SetTimer(h, 1, OPEN_MS, None) };
}

pub(in super::super) fn shutdown() {
    notify::close();
    let h = OWNER.take();
    if !h.is_null() { unsafe { KillTimer(h, 1) }; }
    REQUESTS.set(Queue::default());
    SENT.set(None);
    PLAYING.set(false);
    DUR.set(0);
    POS.set(0);
    PROG.set(0.0);
    if let Some(p) = PLAYER.take() {
        unsafe { let _ = p.Shutdown(); }
    }
}

fn failed(h: HWND) {
    shutdown();
    clear_screen(h);
    info(h, t!("Не удаётся воспроизвести файл. Проверьте кодек.", "Cannot play this file. Check the codec.",
        ar: "تعذّر تشغيل الملف. تحقق من برنامج الترميز.", ja: "再生できません。コーデックを確認してください。", pt: "Não foi possível reproduzir o arquivo. Verifique o codec.",
        zh: "无法播放该文件，请检查解码器。", cs: "Soubor nelze přehrát. Zkontrolujte kodek.",
        es: "No se puede reproducir el archivo. Comprueba el códec.", de: "Wiedergabe nicht möglich. Prüfen Sie den Codec.",
        fr: "Lecture impossible. Vérifiez le codec.", tr: "Dosya oynatılamıyor. Codec bileşenini kontrol edin.",
        tw: "無法播放此檔案，請檢查解碼器。", ko: "파일을 재생할 수 없습니다. 코덱을 확인하세요.",
        uk: "Не вдається відтворити файл. Перевірте кодек."));
}

pub(in super::super) fn set_vol(v: f32) {
    if !v.is_finite() { return; }
    let mut level = v.clamp(0.0, 1.0);
    if let Some(p) = player() {
        if pending() != Some(Command::Open) {
            // SetVolume is local to this MFPlay instance. Never change the system mixer.
            unsafe {
                let accepted = p.SetVolume(level).is_ok();
                level = p.GetVolume().ok().filter(|x| (0.0..=1.0).contains(x))
                    .unwrap_or_else(|| if accepted { level } else { volume() });
            }
        }
    }
    VOL.set(level);
    if level > 0.0 { UNMUTED.set(level); }
}

pub(in super::super) fn toggle_mute() {
    set_vol(if volume() > 0.0 { 0.0 } else { UNMUTED.get() });
}

pub(in super::super) fn requested_rate() -> f32 {
    REQUESTS.with_borrow(|q| q.rate.unwrap_or_else(|| match q.pending {
        Some(Command::Rate(rate)) => rate,
        _ => RATE.get(),
    }))
}

pub(in super::super) fn set_rate(h: HWND, rate: f32) {
    if !RATES.contains(&rate) { return; }
    let Some(p) = player() else {
        RATE.set(rate);
        return redraw_controls(h);
    };
    REQUESTS.with_borrow_mut(|q| q.rate = Some(rate));
    dispatch(h, &p);
}

pub(in super::super) fn toggle(h: HWND) {
    let Some(p) = player() else { return };
    REQUESTS.with_borrow_mut(|q| q.playing = !q.playing);
    dispatch(h, &p);
}

pub(in super::super) fn pause(h: HWND) {
    if let Some(p) = player() {
        REQUESTS.with_borrow_mut(|q| q.playing = false);
        dispatch(h, &p);
    }
}

fn ticks(value: windows::core::Result<PROPVARIANT>) -> Option<i64> {
    value.ok().and_then(|v| i64::try_from(&v).ok()).filter(|t| *t >= 0)
}

fn position(p: &IMFPMediaPlayer) -> i64 {
    ticks(unsafe { p.GetPosition(&MFP_POSITIONTYPE_100NS) }).unwrap_or_else(|| POS.get())
}

fn duration(p: &IMFPMediaPlayer) -> i64 {
    if DUR.get() == 0 {
        if let Some(len) = ticks(unsafe { p.GetDuration(&MFP_POSITIONTYPE_100NS) }) {
            DUR.set(len);
        }
    }
    DUR.get()
}

pub(in super::super) fn seek_target() -> Option<i64> {
    REQUESTS.with_borrow(Queue::target)
}

// The fullscreen progress timer sleeps while controls and subtitles are hidden.
pub(in super::super) fn edit_position() -> i64 {
    seek_target().or_else(|| player().map(|p| position(&p))).unwrap_or_else(|| POS.get())
}

pub(in super::super) fn skip(h: HWND, seconds: i32) {
    let Some(p) = player() else { return };
    let base = seek_target().unwrap_or_else(|| position(&p));
    if let Some(to) = queue::offset(base, seconds, duration(&p)) {
        REQUESTS.with_borrow_mut(|q| q.seek_to(to, DUR.get()));
        redraw_progress(h);
        dispatch(h, &p);
    }
}

pub(in super::super) fn seek_to(f: f32) {
    let Some(p) = player() else { PROG.set(0.0); return };
    if let Some(to) = queue::fraction(f, duration(&p)) {
        REQUESTS.with_borrow_mut(|q| q.seek_to(to, DUR.get()));
        dispatch(OWNER.get(), &p);
    } else {
        progress();
    }
}

fn pending() -> Option<Command> {
    REQUESTS.with_borrow(|q| q.pending)
}

fn dispatch(h: HWND, p: &IMFPMediaPlayer) {
    if pending().is_some() { return; }
    while let Some(cmd) = REQUESTS.with_borrow_mut(|q| q.next(PLAYING.get(), RATE.get())) {
        // Arm the watchdog before calling COM, which can pump completion messages.
        SENT.set(Some(Instant::now()));
        unsafe { SetTimer(h, 1, COMMAND_MS, None) };
        let result = unsafe {
            match cmd {
                Command::Open => unreachable!(),
                Command::Play(true) => p.Play(),
                Command::Play(false) => p.Pause(),
                Command::Seek(to) => p.SetPosition(&MFP_POSITIONTYPE_100NS, &PROPVARIANT::from(to)),
                Command::Rate(speed) => p.SetRate(speed),
            }
        };
        if result.is_ok() || pending() != Some(cmd) { return; }
        rejected(p);
        redraw_controls(h);
    }
    sync_timer(h);
}

/// Media end and command completion use callbacks. A hidden timeline needs no ticks.
pub(in super::super) fn sync_timer(h: HWND) {
    if pending().is_some() { return; } // leave the command watchdog intact
    let g = geom();
    if PLAYING.get() && (g.controls.bottom > 0 || g.subs.bottom > g.subs.top) && unsafe { IsIconic(h) } == 0 {
        unsafe { SetTimer(h, 1, 200, None) };
    } else {
        unsafe { KillTimer(h, 1) };
    }
}

fn read_rate(p: &IMFPMediaPlayer, fallback: Option<f32>) {
    let valid = |r: &f32| r.is_finite() && *r > 0.0;
    if let Some(speed) = unsafe { p.GetRate() }.ok().filter(valid).or(fallback.filter(valid)) {
        RATE.set(speed);
    }
}

fn rejected(p: &IMFPMediaPlayer) {
    if let Ok(state) = unsafe { p.GetState() } {
        PLAYING.set(state == MFP_MEDIAPLAYER_STATE_PLAYING);
    }
    read_rate(p, None);
    SENT.set(None);
    REQUESTS.with_borrow_mut(|q| q.finish(PLAYING.get()));
    progress();
}

fn progress() {
    if !UI.with_borrow(|u| u.drag == Some(Part::Seek)) {
        let len = DUR.get();
        PROG.set(if len > 0 { (POS.get() as f64 / len as f64).clamp(0.0, 1.0) as f32 } else { 0.0 });
    }
}

fn sample(h: HWND, p: &IMFPMediaPlayer, force: bool) {
    POS.set(position(p));
    progress();
    if update_subtitles(POS.get()) {
        invalidate(h, geom().subs);
    }
    if force {
        redraw_controls(h);
    } else if SHOWN.get() != Some(shown()) {
        redraw_progress(h);
    }
}

pub(in super::super) fn events(h: HWND) {
    let Some(p) = player() else { return };
    let mut changed = false;
    while let Some(e) = notify::next() {
        if e.kind == MFP_EVENT_TYPE_ERROR || e.kind == MFP_EVENT_TYPE_MEDIAITEM_CREATED
            || (e.kind == MFP_EVENT_TYPE_MEDIAITEM_SET && e.failed) {
            return failed(h);
        }
        if e.kind == MFP_EVENT_TYPE_PLAYBACK_ENDED {
            let advance = REQUESTS.with_borrow(|q| q.playing && q.target().is_none());
            if advance {
                PLAYING.set(false);
                REQUESTS.set(Queue::default());
                SENT.set(None);
                unsafe { KillTimer(h, 1) };
                redraw_controls(h);
                return step(h, 1);
            }
            continue;
        }
        let Some(cmd) = pending() else { continue };
        let expected = match cmd {
            Command::Open => MFP_EVENT_TYPE_MEDIAITEM_SET,
            Command::Play(true) => MFP_EVENT_TYPE_PLAY,
            Command::Play(false) => MFP_EVENT_TYPE_PAUSE,
            Command::Seek(_) => MFP_EVENT_TYPE_POSITION_SET,
            Command::Rate(_) => MFP_EVENT_TYPE_RATE_SET,
        };
        if e.kind != expected { continue; }
        changed = true;
        if e.failed {
            rejected(&p);
            continue;
        }
        SENT.set(None);
        PLAYING.set(e.playing);
        REQUESTS.with_borrow_mut(|q| q.finish(e.playing));
        match cmd {
            Command::Open => {
                // Set gain before starting. Some audio renderers only accept it once playback starts.
                unsafe { let _ = p.SetVolume(volume()); }
            }
            Command::Play(true) => {
                set_vol(volume());
                read_rate(&p, None);
            }
            Command::Rate(_) => read_rate(&p, e.rate),
            _ => {}
        }
        duration(&p);
    }
    if changed {
        sample(h, &p, true);
        dispatch(h, &p);
    }
}

/// During playback the only periodic COM call is GetPosition. During transitions the timer
/// acts as a watchdog for sources which never deliver the requested event.
pub(in super::super) fn tick(h: HWND) {
    let Some(p) = player() else { return };
    if let Some(cmd) = pending() {
        let timeout = if cmd == Command::Open { OPEN_MS } else { COMMAND_MS };
        if SENT.get().is_none_or(|t| t.elapsed().as_millis() < u128::from(timeout)) { return; }
        if cmd == Command::Open { return failed(h); }
        rejected(&p);
        sample(h, &p, true);
        dispatch(h, &p);
    } else if PLAYING.get() {
        sample(h, &p, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_restores_last_nonzero_level_and_rejects_invalid_input() {
        set_vol(0.45);
        toggle_mute();
        assert_eq!(volume(), 0.0);
        toggle_mute();
        assert_eq!(volume(), 0.45);
        set_vol(f32::NAN);
        assert_eq!(volume(), 0.45);
        set_vol(1.5);
        assert_eq!(volume(), 1.0);
        set_vol(0.8);
    }
}
