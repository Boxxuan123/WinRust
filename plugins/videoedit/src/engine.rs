//! The editor only accepts local media files. All public times are source milliseconds.
mod files;
mod filters;
mod probe;
mod process;
mod text;

use process::{Mode, run};
use std::{
    path::{Path, PathBuf}, process::Command, sync::atomic::{AtomicBool, Ordering::Relaxed},
    thread, time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Tools {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    pub duration: i64,
    pub width: u32,
    pub height: u32,
    pub audio: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edit {
    pub start: i64,
    pub end: i64,
    pub turns: u8,
    pub flip: bool,
    pub crop: u8,
    pub speed: f32,
    pub volume: u32,
}

impl Default for Edit {
    fn default() -> Self {
        Self { start: 0, end: 0, turns: 0, flip: false, crop: 0, speed: 1.0, volume: 100 }
    }
}

impl Info {
    // Square-pixel image size after the same sequence as the geometry filters.
    pub fn frame_size(&self, edit: Edit) -> (u32, u32) {
        let (w, h) = if edit.turns % 2 == 1 { (self.height, self.width) } else { (self.width, self.height) };
        let (x, y) = match edit.crop {
            1 => (1, 1),
            2 => (16, 9),
            3 => (9, 16),
            _ => return (w, h),
        };
        (w.min(h.saturating_mul(x) / y).max(1), h.min(w.saturating_mul(y) / x).max(1))
    }
}

impl Edit {
    fn span(self) -> Result<i64, String> {
        if self.start < 0 || self.end <= self.start || !(0.5..=2.0).contains(&self.speed) || self.volume > 200 {
            return Err(text::invalid());
        }
        Ok(self.end - self.start)
    }

    fn timestamp(self, frame: u64) -> i64 {
        let delta = (frame as f64 * 1000.0 * f64::from(self.speed) / 12.0).round() as i64;
        self.start.saturating_add(delta).min(self.end - 1)
    }

    fn percentage(self, out_us: u64) -> u32 {
        let fraction = out_us as f64 * f64::from(self.speed) / ((self.end - self.start) as f64 * 1000.0);
        (fraction * 100.0).min(99.0) as u32
    }
}

impl Tools {
    pub fn find() -> Result<Self, String> {
        files::find().ok_or_else(text::missing)
    }

    pub fn probe(&self, path: &Path) -> Result<Info, String> {
        self.probe_file(&files::input(path)?, &AtomicBool::new(false))
    }

    fn probe_file(&self, path: &Path, cancel: &AtomicBool) -> Result<Info, String> {
        let mut cmd = process::command(&self.ffprobe);
        cmd.args(["-show_entries", "format=duration:stream=codec_type,width,height,sample_aspect_ratio,duration:stream_disposition=attached_pic,timed_thumbnails:stream_tags=rotate:stream_side_data=rotation", "-of", "flat"]);
        process::input(&mut cmd, path);
        let mut data = Vec::new();
        run(cmd, Mode::Capture(1 << 20), cancel, |bytes| data = bytes)?;
        probe::parse(&String::from_utf8_lossy(&data)).ok_or_else(text::unreadable)
    }

    fn video(&self, path: &Path, start: i64, duration: Option<i64>) -> Command {
        let mut cmd = process::command(&self.ffmpeg);
        cmd.args(["-nostdin", "-nostats", "-n", "-filter_threads", "2", "-threads", "3"]);
        if start > 0 { cmd.arg("-ss").arg(format!("{start}ms")); }
        // Both are input options: the trim range precedes any speed change.
        if let Some(ms) = duration { cmd.arg("-t").arg(format!("{ms}ms")); }
        process::input(&mut cmd, path);
        cmd.args(["-map", "0:V:0", "-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1"]);
        cmd
    }

    fn still(&self, path: &Path, at: i64, tail: bool, vf: &str) -> Command {
        let mut cmd = if tail {
            self.video(path, (at - 1000).max(0), Some(at.min(1000)))
        } else {
            self.video(path, at.max(0), None)
        };
        // Map the short tail into a single time bucket, keeping its last picture.
        // Only that frame is scaled or PNG-encoded, even for high-frame-rate sources.
        let filter = if tail {
            format!("trim=end={}ms,fps=1/2:round=down:eof_action=pass,{vf}", at.min(1000))
        } else { vf.to_owned() };
        cmd.args(["-frames:v", "1", "-vf", &filter]);
        cmd
    }

    pub fn frame(&self, path: &Path, edit: Edit, at: i64, width: u32, height: u32, cancel: &AtomicBool) -> Result<Vec<u8>, String> {
        process::check(cancel)?;
        let len = filters::frame_len(width, height)?;
        let path = files::input(path)?;
        let vf = filters::preview(edit, width, height, false)?;
        let mut bytes = Vec::new();
        let at_end = at > 0 && at == edit.end;
        for tail in [at_end, true] {
            let mut cmd = self.still(&path, at, tail, &vf);
            filters::raw(&mut cmd);
            run(cmd, Mode::Capture(len), cancel, |frame| bytes = frame)?;
            // Seeking beyond the last PTS may still land within the last frame's display interval.
            if !bytes.is_empty() || at <= 0 || tail { break; }
        }
        if bytes.len() != len { return Err(text::unreadable()); }
        Ok(bytes)
    }

    pub fn preview(&self, path: &Path, edit: Edit, width: u32, height: u32, cancel: &AtomicBool,
                   mut frame: impl FnMut(i64, Vec<u8>)) -> Result<(), String> {
        process::check(cancel)?;
        let len = filters::frame_len(width, height)?;
        let mut cmd = self.video(&files::input(path)?, edit.start, Some(edit.span()?));
        cmd.arg("-vf").arg(filters::preview(edit, width, height, true)?);
        filters::raw(&mut cmd);
        let mut first = None;
        let mut index = 0;
        run(cmd, Mode::Frames(len), cancel, |bytes| {
            let clock = first.get_or_insert_with(Instant::now);
            let due = Duration::from_secs_f64(index as f64 / 12.0);
            while let Some(left) = due.checked_sub(clock.elapsed()) {
                if cancel.load(Relaxed) { return; }
                thread::sleep(left.min(Duration::from_millis(12)));
            }
            frame(edit.timestamp(index), bytes);
            index += 1;
        })?;
        if index == 0 { return Err(text::unreadable()); }
        Ok(())
    }

    pub fn export(&self, source: &Path, destination: &Path, edit: Edit, cancel: &AtomicBool,
                  mut progress: impl FnMut(u32)) -> Result<(), String> {
        process::check(cancel)?;
        let path = files::input(source)?;
        let png = files::is_png(destination)?;
        if edit.start < 0 { return Err(text::invalid()); }
        let temp = files::Copy::new(destination, png)?;
        progress(0);
        if png {
            self.snapshot(&path, edit, &temp.file, cancel)?;
        } else {
            self.encode(&path, edit, &temp.file, cancel, &mut progress)?;
        }
        process::check(cancel)?;
        temp.publish()?;
        progress(100);
        Ok(())
    }

    fn snapshot(&self, path: &Path, edit: Edit, output: &Path, cancel: &AtomicBool) -> Result<(), String> {
        let vf = filters::geometry(edit)?;
        let at = edit.start;
        let at_end = at > 0 && at == edit.end;
        for tail in [at_end, true] {
            let mut cmd = self.still(path, at, tail, &vf);
            cmd.args(["-an", "-c:v", "png", "-fps_mode:v", "passthrough", "-f", "image2", "-update", "1"]).arg(output);
            run(cmd, Mode::Progress, cancel, |_| {})?;
            if at <= 0 || tail || std::fs::metadata(output).is_ok_and(|m| m.len() > 0) { break; }
            let _ = std::fs::remove_file(output);
        }
        Ok(())
    }

    fn encode(&self, path: &Path, edit: Edit, output: &Path, cancel: &AtomicBool,
              progress: &mut impl FnMut(u32)) -> Result<(), String> {
        let mut cmd = self.video(path, edit.start, Some(edit.span()?));
        cmd.args(["-progress", "pipe:1", "-abort_on", "empty_output_stream"]);
        let audio = edit.volume != 0 && self.probe_file(path, cancel)?.audio;
        filters::mp4(&mut cmd, edit, audio)?;
        cmd.arg(output);
        let mut reported = 0;
        run(cmd, Mode::Progress, cancel, |line| {
            let Ok(line) = std::str::from_utf8(&line) else { return };
            let Some(us) = line.trim().strip_prefix("out_time_us=").and_then(|n| n.parse().ok()) else { return };
            let percent = edit.percentage(us);
            if percent > reported {
                reported = percent;
                progress(percent);
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_follows_rotation_before_crop() {
        let source = Info { width: 640, height: 360, duration: 1000, audio: false };
        let edit = Edit { turns: 1, ..Default::default() };
        assert_eq!(source.frame_size(edit), (360, 640));
        assert_eq!(source.frame_size(Edit { crop: 1, ..edit }), (360, 360));
        assert_eq!(source.frame_size(Edit { crop: 2, ..edit }), (360, 202));
        assert_eq!(source.frame_size(Edit { crop: 3, ..edit }), (360, 640));
    }

    #[test]
    fn timing_is_in_source_milliseconds_and_completion_waits_for_publication() {
        let fast = Edit { start: 4000, end: 10_000, speed: 2.0, ..Default::default() };
        assert_eq!(fast.span(), Ok(6000));
        assert_eq!(fast.timestamp(12), 6000);
        assert_eq!(fast.timestamp(36), 9999);
        assert_eq!(fast.percentage(1_500_000), 50);
        assert_eq!(fast.percentage(3_001_000), 99);
        let slow = Edit { speed: 0.5, ..fast };
        assert_eq!(slow.timestamp(12), 4500);
        assert_eq!(slow.percentage(6_000_000), 50);
        assert!(Edit { speed: f32::NAN, ..fast }.span().is_err());
        assert!(Edit { start: i64::MIN, ..fast }.span().is_err());
        assert!(Edit { end: fast.start, ..fast }.span().is_err());
    }

    // Opt in explicitly. Normal builds and tests need no external video tools.
    #[test]
    #[ignore = "requires ffmpeg with libx264 and ffprobe"]
    fn trim_rotate_and_save_copies() {
        let tools = Tools::find().unwrap();
        let dir = std::env::temp_dir().join(format!("videoedit-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let source = dir.join("test clip 视频.mp4");
        let clip = dir.join("trim.mp4");
        let frame = dir.join("still.png");
        let cancel = AtomicBool::new(false);
        let mut cmd = process::command(&tools.ffmpeg);
        cmd.args(["-nostdin", "-n", "-f", "lavfi", "-i", "testsrc2=size=160x90:rate=20:duration=2",
            "-c:v", "libx264"]).arg(&source);
        process::run(cmd, Mode::Progress, &cancel, |_| {}).unwrap();
        let original = std::fs::read(&source).unwrap();
        let edit = Edit { start: 500, end: 1500, turns: 1, ..Default::default() };
        let mut progress = 0;
        tools.export(&source, &clip, edit, &cancel, |n| progress = n).unwrap();
        assert_eq!(progress, 100);
        let info = tools.probe(&clip).unwrap();
        assert_eq!((info.width, info.height), (90, 160));
        assert!((950..=1050).contains(&info.duration));
        tools.export(&source, &frame, edit, &cancel, |_| {}).unwrap();
        assert!(std::fs::read(&frame).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(tools.export(&source, &source, edit, &cancel, |_| {}).is_err());
        assert_eq!(std::fs::read(&source).unwrap(), original);
        for file in [source, clip, frame] { std::fs::remove_file(file).unwrap(); }
        std::fs::remove_dir(dir).unwrap(); // no partial exports left behind
    }
}
