//! Owner-drawn editor controls. Decoded frames and thumbnails are top-down BGRA.
use super::*;
use state::{Part::*, clock, r};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::style::{mix, pal, ui_face};

mod timeline;

pub fn inset(a: RECT, x: i32, y: i32) -> RECT {
    r(a.left + x, a.top + y, a.right - x, a.bottom - y)
}

fn label(dc: HDC, area: RECT, s: &str, colour: u32, pt: i32, weight: i32, align: u32) {
    let font = draw::Font::new(ui_face(), pt, weight);
    text::draw(dc, s, area, colour, &font, DT_END_ELLIPSIS | DT_SINGLELINE | DT_VCENTER | align);
}

fn icon(dc: HDC, area: RECT, glyph: &str, colour: u32, pt: i32) {
    let font = draw::Font::new("Segoe MDL2 Assets", pt, 400);
    text::draw(dc, glyph, area, colour, &font, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
}

fn image(dc: HDC, frame: &Frame, dest: RECT, fit: bool) {
    let (width, height) = (frame.width as i32, frame.height as i32);
    let (mut dw, mut dh) = (dest.right - dest.left, dest.bottom - dest.top);
    if fit {
        let factor = (dw as f64 / width as f64).min(dh as f64 / height as f64);
        dw = (width as f64 * factor).round() as i32;
        dh = (height as f64 * factor).round() as i32;
    }
    let (x, y) = ((dest.left + dest.right - dw) / 2, (dest.top + dest.bottom - dh) / 2);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height,
            biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..Default::default()
        }, ..Default::default()
    };
    unsafe {
        SetStretchBltMode(dc, if fit { HALFTONE } else { COLORONCOLOR });
        StretchDIBits(dc, x, y, dw, dh, 0, 0, width, height, frame.data.as_ptr().cast(), &info, DIB_RGB_COLORS, SRCCOPY);
    }
}

fn toolbar(dc: HDC, a: &App) {
    let g = &a.layout;
    let c = pal();
    let name = a.file.file_name().unwrap_or_default().to_string_lossy();
    let top = r(g.rect(Reset).right + px(20), 0, g.rect(Snapshot).left - px(14), g.stage.top);
    label(dc, top, &name, c.text, 10, 600, DT_CENTER);
    draw::fill(dc, &g.stage, 0);
    if let Some(frame) = &a.frame {
        image(dc, frame, g.stage, true);
    } else {
        label(dc, g.stage, strings::loading(), 0xaaaaaa, 11, 400, DT_CENTER);
    }
    let tools = g.tools;
    let field = |y: i32| r(tools.left, tools.top + px(y), tools.right, tools.top + px(y + 24));
    label(dc, field(12), strings::view(), c.text, 10, 600, DT_LEFT);
    let (width, height) = a.info.frame_size(a.tl.edit);
    label(dc, field(12), &format!("{width} × {height}"), c.dim, 9, 400, DT_RIGHT);
    label(dc, field(90), shared::crop(), c.text, 10, 600, DT_LEFT);
    label(dc, field(172), strings::speed(), c.text, 10, 600, DT_LEFT);
    label(dc, field(250), strings::volume(), c.text, 10, 600, DT_LEFT);
    let volume = if a.info.audio { format!("{}%", a.tl.edit.volume) } else { strings::silent().into() };
    label(dc, field(250), &volume, c.dim, 9, 400, DT_RIGHT);
    let vol = g.rect(Volume);
    let y = (vol.bottom + vol.top) / 2;
    let x = vol.left + (vol.right - vol.left) * a.tl.edit.volume as i32 / 200;
    let track = r(vol.left, y - px(2), vol.right, y + px(2));
    gdip::round_fill(dc, track, c.active, px(4));
    if a.info.audio {
        gdip::round_fill(dc, RECT { right: x, ..track }, c.accent, px(4));
        gdip::circle(dc, x as f32, y as f32, px(12) as f32, c.text);
    }
    if tools.bottom - tools.top > px(362) {
        label(dc, r(tools.left, tools.bottom - px(42), tools.right, tools.bottom - px(14)),
            strings::preview(), c.dim, 9, 400, DT_LEFT);
    }
}

