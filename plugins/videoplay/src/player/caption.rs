//! The three full-screen window buttons share the same hit boxes and drawing bounds.
use super::{gdip, paint::inset, state::*};
use crate::{draw, gui::{RECT, px}};
use windows_sys::Win32::Graphics::Gdi::HDC;
use winrust_common::style::{mix, pal};

pub(super) fn bounds(width: i32, height: i32) -> RECT {
    r((width - px(138)).max(0), 0, width, px(36).min(height))
}

fn buttons(area: RECT) -> [(Part, RECT); 3] {
    let third = (area.right - area.left) / 3;
    let (a, b) = (area.left + third, area.right - third);
    [
        (Part::Minimize, RECT { right: a, ..area }),
        (Part::Restore, RECT { left: a, right: b, ..area }),
        (Part::Close, RECT { left: b, ..area }),
    ]
}

pub(super) fn hit(area: RECT, point: (i32, i32)) -> Option<Part> {
    if !draw::inside(&area, point) { return None; }
    buttons(area).into_iter().find(|(_, rc)| draw::inside(rc, point)).map(|(part, _)| part)
}

pub(super) fn paint(dc: HDC, area: RECT) {
    let c = pal();
    let (hot, pressed) = UI.with_borrow(|u| (u.hot, u.pressed));
    let stroke = px(1).max(1);
    let radius = px(6);
    for (part, rc) in buttons(area) {
        let down = pressed == Some(part);
        let over = hot == part;
        let (bg, ink) = if over && part == Part::Close {
            (if down { 0x2112bd } else { 0x2311e8 }, 0xffffff)
        } else if over {
            (mix(c.bg, c.text, if down { 0.22 } else { 0.13 }), c.text)
        } else {
            (c.bg, c.text)
        };
        draw::fill(dc, &rc, bg);
        let (x, y) = ((rc.left + rc.right) / 2, (rc.top + rc.bottom) / 2);
        let (l, t, rgt, b) = (x - radius, y - radius, x + radius, y + radius);
        match part {
            Part::Minimize => draw::fill(dc, &r(l, y, rgt, y + stroke), ink),
            Part::Restore => {
                let gap = px(3);
                for rect in [r(l + gap, t, rgt, b - gap), r(l, t + gap, rgt - gap, b)] {
                    draw::fill(dc, &rect, ink);
                    draw::fill(dc, &inset(rect, stroke, stroke), bg);
                }
            }
            Part::Close => {
                for (from, to) in [(t, b), (b, t)] {
                    gdip::line(dc, l as f32, from as f32, rgt as f32, to as f32, ink, radius as f32 / 5.);
                }
            }
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_reach_the_screen_edges_and_leave_no_dead_pixels() {
        for width in [138, 172, 207, 241, 276] {
            let area = r(1920 - width, 0, 1920, 36);
            for (part, rc) in buttons(area) {
                assert_eq!(hit(area, (rc.left, 0)), Some(part));
                assert_eq!(hit(area, (rc.right - 1, 35)), Some(part));
            }
            assert_eq!(hit(area, (1919, 0)), Some(Part::Close));
            assert_eq!(hit(area, (area.left - 1, 0)), None);
            assert_eq!(hit(area, (1919, 36)), None);
        }
        assert_eq!(hit(EMPTY_GEOM.caption, (0, 0)), None);
    }
}
