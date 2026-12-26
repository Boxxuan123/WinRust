//! The viewer only owns the entry point. The editor reads the original file, including its alpha channel.
use winrust_common::shortcuts::Action;

use crate::{APP, App, album, title, wide};
use std::{
    io, path::Path, process::{Command, Stdio},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::InvalidateRect,
    UI::{Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled}, WindowsAndMessaging::*},
};

pub(crate) const WM_EDITOR_EXIT: u32 = WM_APP + 6;
pub(crate) const WM_EDITOR_READY: u32 = WM_APP + 4; // photoedit posts its process ID once its own window is visible
pub(crate) const WM_EDITOR_CLOSING: u32 = WM_APP + 5;

#[derive(Default)]
pub(crate) struct Entry {
    pid: Option<u32>,
    saved: bool,
}

impl Entry {
    fn matches_editor(&self, sender: WPARAM) -> bool {
        self.pid.is_some_and(|pid| pid as usize == sender)
    }
}

fn available(a: &App) -> bool {
    // The previous pixels can stay on screen while files[idx] already points to the next file.
    a.note.is_empty() && a.img.is_some() && a.idx < a.files.len() && a.edit.pid.is_none() && a.drag.is_none()
}

fn command(viewer: &Path, image: &Path, turns: u8, hwnd: usize) -> Command {
    let mut cmd = Command::new(viewer.with_file_name("photoedit.exe"));
    cmd.arg(image).arg("--turns").arg(turns.to_string()).arg("--owner").arg(hwnd.to_string())
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd
}

fn spawn(hwnd: HWND, path: &Path, turns: u8) -> io::Result<u32> {
    let owner = hwnd as usize;
    let mut child = command(&std::env::current_exe()?, &std::path::absolute(path)?, turns, owner).spawn()?;
    let pid = child.id();
    // Wait only during an edit, without a polling timer. A crash also signals the process handle.
    std::thread::Builder::new().spawn(move || {
        let ok = child.wait().is_ok_and(|exit| exit.success());
        unsafe { PostMessageW(owner as HWND, WM_EDITOR_EXIT, pid as usize, ok as isize) };
    })?;
    Ok(pid)
}

fn error(hwnd: HWND, text: &str) {
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide(Action::PhotoEdit.label()).as_ptr(), MB_OK | MB_ICONERROR) };
}

