//! The same two rows are used in windowed and full-screen playback.
mod buttons;

use super::{gdip, paint::inset, playlist::clock, state::*};
use crate::player::text;
use crate::{draw, gui::{RECT, px}, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{Pal, mix, pal};

const HEIGHT: i32 = 96;
const EMPTY: RECT = r(0, 0, 0, 0);

#[derive(Clone, Copy, Default)]
pub(super) struct Bar {
    open: RECT,
    edit: RECT,
    list: RECT,
    prev: RECT,
    back: RECT,
    play: RECT,
    forward: RECT,
    next: RECT,
    mute: RECT,
    percent: RECT,
    fullscreen: RECT,
}

impl Bar {
    pub(super) const EMPTY: Self = Self {
        open: EMPTY, edit: EMPTY, list: EMPTY, prev: EMPTY, back: EMPTY, play: EMPTY,
        forward: EMPTY, next: EMPTY, mute: EMPTY, percent: EMPTY, fullscreen: EMPTY,
    };
}

pub(super) fn height() -> i32 { px(HEIGHT) }

pub(super) fn arrange(g: &mut Geom, width: i32, height: i32) {
    layout(g, width, height, px(96));
}

fn layout(g: &mut Geom, width: i32, height: i32, dpi: i32) {
    let d = |n| n * dpi / 96;
    g.bottom = Bar::EMPTY;
    (g.seek, g.vol, g.speed, g.more) = (EMPTY, EMPTY, EMPTY, EMPTY);
    let top = (height - d(HEIGHT)).max(0);
    g.controls = r(0, top, width, height);
    if width < d(180) || height < d(HEIGHT) { return; }
    let time = d(78).min(width / 4);
    g.seek = r(time, top + d(6), width - time, top + d(34));

    // Keep Play centred on the window even when the two groups differ in width.
    let (pad, size, gap, play, speed) = if width >= d(820) {
        (d(18), d(40), d(8), d(48), d(60))
    } else if width >= d(660) {
        (d(14), d(36), d(4), d(46), d(54))
    } else {
        (d(8), d(32), d(2), d(42), d(48))
    };
    let (cx, cy) = (width / 2, top + d(60));
    let slot = |x, w| r(x, cy - size / 2, x + w, cy + size - size / 2);
    let b = &mut g.bottom;
    b.play = r(cx - play / 2, cy - play / 2, cx + play - play / 2, cy + play - play / 2);
    b.back = slot(b.play.left - gap - size, size);
    b.forward = slot(b.play.right + gap, size);
    let mut edge = b.forward.right;
    if width >= d(520) {
        b.prev = slot(b.back.left - gap - size, size);
        b.next = slot(b.forward.right + gap, size);
        edge = b.next.right;
    }
    let space = width - pad - edge - gap;
    if space < 4 * size + 3 * gap { return; }
    let action = ((space - 2 * size - 3 * gap) / 2).min(d(100));
    let action = if action >= d(82) { action } else { size };
    b.open = slot(pad, action);
    b.edit = slot(b.open.right + gap, action);
    b.list = slot(b.edit.right + gap, size);
    g.more = slot(b.list.right + gap, size);

    // Reserve space for the slider thumb at both ends. Drop its readout before shrinking the slider.
    b.fullscreen = slot(width - pad - size, size);
    let shoulder = d(8);
    let room = space - speed - 2 * size - gap - 2 * shoulder;
    let percent = if width >= d(728) { d(44) } else { 0 };
    let mut right = b.fullscreen.left - gap;
    if room >= d(36) {
        if percent > 0 {
            b.percent = slot(b.fullscreen.left - percent, percent);
        }
        let end = b.fullscreen.left - percent - shoulder;
        let length = (room - percent).min(d(96));
        g.vol = slot(end - length, length);
        right = g.vol.left - shoulder;
    }
    b.mute = slot(right - size, size);
    if b.mute.left - gap - speed >= edge {
        g.speed = slot(b.mute.left - gap - speed, speed);
    }
}

fn targets(g: &Geom) -> [(Part, RECT); 12] {
    let b = &g.bottom;
    [
        (Part::Open, b.open), (Part::Edit, b.edit), (Part::List, b.list), (Part::More, g.more),
        (Part::Prev, b.prev), (Part::Back, b.back), (Part::Play, b.play),
        (Part::Forward, b.forward), (Part::Next, b.next), (Part::Speed, g.speed),
        (Part::Mute, b.mute), (Part::Fullscreen, b.fullscreen),
    ]
}

pub(super) fn hit(g: &Geom, x: i32, y: i32) -> Part {
    if !draw::inside(&g.controls, (x, y)) { return Part::None; }
    for (part, rc) in [(Part::Seek, g.seek), (Part::Volume, g.vol)] {
        // Include the entire end knobs, keeping the unpadded rectangle for the 0..1 conversion.
        if rc.right > rc.left && draw::inside(&inset(rc, -(g.seek.bottom - g.seek.top) / 4, 0), (x, y)) {
            return part;
        }
    }
    targets(g).into_iter().find(|(_, rc)| draw::inside(rc, (x, y))).map_or(Part::None, |(part, _)| part)
}

fn slider(dc: HDC, c: &Pal, rc: RECT, fraction: f32, hot: bool, seek: bool) {
    if rc.right <= rc.left { return; }
    let mid = (rc.top + rc.bottom) / 2;
    let h = px(if hot { 5 } else { 4 });
    let track = r(rc.left, mid - h / 2, rc.right, mid + h - h / 2);
    let x = rc.left + ((rc.right - rc.left) as f32 * fraction.clamp(0.0, 1.0)).round() as i32;
    gdip::round_fill(dc, track, mix(c.line, c.text, 0.16), h);
    gdip::round_fill(dc, RECT { right: x, ..track }, c.accent, h);
    let k = px(if hot { 7 } else if seek { 6 } else { 5 });
    let knob = r(x - k, mid - k, x + k, mid + k);
    gdip::round_fill(dc, inset(knob, -1, -1), c.bg, 2 * k + 2);
    gdip::round_fill(dc, knob, if hot { mix(c.accent, c.text, 0.2) } else { c.accent }, 2 * k);
}

pub(super) fn paint(dc: HDC, g: &Geom, seek_only: bool) {
    if g.controls.bottom <= g.controls.top || g.seek.right <= g.seek.left { return; }
    let c = pal();
    let (hot, pressed, drag) = UI.with_borrow(|u| (u.hot, u.pressed, u.drag));
    let active = |p| hot == p || drag == Some(p) || pressed == Some(p);
    let font = draw::Font::new(theme::ui_face(), 9, 500);
    let center = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    let local = |rc: RECT| r(rc.left, rc.top - g.controls.top, rc.right, rc.bottom - g.controls.top);
    let s = local(g.seek);
    let duration = DUR.get();
    let (pos, fraction) = if drag == Some(Part::Seek) {
        ((duration as f64 * PROG.get() as f64).round() as i64, PROG.get())
    } else if let Some(to) = super::media::seek_target().filter(|_| duration > 0) {
        (to, (to as f64 / duration as f64) as f32)
    } else {
        (POS.get(), PROG.get())
    };
    text::draw(dc, &clock(pos), r(0, s.top, s.left, s.bottom), c.text, &font, center);
    text::draw(dc, &clock(duration), r(s.right, s.top, g.controls.right, s.bottom), c.dim, &font, center);
    slider(dc, c, s, fraction, active(Part::Seek), true);
    if seek_only { return; }
    let vol = volume();
    slider(dc, c, local(g.vol), vol, active(Part::Volume), false);
    let readout = g.bottom.percent;
    let compact = readout.right <= readout.left;
    let show_percent = !compact || drag == Some(Part::Volume);
    if show_percent {
        let rc = if compact { g.bottom.mute } else { readout };
        let colour = if active(Part::Volume) { c.text } else { c.dim };
        text::draw(dc, &format!("{}%", (vol * 100.0).round() as u32), local(rc), colour, &font, center);
    }
    for (part, rc) in targets(g) {
        if rc.right > rc.left && !(part == Part::Mute && compact && show_percent) {
            buttons::paint(dc, c, part, local(rc), hot == part, pressed == Some(part), g.full);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_controls_fit_and_stay_distinct_across_dpi_and_breakpoints() {
        for dpi in [96, 120, 144, 168, 192, 240] {
            for w in [544, 560, 659, 660, 727, 728, 819, 820, 884, 1920] {
                let width = w * dpi / 96;
                let mut g = EMPTY_GEOM;
                layout(&mut g, width, 420 * dpi / 96, dpi);
                let b = &g.bottom;
                assert!((b.play.left + b.play.right - width).abs() <= 1);
                assert_eq!(b.percent.right > b.percent.left, w >= 728);
                let mut previous = 0;
                for (part, rc) in targets(&g) {
                    assert!(rc.left >= previous && rc.right <= width && rc.right > rc.left);
                    assert!(rc.top >= g.seek.bottom && rc.bottom <= g.controls.bottom);
                    assert!(hit(&g, (rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2) == part);
                    previous = rc.right;
                }
                assert!(g.vol.left > b.mute.right && g.vol.right < b.fullscreen.left);
                assert!(g.vol.right - g.vol.left >= 36 * dpi / 96);
                for (part, rc) in [(Part::Seek, g.seek), (Part::Volume, g.vol)] {
                    let y = (rc.top + rc.bottom) / 2;
                    assert!(hit(&g, rc.left, y) == part);
                    assert!(hit(&g, rc.right, y) == part);
                }
                assert!(hit(&g, width / 2, g.controls.top - 1) == Part::None);
            }
        }
    }

    #[test]
    fn full_screen_and_windowed_controls_match_and_disappear_together() {
        let mut g = EMPTY_GEOM;
        layout(&mut g, 960, 540, 96);
        let y = (g.bottom.play.top + g.bottom.play.bottom) / 2;
        assert!(hit(&g, 480, y) == Part::Play);
        g.full = true;
        layout(&mut g, 960, 540, 96);
        assert!(hit(&g, 480, y) == Part::Play);
        g.controls = EMPTY;
        assert!(hit(&g, 480, y) == Part::None);
    }
}
