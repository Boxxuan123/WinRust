//! One immutable decoded image. Each edit stores a window into its pixels and colour settings.
//! Undoing, redoing or rotating never copies a full-resolution photo.
use crate::codec::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    pub w: i32,
    pub h: i32,
    // Source pixel indices for the top-left corner, one step to the right and one step down.
    origin: i32,
    dx: i32,
    dy: i32,
    pub levels: [i32; 3],
}

impl Edit {
    pub fn new(source: &Image, turns: u8) -> Self {
        let mut view = Self { w: source.w, h: source.h, origin: 0, dx: 1, dy: source.w, levels: [0; 3] };
        for _ in 0..turns {
            view = view.rotate();
        }
        view
    }

    pub fn rotate(self) -> Self {
        Self { w: self.h, h: self.w, origin: self.index(0, self.h - 1), dx: -self.dy, dy: self.dx, ..self }
    }

    pub fn mirror(self) -> Self {
        Self { origin: self.index(self.w - 1, 0), dx: -self.dx, ..self }
    }

    pub fn crop(self, x: i32, y: i32, w: i32, h: i32) -> Self {
        assert!(x >= 0 && y >= 0 && w > 0 && h > 0 && x + w <= self.w && y + h <= self.h);
        Self { w, h, origin: self.index(x, y), ..self }
    }

    // The decoder caps w*h at 250 million, so every source index fits in i32.
    fn index(self, x: i32, y: i32) -> i32 {
        self.origin + self.dy * y + self.dx * x
    }

    fn sample(self, source: &Image, x: i32, y: i32) -> &[u8] {
        let i = self.index(x, y) as usize * 4;
        &source.bgra[i..i + 4]
    }

    /// Write the copy at the exact crop resolution independently of the display zoom.
    pub fn render(self, source: &Image) -> Result<Image, String> {
        let mut bgra = Vec::new();
        bgra.try_reserve_exact((self.w * self.h) as usize * 4)
            .map_err(|_| std::io::Error::from_raw_os_error(14).to_string())?;
        for y in 0..self.h {
            for x in 0..self.w {
                let p = self.sample(source, x, y);
                let mut pixel = [p[0], p[1], p[2], p[3]];
                adjust(&mut pixel, self.levels);
                bgra.extend_from_slice(&pixel);
            }
        }
        Ok(Image { w: self.w, h: self.h, bgra })
    }
}

fn adjust(px: &mut [u8], [brightness, contrast, saturation]: [i32; 3]) {
    if (brightness, contrast, saturation) == (0, 0, 0) {
        return;
    }
    let grey = (19 * px[0] as i32 + 183 * px[1] as i32 + 54 * px[2] as i32 + 128) >> 8;
    for channel in &mut px[..3] {
        let value = *channel as i32;
        let color = value + (value - grey) * saturation / 100;
        let value = 128 + (color - 128) * (100 + contrast) / 100 + brightness * 255 / 100;
        *channel = value.clamp(0, 255) as u8;
    }
}

pub struct History {
    steps: Vec<Edit>,
    cursor: usize,
}

impl History {
    pub fn new(initial: Edit) -> Self {
        Self { steps: vec![initial], cursor: 0 }
    }

    pub fn current(&self) -> Edit { self.steps[self.cursor] }
    pub fn changed(&self) -> bool { self.current() != self.steps[0] }
    pub fn can_undo(&self) -> bool { self.cursor > 0 }
    pub fn can_redo(&self) -> bool { self.cursor + 1 < self.steps.len() }

    pub fn commit(&mut self, next: Edit) {
        if next != self.current() {
            self.steps.truncate(self.cursor + 1);
            self.steps.push(next);
            self.cursor += 1;
        }
    }

    pub fn undo(&mut self) { self.cursor = self.cursor.saturating_sub(1); }
    pub fn redo(&mut self) { if self.can_redo() { self.cursor += 1; } }
}

/// Cache the downsampled photo separately so dragging a slider never re-reads a giant source.
#[derive(Default)]
pub struct Preview {
    key: Option<(Edit, i32, i32)>,
    base: Vec<u8>,
    levels: Option<[i32; 3]>,
    pixels: Vec<u8>,
}