fn button(dc: HDC, a: &App, p: Part, rc: RECT) {
    if p == Volume { return; }
    let c = pal();
    let e = a.tl.edit;
    let enabled = a.enabled(p);
    let hot = a.hover == Some(p) && enabled;
    let pressed = a.pressed.is_some_and(|(button, _)| button == p);
    let selected = p == Crop(e.crop) || (p == Flip && e.flip) || (p == Mute && e.volume == 0);
    let primary = p == Save || p == Preview;
    let surface = mix(c.bg, c.text, 0.06);
    let (base, ink) = if primary {
        (c.accent, draw::on(c.accent))
    } else if selected {
        (mix(c.bg, c.accent, 0.22), mix(c.accent, c.text, 0.25))
    } else if !enabled {
        (surface, mix(c.dim, c.bg, 0.5))
    } else {
        (surface, c.text)
    };
    let fill = if pressed { mix(base, ink, 0.2) } else if hot { mix(base, ink, 0.10) } else { base };
    gdip::round_fill(dc, rc, fill, if p == Preview { px(40) } else { px(13) });
    let glyph = match p {
        Undo => "\u{e7a7}", Redo => "\u{e7a6}",
        Flip => "\u{e8ab}", Mute if e.volume == 0 => "\u{e74f}", Mute => "\u{e767}",
        Preview if a.playing => "\u{e769}", Preview => "\u{e768}", _ => "",
    };
    if matches!(p, Left | Right) {
        rotate(dc, rc, ink, p == Right);
    } else if !glyph.is_empty() {
        icon(dc, rc, glyph, ink, 12);
    } else {
        let s = match p {
            Reset => strings::reset().into(),
            Snapshot => strings::snapshot().into(),
            Save if a.saving.is_some() => format!("{}   {}%", shared::cancel(), a.saving.unwrap_or(0)),
            Save => format!("{}   MP4", shared::save()),
            Crop(n) => [strings::original(), "1:1", "16:9", "9:16"][n as usize].into(),
            Normal => format!("{}×", e.speed),
            Slower => "−".into(), Faster => "+".into(),
            SetIn => format!("{}   I", strings::set_in()),
            SetOut => format!("{}   O", strings::set_out()),
            _ => return,
        };
        let pt = if matches!(p, Slower | Faster) { 14 } else { 9 };
        label(dc, inset(rc, px(3), 0), &s, ink, pt, if primary || selected { 600 } else { 500 }, DT_CENTER);
    }
}

fn rotate(dc: HDC, rc: RECT, colour: u32, clockwise: bool) {
    let (cx, cy) = ((rc.left+rc.right) as f32 * 0.5, (rc.top+rc.bottom) as f32 * 0.5);
    let dir = if clockwise { 1.0 } else { -1.0 };
    let unit = px(10) as f32 / 10.;
    gdip::arc(dc, cx, cy, unit*7., colour, unit*1.6, if clockwise { -22. } else { 202. }, dir*282.);
    let y = cy - 7.*unit;
    gdip::poly(dc, &[(cx-2.*unit*dir,y-4.*unit),(cx+3.*unit*dir,y),(cx-2.*unit*dir,y+4.*unit)], colour, 0.);
}

pub fn all(dc: HDC, a: &App) {
    let g = &a.layout;
    let c = pal();
    draw::fill(dc, &r(0, 0, g.width, g.height), c.bg);
    toolbar(dc, a);
    timeline::paint(dc, a);
    for &(p, area) in &g.buttons { button(dc, a, p, area); }
    for y in [g.stage.top, g.stage.bottom] {
        draw::fill(dc, &r(0, y, g.width, y + 1), c.line);
    }
    if let Some(percent) = a.saving {
        draw::fill(dc, &r(0, g.stage.top - px(3), g.width * percent as i32 / 100, g.stage.top), c.accent);
    }
}
