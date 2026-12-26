use super::*;

// Dim only the discarded part of each source thumbnail. No re-decode when a trim handle moves.
fn shade(dc: HDC, area: RECT) {
    if area.right <= area.left { return; }
    unsafe {
        let mem = CreateCompatibleDC(dc);
        let pixel = CreateCompatibleBitmap(dc, 1, 1);
        let old = SelectObject(mem, pixel);
        SetPixel(mem, 0, 0, 0);
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 174, ..Default::default() };
        AlphaBlend(dc, area.left, area.top, area.right-area.left, area.bottom-area.top, mem, 0, 0, 1, 1, blend);
        SelectObject(mem, old);
        DeleteObject(pixel);
        DeleteDC(mem);
    }
}

pub(super) fn paint(dc: HDC, a: &App) {
    let l = &a.layout;
    let c = pal();
    let t = &a.tl;
    let e = t.edit;
    let s = l.strip;
    let row = l.rect(Preview);
    let time = r(row.right + px(12), row.top, l.rect(SetIn).left - px(4), row.bottom);
    label(dc, time, &format!("{}  /  {}", clock(t.cursor), clock(t.duration)), c.text, 10, 500, DT_LEFT);
    let result = r(l.rect(SetOut).right + px(6), row.top, s.right + px(10), row.bottom);
    label(dc, result, &format!("{}   {}", strings::duration(), clock(t.output_duration())), c.text, 10, 500, DT_RIGHT);

    draw::fill(dc, &s, c.hover);
    for (i, pic) in a.thumbs.iter().enumerate() {
        if let Some(pic) = pic {
            let edge = |n: usize| s.left + (s.right - s.left) * n as i32 / a.thumbs.len() as i32;
            image(dc, pic, r(edge(i), s.top, edge(i+1), s.bottom), false);
        }
    }
    let x = |ms| l.x(ms, t.duration);
    let (left, right, y) = (x(e.start), x(e.end), (s.top+s.bottom)/2);
    shade(dc, RECT { right: left, ..s });
    shade(dc, RECT { left: right, ..s });
    let line = px(3);
    for y in [s.top-line, s.bottom] {
        draw::fill(dc, &r(left-line, y, right+line, y+line), c.accent);
    }
    for (edge, sign, part) in [(left, -1, In), (right, 1, Out)] {
        let mid = edge + sign * px(6);
        let bar = r(mid - px(8), s.top - line, mid + px(8), s.bottom + line);
        let hot = a.hover == Some(part) || a.pressed.is_some_and(|v| v.0 == part);
        gdip::round_fill(dc, bar, if hot { mix(c.accent, c.text, 0.3) } else { c.accent }, px(8));
        gdip::round_fill(dc, r(mid - px(1), y-px(8), mid+px(1), y+px(8)), draw::on(c.accent), px(2));
    }
    let playhead = x(t.cursor);
    let rect = r(playhead - px(1), s.top - px(5), playhead + px(1), s.bottom + px(5));
    draw::fill(dc, &inset(rect, -1, -1), 0x101010);
    draw::fill(dc, &rect, 0xffffff);
    gdip::round_fill(dc, r(playhead - px(5), rect.top - px(2), playhead + px(5), rect.top + px(5)), 0xffffff, px(4));

    let text = r(px(19), s.bottom + px(7), l.width - px(19), l.height - px(1));
    label(dc, text, &clock(e.start), c.dim, 9, 500, DT_LEFT);
    label(dc, text, &clock(e.end), c.dim, 9, 500, DT_RIGHT);
    let hint = match a.hover {
        Some(Undo) => shared::undo(),
        Some(Redo) => shared::redo(),
        Some(Left) => shared::left(),
        Some(Right) => shared::rotate(),
        Some(Flip) => shared::mirror(),
        Some(Preview) => strings::preview(),
        _ => strings::trim(),
    };
    let status = if a.saving.is_some() { shared::saving() } else if !a.note.is_empty() { &a.note } else { hint };
    label(dc, inset(text, px(100), 0), status, if a.note.is_empty() { c.dim } else { c.text }, 9, 500, DT_CENTER);
}