impl Preview {
    pub fn pixels(&mut self, source: &Image, view: Edit, w: i32, h: i32) -> &[u8] {
        let key = (Edit { levels: [0; 3], ..view }, w, h);
        if self.key != Some(key) {
            self.key = Some(key);
            self.levels = None;
            self.base.clear();
            let cells = |src: i32, dst: i32| ((src - 1) / dst + 1).min(4);
            let (nx, ny) = (cells(view.w, w), cells(view.h, h));
            // Centre the samples in each subcell. Weight by alpha to keep transparent edges clean.
            let pos = |i: i32, len: i32, count: i32| ((2 * i as i64 + 1) * len as i64 / (2 * count as i64)) as i32;
            let xs: Vec<_> = (0..w * nx).map(|i| pos(i, view.w, w * nx)).collect();
            for y in 0..h {
                let mut rows = [0; 4];
                for j in 0..ny { rows[j as usize] = pos(y * ny + j, view.h, h * ny); }
                for col in xs.chunks_exact(nx as usize) {
                    let mut sum = [0u32; 4];
                    for &sy in &rows[..ny as usize] {
                        for &sx in col {
                            let p = view.sample(source, sx, sy);
                            let alpha = p[3] as u32;
                            for c in 0..3 { sum[c] += p[c] as u32 * alpha; }
                            sum[3] += alpha;
                        }
                    }
                    for c in 0..3 { self.base.push((sum[c] / sum[3].max(1)) as u8); }
                    self.base.push((sum[3] / (nx * ny) as u32) as u8);
                }
            }
        }
        if self.levels != Some(view.levels) {
            self.levels = Some(view.levels);
            self.pixels.clone_from(&self.base);
            for (i, pixel) in self.pixels.chunks_exact_mut(4).enumerate() {
                adjust(pixel, view.levels);
                let a = u32::from(pixel[3]);
                if a < 255 {
                    let bg = if ((i % w as usize) / 10 + i / w as usize / 10) & 1 == 0 { 92 } else { 114 };
                    for v in &mut pixel[..3] {
                        *v = ((*v as u32 * a + bg * (255 - a)) / 255) as u8;
                    }
                    pixel[3] = 255;
                }
            }
        }
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> Image {
        Image { w: 3, h: 2, bgra: (1..=6).flat_map(|i| [i, 12, 23, i * 40]).collect() }
    }

    #[test]
    fn crop_after_viewer_rotation_and_mirror_uses_original_pixels() {
        let s = source();
        let e = Edit::new(&s, 1);
        assert_eq!(e.rotate().rotate().rotate().render(&s).unwrap(), s);
        assert_eq!(e.mirror().mirror(), e);
        let crop = e.mirror().crop(0, 1, 2, 2).render(&s).unwrap();
        assert_eq!(crop.bgra, [2, 12, 23, 80, 5, 12, 23, 200, 3, 12, 23, 120, 6, 12, 23, 240]);
        assert_eq!(e.crop(1, 2, 1, 1).rotate().render(&s).unwrap().bgra, [3, 12, 23, 120]);
    }

    #[test]
    fn history_branches_at_last_real_change() {
        let first = Edit::new(&source(), 3);
        let mut h = History::new(first);
        h.commit(first.rotate());
        h.undo();
        h.commit(first);
        assert!(h.can_redo() && !h.changed());
        h.redo();
        assert_eq!(h.current(), first.rotate());
        h.undo();
        h.commit(first.mirror());
        assert!(!h.can_redo() && h.changed());
    }

    #[test]
    fn preview_checkerboard_never_reaches_export_and_sliders_are_reversible() {
        let s = source();
        let mut view = Edit::new(&s, 0);
        let mut preview = Preview::default();
        let initial = preview.pixels(&s, view, 2, 1).to_vec();
        view.levels = [100, 0, -100];
        assert_ne!(initial, preview.pixels(&s, view, 2, 1));
        assert_eq!(&view.render(&s).unwrap().bgra[..4], &[255, 255, 255, 40]);
        view.levels = [0; 3];
        assert_eq!(initial, preview.pixels(&s, view, 2, 1));
        assert_eq!(view.render(&s).unwrap(), s);
    }
}
