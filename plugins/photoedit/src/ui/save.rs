use super::*;
use std::{ffi::OsString, os::windows::ffi::{OsStrExt, OsStringExt}, path::Path, sync::mpsc};
use windows_sys::Win32::UI::Controls::Dialogs::*;

fn suggested(file: &Path) -> PathBuf {
    let mut name = file.file_stem().unwrap_or_default().to_owned();
    name.push("-edit.png");
    file.with_file_name(name)
}

fn choose(hwnd: HWND, file: &Path) -> Result<Option<PathBuf>, String> {
    let filter = wide("PNG (*.png)\0*.png\0JPEG (*.jpg, *.jpeg)\0*.jpg;*.jpeg\0");
    let extension = wide("png");
    let title = wide(strings::save());
    let mut name = vec![0u16; 32768];
    for (dest, src) in name.iter_mut().take(32767).zip(suggested(file).as_os_str().encode_wide()) { *dest = src; }
    let mut dlg = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32, hwndOwner: hwnd, lpstrTitle: title.as_ptr(),
        lpstrFile: name.as_mut_ptr(), nMaxFile: name.len() as u32, lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1, lpstrDefExt: extension.as_ptr(),
        Flags: OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_EXPLORER | OFN_NOTESTFILECREATE,
        ..Default::default()
    };
    loop {
        if unsafe { GetSaveFileNameW(&mut dlg) } == 0 {
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 { Ok(None) } else { Err(format!("{} (0x{code:X})", strings::save())) };
        }
        let end = name.iter().position(|&x| x == 0).unwrap_or(name.len());
        let mut path = PathBuf::from(OsString::from_wide(&name[..end]));
        if path.extension().is_none() {
            path.set_extension(if dlg.nFilterIndex == 2 { "jpg" } else { "png" });
        }
        if !path.exists() { return Ok(Some(path)); }
        error(hwnd, strings::exists());
    }
}

pub(super) fn start(hwnd: HWND) {
    let file = state(|a| a.file.clone());
    let target = match choose(hwnd, &file) {
        Ok(Some(path)) => path,
        Ok(None) => return,
        Err(e) => return error(hwnd, &e),
    };
    let (send, receive) = mpsc::channel();
    let (source, edit) = state(|a| {
        a.saving = Some(receive);
        (a.source.clone(), a.history.current())
    });
    let handle = hwnd as usize;
    let result = std::thread::Builder::new().spawn(move || {
        let result = crate::com(|| crate::codec::save(&target, &edit.render(&source)?));
        if send.send(result).is_ok() {
            unsafe { PostMessageW(handle as HWND, WM_SAVED, 0, 0) };
        }
    });
    if let Err(e) = result {
        state(|a| a.saving = None);
        error(hwnd, &e.to_string());
    }
    redraw(hwnd);
}

pub(super) fn finish(hwnd: HWND) {
    let result = state(|a| {
        let r = a.saving.as_ref()?.try_recv().ok()?;
        a.saving = None;
        Some(r)
    });
    match result {
        Some(Ok(())) => close_window(hwnd, true),
        Some(Err(e)) => { redraw(hwnd); error(hwnd, &e); }
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_copy_preserves_the_full_base_name() {
        assert_eq!(suggested(Path::new(r"C:\a b\风景.1.jpg")), Path::new(r"C:\a b\风景.1-edit.png"));
    }
}
