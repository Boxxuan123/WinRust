//! Portable MFPlay window with its own controls and a shared editor launch command.
mod caption;
mod commands;
#[path = "../../../wintools/src/player/editor.rs"]
mod editor;
mod gdip;
mod icons;
mod layout;
mod media;
mod paint;
mod playlist;
mod state;
mod strings;
mod text;
mod transport;
mod wndproc;

use crate::gui::*;
use std::path::PathBuf;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};

pub fn run(path: Option<PathBuf>) {
    let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    let _graphics = gdip::start();
    let h = window("wintools-player", strings::title(), 960, 620, wndproc::proc, MAIN, 0);
    if let Some(p) = path {
        media::open_all(h, vec![p]);
    }
    crate::gui::run(h, commands::KEYS);
    if initialized {
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use super::playlist::{Shown, clock, m3u, neighbour, srt};
    use super::state::TICKS;
    use std::path::PathBuf;

    #[test]
    fn reads_subrip() {
        let cues = srt("1\r\n00:00:01,500 --> 00:00:02,000\r\n<i>Привет</i>\r\n{\\an8}мир\r\n\r\nbroken\r\n\r\n2\r\n01:00:00.000 --> 01:00:01.000 X1:10\r\nb");
        assert_eq!(cues, [(15 * TICKS / 10, 2 * TICKS, "Привет\r\nмир".to_string()), (3600 * TICKS, 3601 * TICKS, "b".to_string())]);
        assert!(srt("9999999999999999999:00:00,000 --> 1,0").is_empty());
    }

    #[test]
    fn current_row_tracks_file_and_list_changes() {
        use super::state::{CURRENT, set_current, set_list};

        set_list(vec!["a".into(), "b".into(), "b".into()]);
        set_current("b".into());
        assert_eq!(CURRENT.get(), Some(1));
        set_list(vec!["a".into()]);
        assert_eq!(CURRENT.get(), None);
        set_list(vec!["b".into(), "a".into()]);
        assert_eq!(CURRENT.get(), Some(0));
        set_current("a".into());
        assert_eq!(CURRENT.get(), Some(1));
    }

    #[test]
    fn playlist_wraps_and_skips_other_files() {
        let f = |n: &str| PathBuf::from(n);
        let all = vec![f("b.MP3"), f("a.mp4"), f("c.txt")];
        assert_eq!(neighbour(&all, 0, 1), Some(f("a.mp4")));
        assert_eq!(neighbour(&all, 1, -1), Some(f("b.MP3")));
        assert_eq!(neighbour(&all, 0, -1), Some(f("c.txt")));
        assert_eq!(neighbour(&[], 0, 1), None);
        assert_eq!(m3u("#EXTM3U\r\na.mp3\r\nhttp://x/y\r\n", &f("d")), [f("d").join("a.mp3")]);
        assert_eq!(clock(3723 * TICKS), "1:02:03");
    }

    #[test]
    fn timer_repaints_only_what_changed_on_screen() {
        let len = 7200 * TICKS;
        let at = |pos| Shown::new(pos, len, (pos as f64 / len as f64) as f32, 800);
        assert_eq!(at(90 * TICKS), at(90 * TICKS + TICKS / 4));
        assert_ne!(at(90 * TICKS), at(91 * TICKS)); // same pixel, new second
        assert_ne!(at(94 * TICKS), at(94 * TICKS + 3 * TICKS / 4)); // same second, new pixel
        assert_ne!(Shown::new(TICKS, len, 0.5, 800), Shown::new(TICKS, len + TICKS, 0.5, 800));
    }
}
