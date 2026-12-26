mod control;
mod notify;
mod queue;

use super::layout::layout;
use super::playlist::{folder_of, is_media, is_video, m3u, neighbour, srt};
use super::state::*;
use super::strings::title;
use crate::gui::*;
use std::{cell::Cell, path::{Path, PathBuf}};
use windows::Win32::Media::MediaFoundation::MFP_CREATION_OPTIONS;
use windows_sys::Win32::{
    Graphics::Gdi::InvalidateRect,
    System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
};
use winrust_common::t;

pub(super) use control::{edit_position, events, pause, requested_rate, seek_target, seek_to, set_rate, set_vol, shutdown, skip, sync_timer, tick, toggle, toggle_mute};

pub(super) type MFPCreateMediaPlayerFn = unsafe extern "system" fn(
    windows::core::PCWSTR,
    windows::core::BOOL,
    MFP_CREATION_OPTIONS,
    *mut std::ffi::c_void,
    windows::Win32::Foundation::HWND,
    *mut *mut std::ffi::c_void,
) -> windows::core::HRESULT;

/// Media Foundation's player is missing on WinPE and Server Core without the feature. The exe does not import mfplay.dll
/// at all: MFPCreateMediaPlayer is resolved on first use, so the controls can open even without it.
pub(super) fn mfplay_create() -> Option<MFPCreateMediaPlayerFn> {
    static FN: std::sync::OnceLock<Option<MFPCreateMediaPlayerFn>> = std::sync::OnceLock::new();
    *FN.get_or_init(|| unsafe {
        let h = LoadLibraryExW(w("mfplay.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return None;
        }
        let p = GetProcAddress(h, c"MFPCreateMediaPlayer".as_ptr() as *const u8)?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, MFPCreateMediaPlayerFn>(p))
    })
}

pub(super) fn no_mfplay() -> &'static str {
    t!("Медиаплеер недоступен: в этой системе нет Media Foundation (mfplay.dll)", "The player is unavailable: this system has no Media Foundation (mfplay.dll)", ar: "المشغّل غير متوفر لأن النظام يفتقر إلى Media Foundation (mfplay.dll)", ja: "プレーヤーを使用できません: このシステムには Media Foundation (mfplay.dll) がありません", zh: "播放器不可用：此系统没有 Media Foundation (mfplay.dll)", es: "El reproductor no está disponible: este sistema no tiene Media Foundation (mfplay.dll)", tw: "播放器無法使用：此系統沒有 Media Foundation (mfplay.dll)", ko: "플레이어를 사용할 수 없습니다. 이 시스템에 Media Foundation(mfplay.dll)이 없습니다", uk: "Медіаплеєр недоступний: у цій системі немає Media Foundation (mfplay.dll)")
}

pub(super) fn open(h: HWND, p: PathBuf) {
    let Some(create) = mfplay_create() else {
        return info(h, no_mfplay());
    };
    let Ok(p) = std::path::absolute(&p) else { return };
    shutdown();
    let new = match notify::start(create, h, &p) {
        Ok(player) => player,
        Err(e) => {
            clear_screen(h);
            return info(h, &format!("{}: {e}", p.display()));
        }
    };
    control::begin(h, new);
    set_current(p.clone());
    let video = is_video(&p);
    if CURRENT.get().is_none() && (!video || LIST_SHOWN.get()) {
        set_list(folder_of(&p));
    }
    let at = CURRENT.get();
    let kind = if video {
        ScreenKind::Video
    } else {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let total = LIST.with_borrow(Vec::len);
        let ext = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
        let sub = if total > 1 { format!("{} / {}", at.unwrap_or(0) + 1, total) } else { ext };
        ScreenKind::Audio(name, sub)
    };
    SCREEN.with_borrow_mut(|s| *s = kind);
    if SCREEN_HWND.get() != 0 {
        unsafe { InvalidateRect(SCREEN_HWND.get() as HWND, std::ptr::null(), 0) };
    }
    load_subs(h, &p.with_extension("srt"));
    set_text(h, &format!("{} — {}", p.file_name().unwrap_or_default().to_string_lossy(), title()));
    events(h); // a synchronous codec may have delivered a notification before start returned
}

/// Opening a video directly should not wait for an entire directory to be read and sorted.
pub(super) fn ensure_list() {
    if LIST.with_borrow(Vec::is_empty) {
        if let Some(p) = current_file() {
            set_list(folder_of(&p));
        }
    }
}

