use super::{Button, Edit};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: i32, pub y: i32, pub w: i32, pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self { Self { x, y, w, h } }
    pub fn right(self) -> i32 { self.x + self.w }
    pub fn bottom(self) -> i32 { self.y + self.h }
    pub fn contains(self, (x, y): Point) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn full(view: Edit) -> Self { Self::new(0, 0, view.w, view.h) }
}

pub(super) type Point = (i32, i32);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle { New, Move, Edge(i32, i32) }

#[derive(Clone, Copy)]
pub(super) struct Sweep {
    pub handle: Handle,
    pub start: Point,
    pub initial: Rect,
}

impl Sweep {
    /// Positions and extents are in photo pixels, including the far (exclusive) edge.
    pub fn update(self, (x, y): Point, full: Rect) -> Rect {
        let (x0, y0) = self.start;
        let r = self.initial;
        match self.handle {
            Handle::Move => Rect::new((r.x + x - x0).clamp(0, full.w - r.w), (r.y + y - y0).clamp(0, full.h - r.h), r.w, r.h),
            Handle::New if x == x0 || y == y0 => r,
            Handle::New => Rect::new(x.min(x0), y.min(y0), (x - x0).abs(), (y - y0).abs()),
            Handle::Edge(sx, sy) => {
                let l = if sx < 0 { x.min(r.right() - 1) } else { r.x };
                let t = if sy < 0 { y.min(r.bottom() - 1) } else { r.y };
                let right = if sx > 0 { x.max(l + 1) } else { r.right() };
                let bottom = if sy > 0 { y.max(t + 1) } else { r.bottom() };
                Rect::new(l, t, right - l, bottom - t)
            }
        }
    }
}

fn scale(v: i32, from: i32, to: i32) -> i32 {
    ((v as i64 * to as i64 + from as i64 / 2) / from as i64) as i32
}

pub(super) struct Layout {
    pub width: i32,
    pub height: i32,
    pub top: i32,
    pub bottom: i32,
    pub image: Rect,
    pub controls: Vec<(Button, Rect)>,
    pub sliders: Vec<Rect>,
    pub dpi: i32,
    full: Rect,
}

impl Layout {
    pub fn new(width: i32, height: i32, dpi: i32, view: Edit, cropping: bool, adjusting: bool) -> Self {
        use Button::*;
        let px = |v| v * dpi / 96;
        let top = px(62);
        let bottom = height - px(if adjusting { 112 } else { 38 });
        let avail_w = (width - px(48)).max(1);
        let avail_h = (bottom - top - px(40)).max(1);
        let z = (avail_w as f64 / view.w as f64).min(avail_h as f64 / view.h as f64).min(8.);
        let w = ((view.w as f64 * z).round() as i32).max(1);
        let h = ((view.h as f64 * z).round() as i32).max(1);
        let image = Rect::new((width - w) / 2, (top + bottom - h) / 2, w, h);

        let mut controls = Vec::new();
        let mut button = |id, x, w| controls.push((id, Rect::new(x, px(12), w, px(38))));
        if cropping {
            button(Cancel, width / 2 - px(146), px(140));
            button(Apply, width / 2 + px(6), px(140));
        } else {
            let saved = if width >= px(750) { px(162) } else { px(42) };
            let close = if width >= px(900) { px(112) } else { px(40) };
            let end = width - saved - close - px(24);
            button(Undo, px(14), px(40));
            button(Redo, px(58), px(40));
            let cell = ((end - px(112)) / 4).min(px(130));
            let x = (width / 2 - 2 * cell).min(end - 2 * px(4) - 4 * cell);
            for (i, id) in [Crop, Rotate, Mirror, Adjust].into_iter().enumerate() {
                button(id, x + i as i32 * cell, cell - px(4));
            }
            button(Cancel, end, close);
            button(Save, width - saved - px(14), saved);
        }
        let mut sliders = Vec::new();
        if adjusting {
            let slot = ((width - px(12)) / 3).min(px(312));
            for i in 0..3 {
                let x = (width - slot * 3) / 2 + slot * i + px(18);
                sliders.push(Rect::new(x, bottom + px(39), slot - px(36), px(24)));
            }
        }
        Self { width, height, top, bottom, image, controls, sliders, dpi, full: Rect::full(view) }
    }