pub(crate) fn launch(hwnd: HWND) {
    let Some((path, turns)) = APP.with_borrow(|a| available(a).then(|| (a.files[a.idx].clone(), a.turns))) else { return };
    match spawn(hwnd, &path, turns) {
        Ok(pid) => {
            APP.with_borrow_mut(|a| {
                a.edit.pid = Some(pid);
            });
            unsafe {
                EnableWindow(hwnd, 0);
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
        }
        Err(e) => error(hwnd, &winrust_common::tf!(
            "Не удалось запустить редактор (photoedit.exe).\n{}", "Could not start the editor (photoedit.exe).\n{}",
            ar: "تعذّر بدء محرر الصور (photoedit.exe).\n{}", ja: "エディター (photoedit.exe) を起動できませんでした。\n{}", pt: "Não foi possível iniciar o editor (photoedit.exe).\n{}",
            zh: "无法启动图片编辑器 (photoedit.exe)。\n{}", cs: "Editor (photoedit.exe) se nepodařilo spustit.\n{}",
            es: "No se pudo iniciar el editor (photoedit.exe).\n{}", de: "Der Editor (photoedit.exe) konnte nicht gestartet werden.\n{}",
            fr: "Impossible de lancer l’éditeur (photoedit.exe).\n{}", tr: "Düzenleyici (photoedit.exe) başlatılamadı.\n{}",
            tw: "無法啟動圖片編輯器 (photoedit.exe)。\n{}", ko: "편집기(photoedit.exe)를 시작할 수 없습니다.\n{}",
            uk: "Не вдалося запустити редактор (photoedit.exe).\n{}", e
        )),
    }
}

pub(crate) fn message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if !APP.with_borrow(|a| a.edit.matches_editor(wp)) {
        return 0;
    }
    if msg == WM_EDITOR_READY {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    } else if msg == WM_EDITOR_CLOSING {
        // Let the foreground editor hand focus back before its window disappears.
        APP.with_borrow_mut(|a| a.edit.saved = lp != 0);
        unsafe {
            EnableWindow(hwnd, 1);
            ShowWindow(hwnd, SW_SHOWNA);
        }
        return 1;
    } else {
        let saved = APP.with_borrow_mut(|a| {
            a.edit.pid = None;
            std::mem::take(&mut a.edit.saved)
        });
        unsafe {
            if IsWindowVisible(hwnd) == 0 || IsWindowEnabled(hwnd) == 0 {
                EnableWindow(hwnd, 1);
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
        // Make the new copy reachable with the arrow keys without losing the original's zoom or rotation.
        if saved {
            let original = APP.with_borrow(|a| a.files.get(a.idx).cloned());
            if let Some(listing) = original.as_deref().and_then(album::listing) {
                APP.with_borrow_mut(|a| (a.files, a.idx) = listing);
                title(hwnd);
            }
        }
        if lp == 0 {
            error(hwnd, winrust_common::t!(
                "Редактор неожиданно закрылся.", "The editor closed unexpectedly.",
                ar: "أُغلق محرر الصور بشكل غير متوقع.", ja: "エディターが予期せず終了しました。", pt: "O editor foi fechado inesperadamente.",
                zh: "图片编辑器意外退出。", cs: "Editor se neočekávaně ukončil.", es: "El editor se cerró inesperadamente.",
                de: "Der Editor wurde unerwartet beendet.", fr: "L’éditeur s’est fermé de manière inattendue.",
                tr: "Düzenleyici beklenmedik bir şekilde kapandı.", tw: "圖片編輯器意外結束。",
                ko: "편집기가 예기치 않게 종료되었습니다.", uk: "Редактор несподівано закрився."
            ));
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode::Img, wndproc::{KeyAction, photo_key_action}};
    use std::sync::Arc;
    use winrust_common::shortcuts::{MOD_CONTROL, Shortcut, defaults};

    #[test]
    fn editing_is_configurable_and_does_not_take_plain_e() {
        let mut t = defaults();
        let key = b'E' as u32;
        assert_eq!(photo_key_action(&t, key, MOD_CONTROL), Some(KeyAction::Edit));
        assert_eq!(photo_key_action(&t, key, 0), None);
        t[Action::PhotoEdit as usize] = Shortcut::new(0, key);
        assert_eq!(photo_key_action(&t, key, MOD_CONTROL), None);
        assert_eq!(photo_key_action(&t, key, 0), Some(KeyAction::Edit));
        t[Action::PhotoEdit as usize] = winrust_common::shortcuts::NONE;
        assert_eq!(photo_key_action(&t, key, 0), None);
        assert_eq!(photo_key_action(&t, key, MOD_CONTROL), None);
        assert!(!crate::wndproc::allow_key_event(KeyAction::Edit, 1 << 30));
    }

    #[test]
    fn only_the_current_finished_picture_can_be_edited_once() {
        let mut a = App { files: vec!["a.png".into()], ..App::default() };
        assert!(!available(&a));
        a.img = Some(Arc::new(Img { w: 1, h: 1, bgra: vec![0; 4] }));
        a.note = "...".into();
        assert!(!available(&a));
        a.note.clear();
        assert!(available(&a));
        a.edit.pid = Some(55);
        assert!(!available(&a));
        assert!(a.edit.matches_editor(55));
        assert!(!a.edit.matches_editor(44));
        a.edit.pid = None;
        assert!(!a.edit.matches_editor(55));
    }

    #[test]
    fn command_passes_the_original_path_and_relative_orientation() {
        let image = r"C:\Photos\春 夏.png";
        let cmd = command(Path::new(r"C:\Program Files\photoview\photoview.exe"), Path::new(image), 3, 987);
        assert_eq!(cmd.get_program(), r"C:\Program Files\photoview\photoedit.exe");
        assert!(cmd.get_args().eq([image, "--turns", "3", "--owner", "987"]));
    }
}
