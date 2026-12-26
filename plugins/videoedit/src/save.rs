use super::*;
use std::{ffi::OsString, os::windows::ffi::{OsStrExt, OsStringExt}, path::Path};
use windows_sys::Win32::UI::Controls::Dialogs::*;

fn suggested(source: &Path, snapshot: bool, number: usize) -> PathBuf {
    let mut name = source.file_stem().unwrap_or_default().to_os_string();
    name.push(if snapshot { "-frame" } else { "-edit" });
    if number > 1 { name.push(format!("-{number}")); }
    name.push(if snapshot { ".png" } else { ".mp4" });
    source.with_file_name(name)
}

fn choose(h: HWND, source: &Path, snapshot: bool) -> Result<Option<PathBuf>, String> {
    let ext = if snapshot { "png" } else { "mp4" };
    let extension = w(ext);
    let filter = w(&format!("{} (*.{ext})\0*.{ext}\0", ext.to_uppercase()));
    let title = w(if snapshot { strings::snapshot() } else { shared::save() });
    let next = (1..=1000).map(|i| suggested(source, snapshot, i))
        .find(|f| !f.exists()).ok_or_else(|| shared::exists().to_owned())?;
    let folder: Vec<u16> = next.parent().unwrap_or(Path::new("")).as_os_str().encode_wide().chain([0]).collect();
    let mut file = vec![0u16; 32768];
    let name = next.file_name().unwrap_or_default();
    for (out, c) in file.iter_mut().take(32767).zip(name.encode_wide()) { *out = c; }
    let mut dlg = OPENFILENAMEW {
        hwndOwner: h, lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrTitle: title.as_ptr(), lpstrFile: file.as_mut_ptr(), nMaxFile: file.len() as u32,
        lpstrInitialDir: folder.as_ptr(),
        lpstrFilter: filter.as_ptr(), lpstrDefExt: extension.as_ptr(), nFilterIndex: 1,
        Flags: OFN_DONTADDTORECENT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY | OFN_EXPLORER | OFN_NOTESTFILECREATE,
        ..Default::default()
    };
    loop {
        if unsafe { GetSaveFileNameW(&mut dlg) } == 0 {
            let code = unsafe { CommDlgExtendedError() };
            return if code == 0 { Ok(None) } else { Err(format!("{} (0x{code:X})", shared::save())) };
        }
        let end = file.iter().position(|&n| n == 0).unwrap_or(file.len());
        let mut path = PathBuf::from(OsString::from_wide(&file[..end]));
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { path.set_extension(ext); }
        if !path.exists() { return Ok(Some(path)); }
        info(h, shared::exists());
    }
}

pub fn start(h: HWND, snapshot: bool) {
    let file = with(|a| { a.stop(); a.file.clone() });
    let to = match choose(h, &file, snapshot) {
        Ok(Some(to)) => to,
        Ok(None) => return,
        Err(e) => return info(h, &e),
    };
    with(|a| {
        let mut edit = a.tl.edit;
        if snapshot { edit.start = a.tl.cursor; }
        a.saving = Some(0);
        a.request(edit, Task::Save(to));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggested_names_do_not_lose_unicode_or_dots() {
        let p = Path::new(r"D:\作品\山 1.3.mov");
        assert_eq!(suggested(p, false, 1), Path::new(r"D:\作品\山 1.3-edit.mp4"));
        assert_eq!(suggested(p, true, 2), Path::new(r"D:\作品\山 1.3-frame-2.png"));
    }
}