pub(super) fn step(h: HWND, by: isize) {
    ensure_list();
    let Some(cur) = CURRENT.get() else { return };
    let next = LIST.with_borrow(|files| neighbour(files, cur, by));
    if let Some(p) = next {
        open(h, p);
    }
}

pub(super) fn read_text(p: &Path) -> Option<String> {
    let small = std::fs::metadata(p).is_ok_and(|m| m.len() < 4 << 20);
    small.then(|| std::fs::read(p).ok()).flatten().and_then(|b| crate::notepad::decode(&b)).map(|d| d.0)
}

thread_local! {
    static CURSOR: Cell<(i64, usize)> = const { Cell::new((0, 0)) };
}

pub(super) fn load_subs(h: HWND, p: &Path) {
    let mut cues = read_text(p).map(|t| srt(&t)).unwrap_or_default();
    cues.sort_by_key(|c| c.0);
    SUBS.set(cues);
    CURSOR.set((0, 0));
    update_subtitles(POS.get());
    layout(h);
}

/// Only advance past expired cues. Reset on a backward seek and allocate only on a text change.
fn update_subtitles(pos: i64) -> bool {
    SUBS.with_borrow(|cues| {
        let (last, mut i) = CURSOR.get();
        if pos < last { i = 0; }
        while cues.get(i).is_some_and(|c| c.1 <= pos) {
            i += 1;
        }
        CURSOR.set((pos, i));
        let line = cues.get(i).filter(|c| c.0 <= pos).map_or("", |c| c.2.as_str());
        SUB_LINE.with_borrow_mut(|cur| {
            if cur == line { return false; }
            cur.clear();
            cur.push_str(line);
            true
        })
    })
}

/// Several files make a playlist of their own; one .m3u is read as a list; one file brings its folder.
pub(super) fn open_all(h: HWND, mut files: Vec<PathBuf>) {
    if files.len() == 1 && files[0].extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) {
        return load_subs(h, &files[0]);
    }
    if files.len() == 1 && files[0].extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8")) {
        let dir = files[0].parent().map(Path::to_path_buf).unwrap_or_default();
        files = read_text(&files[0]).map(|t| m3u(&t, &dir)).unwrap_or_default();
        files.retain(|f| is_media(f));
        if files.is_empty() {
            return info(h, t!("В списке нет файлов", "The list has no files", ar: "القائمة فارغة", ja: "リストは空です", pt: "A lista está vazia", zh: "列表为空", cs: "Seznam je prázdný", de: "Die Liste ist leer", fr: "La liste est vide", tr: "Liste boş", ko: "목록이 비어 있습니다", tw: "播放清單中沒有檔案", uk: "У списку немає файлів", es: "La lista no tiene archivos"));
        }
    } else if files.len() < 2 {
        set_list(vec![]);
        if let Some(p) = files.pop() {
            open(h, p);
        }
        return;
    }
    for file in &mut files {
        if let Ok(absolute) = std::path::absolute(&*file) {
            *file = absolute;
        }
    }
    let first = files[0].clone();
    set_list(files);
    open(h, first);
}

pub(super) fn save_list(h: HWND) {
    ensure_list();
    let Some(mut to) = save_file(h, "", "*.m3u8|*.m3u8|") else { return };
    if to.extension().is_none() {
        to.set_extension("m3u8");
    }
    let body: String = LIST.with_borrow(|l| l.iter().map(|f| format!("{}\r\n", f.display())).collect());
    if let Err(e) = crate::notepad::write_atomic(&to, body.as_bytes()) {
        info(h, &format!("{}: {e}", to.display()));
    }
}

pub(super) fn frac(r: &RECT, x: i32) -> f32 {
    let w = (r.right - r.left).max(1);
    ((x - r.left) as f32 / w as f32).clamp(0.0, 1.0)
}

fn clear_screen(h: HWND) {
    SCREEN.set(ScreenKind::Empty);
    clear_current();
    SUBS.set(vec![]);
    SUB_LINE.with_borrow_mut(String::clear);
    set_text(h, title());
    layout(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_change_once_per_cue_and_follow_backward_seeks() {
        SUBS.set(vec![(1, 3, "one".into()), (5, 8, "two".into())]);
        assert!(update_subtitles(2));
        assert!(!update_subtitles(2));
        assert!(update_subtitles(3));
        assert!(update_subtitles(7));
        assert!(update_subtitles(1));
        assert!(SUB_LINE.with_borrow(|s| s == "one"));
        SUBS.set(vec![]);
        assert!(update_subtitles(1));
    }
}
