#![windows_subsystem = "windows"]
// photoedit <image> [--turns N] [--owner HWND]. No background service or persistent editor state.
mod codec;
mod edit;
mod ui;

use std::{ffi::OsString, path::PathBuf};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

struct Launch {
    file: PathBuf,
    turns: u8,
    viewer: usize,
}

fn launch(mut args: impl Iterator<Item = OsString>) -> Option<Launch> {
    let file = PathBuf::from(args.next()?);
    let mut job = Launch { file, turns: 0, viewer: 0 };
    while let Some(key) = args.next() {
        let value = args.next()?;
        match key.to_str()? {
            "--owner" => job.viewer = value.to_str()?.parse().ok()?,
            "--turns" => job.turns = value.to_str()?.parse::<u8>().ok()? % 4,
            _ => return None,
        }
    }
    Some(job)
}

fn com<F: FnOnce() -> Result<(), String>>(f: F) -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().map_err(|e| e.message())?;
    let result = f();
    unsafe { CoUninitialize() };
    result
}

fn main() {
    let Some(job) = launch(std::env::args_os().skip(1)) else { return };
    if let Err(error) = com(|| {
        let image = codec::decode(&job.file)?;
        ui::run(job, image)
    }) {
        ui::error(std::ptr::null_mut(), &error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_keeps_spaces_unicode_and_the_viewers_rotation() {
        let parse = |args: &[&str]| launch(args.iter().map(OsString::from));
        let job = parse(&["图片 1.png", "--turns", "3", "--owner", "314"]).unwrap();
        assert_eq!((job.file, job.turns, job.viewer), (PathBuf::from("图片 1.png"), 3, 314));
        assert_eq!(parse(&["--owner"]).unwrap().viewer, 0);
        assert!(parse(&["pic", "--owner", "bad"]).is_none());
        assert!(parse(&["pic", "--turns"]).is_none());
    }
}
