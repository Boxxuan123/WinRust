use crate::{draw::inside, gui::{RECT, px}, state::{Part::{self, *}, Timeline, r}};

pub struct Layout {
    pub width: i32,
    pub height: i32,
    pub stage: RECT,
    pub tools: RECT,
    pub strip: RECT,
    pub buttons: Vec<(Part, RECT)>,
}

impl Layout {
    pub fn new(w: i32, h: i32) -> Self {
        let pad = px(20);
        let top = px(58);
        let bottom = h - px(154);
        let panel = px(280).min(w / 3);
        let side = w - panel;
        let tools = r(side + pad, top, w - pad, bottom);
        let strip = r(pad + px(10), h - px(90), w - pad - px(10), h - px(38));
        let mut buttons = vec![];
        let mut add = |part, x, y, width, height| buttons.push((part, r(x, y, x + width, y + height)));
        for (i, p) in [Undo, Redo, Reset].into_iter().enumerate() {
            let x = pad + i as i32 * px(44);
            add(p, x, px(11), if p == Reset { px(86) } else { px(36) }, px(36));
        }
        add(Save, w - pad - px(138), px(11), px(138), px(36));
        add(Snapshot, w - pad - px(272), px(11), px(124), px(36));

        let left = tools.left;
        let tw = tools.right - left;
        let gap = px(6);
        let mut row = |parts: &[Part], y: i32| {
            let count = parts.len() as i32;
            for (i, p) in parts.iter().enumerate() {
                let x = i as i32 * (tw + gap) / count;
                let right = (i as i32 + 1) * (tw + gap) / count - gap;
                add(*p, left + x, top + px(y), right - x, px(34));
            }
        };
        row(&[Left, Right, Flip], 43);
        row(&[Crop(0), Crop(1), Crop(2), Crop(3)], 119);
        row(&[Slower, Normal, Faster], 201);
        add(Mute, left, top + px(279), px(34), px(34));
        add(Volume, left + px(46), top + px(279), tw - px(54), px(34));

        let y = bottom + px(12);
        add(Preview, pad, y, px(40), px(40));
        for (i, part) in [SetIn, SetOut].into_iter().enumerate() {
            add(part, w / 2 - px(120) + i as i32 * px(124), y + px(3), px(116), px(34));
        }
        Self { width: w, height: h, stage: r(0, top, side, bottom), tools, strip, buttons }
    }

    pub fn rect(&self, part: Part) -> RECT {
        self.buttons.iter().find(|v| v.0 == part).map(|v| v.1).unwrap_or_default()
    }

    pub fn x(&self, time: i64, duration: i64) -> i32 {
        self.strip.left + ((self.strip.right - self.strip.left) as f64 * (time as f64 / duration as f64)).round() as i32
    }

    pub fn value(&self, part: Part, x: i32, duration: i64) -> i64 {
        let (area, max) = if part == Volume { (self.rect(Volume), 200) } else { (self.strip, duration) };
        (max as f64 * ((x - area.left) as f64 / (area.right - area.left).max(1) as f64).clamp(0., 1.)).round() as i64
    }

    pub fn hit(&self, tl: &Timeline, x: i32, y: i32) -> Option<Part> {
        let s = self.strip;
        if y >= s.top - px(6) && y < s.bottom + px(6) && (s.left - px(16)..=s.right + px(16)).contains(&x) {
            let start = self.x(tl.edit.start, tl.duration);
            let end = self.x(tl.edit.end, tl.duration);
            let left = (start - px(15)..=start + px(5)).contains(&x);
            let right = (end - px(5)..=end + px(15)).contains(&x);
            if left && (!right || x < (start + end) / 2) { return Some(In); }
            if right { return Some(Out); }
            return Some(Seek);
        }
        self.buttons.iter().find(|b| inside(&b.1, (x, y))).map(|b| b.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_handles_remain_reachable_for_tiny_selections() {
        let l = Layout::new(px(770), px(558));
        let mut tl = Timeline::new(18_000_000, 0);
        tl.drag(Out, 100);
        let x = l.strip.left;
        let y = l.strip.top + 2;
        assert_eq!(l.hit(&tl, x - 5, y), Some(In));
        assert_eq!(l.hit(&tl, x + 5, y), Some(Out));
        assert_eq!(l.value(Seek, l.strip.right + 80, tl.duration), tl.duration);
        for &(part, a) in &l.buttons {
            assert_eq!(l.hit(&tl, (a.left+a.right)/2, (a.top+a.bottom)/2), Some(part));
        }
    }
}
