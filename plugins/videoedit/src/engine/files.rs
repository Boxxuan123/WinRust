use super::{Tools, text};
use std::{
    env, fs, io, os::windows::{ffi::OsStrExt, fs::MetadataExt},
    path::{Component, Path, PathBuf, Prefix},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, GetDriveTypeW, MoveFileW},
    System::WindowsProgramming::{DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOVABLE},
};

fn drive(path: &Path) -> Option<u8> {
    if !path.is_absolute() { return None; }
    let mut components = path.components();
    let Component::Prefix(prefix) = components.next()? else { return None };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return None };
    // No device namespaces, network shares, alternate streams or protocol strings.
    for part in components {
        match part {
            Component::RootDir => {}
            Component::Normal(name) if !name.as_encoded_bytes().iter().any(|&b| matches!(b, 0 | b':')) => {}
            _ => return None,
        }
    }
    Some(letter)
}

fn local(path: &Path) -> bool {
    let Some(letter) = drive(path) else { return false };
    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_CDROM | DRIVE_RAMDISK)
}

/// Check ancestors in order so neither a mapped drive nor an intermediate junction can redirect IO to a share.
fn existing(path: &Path) -> Option<fs::Metadata> {
    if !local(path) { return None; }
    let mut current = PathBuf::new();
    let mut last = None;
    for part in path.components() {
        current.push(part);
        if matches!(part, Component::Normal(_)) {
            let meta = fs::symlink_metadata(&current).ok()?;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 { return None; }
            last = Some(meta);
        }
    }
    last.or_else(|| fs::metadata(path).ok())
}

pub(super) fn input(path: &Path) -> Result<PathBuf, String> {
    let path = std::path::absolute(path).map_err(|e| e.to_string())?;
    if !existing(&path).is_some_and(|m| m.is_file()) { return Err(text::local()); }
    Ok(path)
}

fn pair(dir: &Path) -> Option<Tools> {
    if !existing(dir)?.is_dir() { return None; }
    let ffmpeg = dir.join("ffmpeg.exe");
    let ffprobe = dir.join("ffprobe.exe");
    for exe in [&ffmpeg, &ffprobe] {
        let meta = fs::symlink_metadata(exe).ok()?;
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 { return None; }
    }
    Some(Tools { ffmpeg, ffprobe })
}

pub(super) fn find() -> Option<Tools> {
    let exe = env::current_exe().ok()?;
    if let Some(tools) = exe.parent().and_then(pair) { return Some(tools); }
    let cwd = env::current_dir().ok()?;
    env::split_paths(&env::var_os("PATH")?).find_map(|dir| {
        if !dir.is_absolute() { return None; }
        let dir = std::path::absolute(dir).ok()?;
        if dir.as_os_str().eq_ignore_ascii_case(&cwd) { return None; }
        pair(&dir)
    })
}

pub(super) fn is_png(path: &Path) -> Result<bool, String> {
    let ext = path.extension().unwrap_or_default();
    if ext.eq_ignore_ascii_case("png") { return Ok(true); }
    if ext.eq_ignore_ascii_case("mp4") { return Ok(false); }
    Err(text::format())
}

fn wide(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}

/// An exclusively created directory in the destination folder keeps the final name out of FFmpeg.
/// MoveFileW publishes the completed file without replacing a target created during the encode.
pub(super) struct Copy {
    pub file: PathBuf,
    directory: PathBuf,
    destination: PathBuf,
}

impl Copy {
    pub fn new(destination: &Path, png: bool) -> Result<Self, String> {
        static ID: AtomicU64 = AtomicU64::new(0);
        let destination = std::path::absolute(destination).map_err(|e| e.to_string())?;
        let parent = destination.parent().ok_or_else(text::local)?;
        if !local(&destination) || !existing(parent).is_some_and(|m| m.is_dir()) { return Err(text::local()); }
        if fs::symlink_metadata(&destination).is_ok() { return Err(text::exists()); }
        let directory = loop {
            let name = format!(".winrust-video-{}-{}", std::process::id(), ID.fetch_add(1, Relaxed));
            let temp = parent.join(name);
            match fs::create_dir(&temp) {
                Ok(()) => break temp,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        };
        let file = directory.join(if png { "frame.png" } else { "copy.mp4" });
        Ok(Self { file, directory, destination })
    }

    pub fn publish(self) -> Result<(), String> {
        if !fs::symlink_metadata(&self.file).is_ok_and(|m| m.is_file() && m.len() > 0) {
            return Err(text::unreadable());
        }
        if unsafe { MoveFileW(wide(&self.file).as_ptr(), wide(&self.destination).as_ptr()) } == 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::AlreadyExists { return Err(text::exists()); }
            return Err(err.to_string());
        }
        Ok(())
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
        let _ = fs::remove_dir(&self.directory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_absolute_drive_paths_and_supported_outputs() {
        assert_eq!(drive(Path::new(r"C:\个人文件\input.mp4")), Some(b'C'));
        for path in ["http://server/movie", r"\\server\share\a.mov", r"\\.\pipe\video", r"C:\a:movie", "a.mov"] {
            assert_eq!(drive(Path::new(path)), None);
        }
        assert_eq!(is_png(Path::new("FRAME.PNG")), Ok(true));
        assert_eq!(is_png(Path::new("copy.mp4")), Ok(false));
        assert!(is_png(Path::new("overwrite.mov")).is_err());
    }
}
