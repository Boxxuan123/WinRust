//! Source time stays in milliseconds, even when the output plays at a different speed.
use crate::{engine::Edit, gui::RECT};

pub fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT { RECT { left, top, right, bottom } }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Undo, Redo, Reset, Snapshot, Save, Preview, SetIn, SetOut, Left, Right, Flip,
    Crop(u8), Slower, Faster, Normal, Mute, Volume, In, Out, Seek,
}

impl Part {
    pub fn draggable(self) -> bool { matches!(self, Self::In | Self::Out | Self::Seek | Self::Volume) }
}

pub struct Timeline {
    pub duration: i64,
    pub cursor: i64,
    pub edit: Edit,
    pub saved: Edit,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    audible: u32,
}

pub fn clock(ms: i64) -> String {
    let seconds = ms / 1000;
    let short = format!("{:02}:{:02}.{:01}", seconds / 60 % 60, seconds % 60, ms / 100 % 10);
    if seconds >= 3600 { format!("{}:{short}", seconds / 3600) } else { short }
}

impl Timeline {
    pub fn new(duration: i64, pos: i64) -> Self {
        let edit = Edit { end: duration, ..Default::default() };
        Self { duration, cursor: pos.clamp(0, duration), edit, saved: edit, undo: vec![], redo: vec![], audible: 100 }
    }

    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }

    pub fn output_duration(&self) -> i64 {
        ((self.edit.end - self.edit.start) as f64 / f64::from(self.edit.speed)).round() as i64
    }

    pub fn preview(&self) -> Edit {
        let mut e = self.edit;
        if self.cursor >= e.start && self.cursor < e.end - 100 { e.start = self.cursor; }
        e
    }

    // Record a slider gesture once, regardless of how many mouse moves it generated.
    pub fn commit(&mut self, before: Edit) {
        if before == self.edit { return; }
        if self.undo.len() >= 100 { self.undo.remove(0); }
        self.undo.push(before);
        self.redo.clear();
    }

    pub fn drag(&mut self, part: Part, value: i64) {
        let gap = self.duration.min(100);
        match part {
            Part::In => {
                self.edit.start = value.clamp(0, self.edit.end - gap);
                self.cursor = self.edit.start;
            }
            Part::Out => {
                self.edit.end = value.clamp(self.edit.start + gap, self.duration);
                self.cursor = self.edit.end;
            }
            Part::Seek => self.cursor = value.clamp(0, self.duration),
            Part::Volume => self.edit.volume = value.clamp(0, 200) as u32,
            _ => {}
        }
    }

    pub fn action(&mut self, part: Part) {
        let before = self.edit;
        match part {
            Part::Undo => {
                if let Some(e) = self.undo.pop() { self.redo.push(before); self.edit = e; }
                return;
            }
            Part::Redo => {
                if let Some(e) = self.redo.pop() { self.undo.push(before); self.edit = e; }
                return;
            }
            Part::Reset => self.edit = Edit { end: self.duration, ..Default::default() },
            Part::SetIn => self.drag(Part::In, self.cursor),
            Part::SetOut => self.drag(Part::Out, self.cursor),
            Part::Left | Part::Right => {
                let clockwise = (part == Part::Right) ^ self.edit.flip;
                self.edit.turns = (self.edit.turns + if clockwise { 1 } else { 3 }) % 4;
            }
            Part::Flip => self.edit.flip = !self.edit.flip,
            Part::Crop(n) => self.edit.crop = n,
            Part::Slower => self.edit.speed = (self.edit.speed - 0.25).max(0.5),
            Part::Faster => self.edit.speed = (self.edit.speed + 0.25).min(2.0),
            Part::Normal => self.edit.speed = 1.0,
            Part::Mute => {
                self.edit.volume = if self.edit.volume == 0 {
                    self.audible
                } else {
                    self.audible = self.edit.volume;
                    0
                };
            }
            _ => {}
        }
        self.commit(before);
    }
}

#[cfg(test)]
mod tests {
    use super::{Part::*, *};

    #[test]
    fn trim_constraints_and_preview_follow_source_time() {
        let mut t = Timeline::new(60_000, 12_000);
        t.action(SetIn);
        t.drag(Out, 36_000);
        t.action(Faster);
        t.action(Faster);
        assert_eq!(t.output_duration(), 16_000);
        assert_eq!(t.preview().start, 12_000);
        t.drag(Seek, 25_000);
        assert_eq!(t.preview().start, 25_000);
        t.drag(Out, 0);
        assert_eq!(t.edit.end, 12_100);
        t.drag(In, 99_000);
        assert_eq!(t.edit.start, 12_000);
        let mut short = Timeline::new(56, 0);
        short.drag(In, 23);
        short.drag(Out, -100);
        assert_eq!((short.edit.start, short.edit.end), (0, 56));
    }

    #[test]
    fn editing_undo_and_new_branch() {
        let mut t = Timeline::new(50_000, 1234);
        t.action(Flip);
        t.action(Right);
        assert_eq!(t.edit.turns, 3);
        t.action(Undo);
        assert_eq!(t.edit.turns, 0);
        t.action(Redo);
        t.action(Undo);
        t.action(Crop(2));
        assert!(!t.can_redo());
        let original = t.edit;
        t.drag(Volume, 76);
        t.drag(Volume, 134);
        t.commit(original);
        t.action(Mute);
        t.action(Mute);
        assert_eq!(t.edit.volume, 134);
        for _ in 0..3 { t.action(Undo); }
        assert_eq!(t.edit, original);
        t.action(Reset);
        assert_eq!(t.edit, t.saved);
    }
}