    pub fn px(&self, n: i32) -> i32 { n * self.dpi / 96 }

    pub fn photo_point(&self, (x, y): Point) -> Point {
        let r = self.image;
        (scale((x - r.x).clamp(0, r.w), r.w, self.full.w), scale((y - r.y).clamp(0, r.h), r.h, self.full.h))
    }

    pub fn selection(&self, r: Rect) -> Rect {
        let img = self.image;
        let x = |i| scale(i, self.full.w, img.w);
        let y = |i| scale(i, self.full.h, img.h);
        Rect::new(img.x + x(r.x), img.y + y(r.y), (x(r.right()) - x(r.x)).max(1), (y(r.bottom()) - y(r.y)).max(1))
    }

    pub fn handle(&self, crop: Rect, p: Point) -> Option<Handle> {
        let r = self.selection(crop);
        let near = self.px(8);
        let side = |x: i32, l: i32, r: i32| {
            if (x - l).abs() <= near && x <= (l + r) / 2 { -1 }
            else if (x - r).abs() <= near { 1 }
            else { 0 }
        };
        if Rect::new(r.x - near, r.y - near, r.w + 2 * near, r.h + 2 * near).contains(p) {
            let (sx, sy) = (side(p.0, r.x, r.right()), side(p.1, r.y, r.bottom()));
            if sx != 0 || sy != 0 { return Some(Handle::Edge(sx, sy)); }
            if crop != self.full { return Some(Handle::Move); }
        }
        self.image.contains(p).then_some(Handle::New)
    }

    pub fn button(&self, p: Point) -> Option<Button> {
        self.controls.iter().find(|(_, r)| r.contains(p)).map(|&(b, _)| b)
    }

    pub fn slider(&self, p: Point) -> Option<usize> { self.sliders.iter().position(|r| r.contains(p)) }

    pub fn level(&self, i: usize, x: i32) -> i32 {
        let r = self.sliders[i];
        scale((x - r.x).clamp(0, r.w), r.w, 200) - 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Image;

    #[test]
    fn crop_coordinates_stay_in_bounds_on_large_and_tiny_pictures() {
        for (w, h) in [(1, 1), (1000, 500), (230000000, 1), (64, 900)] {
            let view = Edit::new(&Image { w, h, bgra: vec![] }, 0);
            let l = Layout::new(920, 600, 120, view, true, false);
            assert_eq!(l.selection(Rect::full(view)), l.image);
            assert_eq!(l.photo_point((-1, -1)), (0, 0));
            assert_eq!(l.photo_point((999, 999)), (w, h));
        }
    }

    #[test]
    fn drag_in_reverse_move_and_shrink_to_one_pixel() {
        let full = Rect::new(0, 0, 20, 30);
        let mut s = Sweep { initial: full, start: (17, 23), handle: Handle::New };
        s.initial = s.update((2, 3), full);
        assert_eq!(s.initial, Rect::new(2, 3, 15, 20));
        s.handle = Handle::Move;
        assert_eq!(s.update((20, 30), full), Rect::new(5, 10, 15, 20));
        s.handle = Handle::Edge(-1, -1);
        assert_eq!(s.update((20, 30), full), Rect::new(16, 22, 1, 1));
    }

    #[test]
    fn toolbar_and_sliders_do_not_overlap_at_minimum_size_or_high_dpi() {
        let view = Edit::new(&Image { w: 300, h: 200, bgra: vec![] }, 0);
        for dpi in [96, 120, 144, 192] {
            for width in [440, 640, 750, 900, 1280] {
                let l = Layout::new(width * dpi / 96, 520, dpi, view, false, true);
                for pair in l.controls.windows(2) {
                    assert!(pair[0].1.right() <= pair[1].1.x);
                }
                assert_eq!(l.level(0, 0), -100);
                assert_eq!(l.level(2, l.width), 100);
            }
        }
    }
}
