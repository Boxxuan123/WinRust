use super::super::{gdip as g, icons::*, paint::{inset, label}, state::*};
use crate::player::text;
use crate::{draw, gui::{RECT, px}, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{style::{Pal, mix}, t};

const CENTER: u32 = DT_CENTER | DT_VCENTER | DT_SINGLELINE;

pub(super) fn paint(dc: HDC, c: &Pal, part: Part, rc: RECT, hot: bool, pressed: bool, full: bool) {
    let (cx, cy) = ((rc.left + rc.right) as f32 * 0.5, (rc.top + rc.bottom) as f32 * 0.5);
    if part == Part::Play {
        let ink = draw::on(c.accent);
        let back = mix(c.accent, ink, if pressed { 0.24 } else if hot { 0.13 } else { 0.0 });
        g::round_fill(dc, rc, back, rc.bottom - rc.top);
        play_pause_icon(dc, cx, cy, PLAYING.get(), ink);
        return;
    }
    let selected = part == Part::List && LIST_SHOWN.get();
    let wide_open = matches!(part, Part::Open | Part::Edit) && rc.right - rc.left > px(80);
    let pill = part == Part::Speed || wide_open;
    let colour = if selected { c.accent } else if hot || pressed { c.text } else { mix(c.text, c.dim, 0.14) };
    let fill = if pressed {
        Some(c.active)
    } else if selected {
        Some(mix(c.bg, c.accent, if hot { 0.23 } else { 0.14 }))
    } else if hot {
        Some(c.hover)
    } else if pill {
        Some(mix(c.bg, c.text, 0.065))
    } else {
        None
    };
    if let Some(bg) = fill {
        let area = if pill { inset(rc, 0, (rc.bottom - rc.top - px(30)) / 2) } else { rc };
        g::round_fill(dc, area, bg, if pill { px(30) } else { px(16) });
    }
    match part {
        Part::Open | Part::Edit if wide_open => action(dc, rc, colour, part),
        Part::Open => folder_icon(dc, rc, colour),
        Part::Edit => pencil(dc, rc, colour),
        Part::List => playlist(dc, cx, cy, colour),
        Part::More => {
            for x in [-6, 0, 6] {
                g::circle(dc, cx + px(x) as f32, cy, px(4) as f32, colour);
            }
        }
        Part::Prev => prev_next_icon(dc, cx, cy, -1.0, colour),
        Part::Back => skip(dc, cx, cy, -1.0, colour),
        Part::Forward => skip(dc, cx, cy, 1.0, colour),
        Part::Next => prev_next_icon(dc, cx, cy, 1.0, colour),
        Part::Speed => speed(dc, rc, colour),
        Part::Mute => speaker_icon(dc, rc, colour, volume()),
        Part::Fullscreen => fullscreen(dc, cx, cy, colour, full),
        _ => {}
    }
}

fn pencil(dc: HDC, rc: RECT, colour: u32) {
    let cx = (rc.left + rc.right) as f32 * 0.5;
    let cy = (rc.top + rc.bottom) as f32 * 0.5;
    let p = |x: f32, y: f32| (cx + x * px(8) as f32 / 8.0, cy + y * px(8) as f32 / 8.0);
    g::poly(dc, &[p(-8.,8.), p(-7.,3.), p(2.,-6.), p(6.,-2.), p(-3.,7.)], colour, 0.0);
    g::poly(dc, &[p(3.,-7.), p(4.5,-8.5), p(8.5,-4.5), p(7.,-3.)], colour, 0.0);
}

fn action(dc: HDC, rc: RECT, colour: u32, part: Part) {
    let title = if part == Part::Edit { super::super::editor::label() } else { t!(
        "Открыть", "Open", ja: "開く", pt: "Abrir", zh: "打开", cs: "Otevřít", es: "Abrir",
        de: "Öffnen", fr: "Ouvrir", tr: "Aç", tw: "開啟", ko: "열기", uk: "Відкрити"
    ) };
    let font = draw::Font::new(theme::ui_face(), 9, 500);
    let w = text::measure(dc, title, 0, &font, DT_SINGLELINE).0.min(rc.right - rc.left - px(38));
    let left = (rc.left + rc.right - w - px(24)) / 2;
    let icon = if part == Part::Edit { pencil } else { folder_icon };
    icon(dc, r(left, rc.top, left + px(16), rc.bottom), colour);
    let text = r(left + px(24), rc.top, rc.right - px(4), rc.bottom);
    text::draw(dc, title, text, colour, &font, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
}

fn speed(dc: HDC, rc: RECT, colour: u32) {
    let text = format!("{}×", RATE.get());
    if rc.right - rc.left < px(60) {
        label(dc, &text, rc, colour, 9, 600, CENTER);
        return;
    }
    let (x, y) = ((rc.right - px(11)) as f32, (rc.top + rc.bottom) as f32 / 2.0);
    let s = px(3) as f32;
    for side in [-1.0, 1.0] {
        g::line(dc, x + s * side, y - s * 0.4, x, y + s * 0.55, colour, s * 0.5);
    }
    label(dc, &text, RECT { right: rc.right - px(12), ..rc }, colour, 9, 600, CENTER);
}

/// Mirror the ring and arrowhead but keep the number upright.
fn skip(dc: HDC, cx: f32, cy: f32, dir: f32, colour: u32) {
    let u = px(10) as f32 * 0.1;
    let y = cy + 1.5 * u;
    let start = if dir > 0.0 { -42.0 } else { 222.0 };
    g::arc(dc, cx, y, 10.5 * u, colour, 1.8 * u, start, 312.0 * dir);
    let top = y - 10.5 * u;
    let tail = cx - 1.4 * u * dir;
    g::poly(dc, &[(tail, top - 3.8 * u), (cx + dir * 4.0 * u, top), (tail, top + 3.8 * u)], colour, 0.0);
    let (x, y) = (cx.round() as i32, y.round() as i32);
    let bounds = r(x - px(9), y - px(8), x + px(9), y + px(8));
    label(dc, "15", bounds, colour, 8, 700, CENTER);
}

fn playlist(dc: HDC, cx: f32, cy: f32, colour: u32) {
    let u = px(10) as f32 * 0.1;
    for (offset, length) in [(-5.5, 8.0), (0.0, 0.5), (5.5, 0.5)] {
        let y = cy + offset * u;
        g::line(dc, cx - 8.0 * u, y, cx + length * u, y, colour, 2.0 * u);
    }
    g::poly(dc, &[(cx + 4.0 * u, cy - u), (cx + 4.0 * u, cy + 7.0 * u), (cx + 10.0 * u, cy + 3.0 * u)], colour, 0.0);
}

fn fullscreen(dc: HDC, cx: f32, cy: f32, colour: u32, full: bool) {
    let u = px(10) as f32 * 0.1;
    let (corner, end) = if full { (3.5 * u, 8.5 * u) } else { (8.5 * u, 3.5 * u) };
    for dx in [-1.0, 1.0] {
        for dy in [-1.0, 1.0] {
            let (x, y) = (cx + dx * corner, cy + dy * corner);
            g::line(dc, x, y, cx + dx * end, y, colour, 1.9 * u);
            g::line(dc, x, y, x, cy + dy * end, colour, 1.9 * u);
        }
    }
}
