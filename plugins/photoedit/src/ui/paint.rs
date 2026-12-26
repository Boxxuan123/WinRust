use super::*;
use style::{mix, rgb};

impl Button {
    fn content(self) -> (&'static str, &'static str) {
        use Button::*;
        match self {
            Undo => ("\u{e7a7}", strings::undo()),
            Redo => ("\u{e7a6}", strings::redo()),
            Crop => ("\u{e7a8}", strings::crop()),
            Rotate => ("\u{e7ad}", strings::rotate()),
            Left => ("\u{e7ad}", strings::left()),
            Mirror => ("\u{e8ab}", strings::mirror()),
            Adjust => ("\u{e790}", strings::adjust()),
            Save => ("\u{e74e}", strings::save()),
            Cancel => ("\u{e711}", strings::cancel()),
            Apply => ("\u{e73e}", strings::apply()),
        }
    }

    fn hint(self) -> String {
        let mut s = self.content().1.to_owned();
        if let Some(action) = self.action() {
            let key = shortcuts::get(action);
            if !key.is_none() { s += &format!("   {}", key.display()); }
        }
        s
    }
}

fn rect(r: Rect) -> RECT { RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() } }

fn fill(dc: HDC, r: Rect, color: u32) {
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, &rect(r), GetStockObject(DC_BRUSH));
    }
}

fn round(dc: HDC, r: Rect, d: i32, color: u32) {
    unsafe {
        SetDCBrushColor(dc, color);
        SetDCPenColor(dc, color);
        RoundRect(dc, r.x, r.y, r.right(), r.bottom(), d, d);
    }
}

fn font(height: i32, weight: i32, face: &str) -> HFONT {
    unsafe { CreateFontW(-height, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr()) }
}

fn text(dc: HDC, font: HFONT, r: Rect, content: &str, color: u32, align: u32) {
    if r.w <= 0 { return; }
    unsafe {
        SelectObject(dc, font);
        SetTextColor(dc, color);
        DrawTextW(dc, wide(content).as_ptr(), -1, &mut rect(r), align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
    }
}

fn controls(dc: HDC, a: &App, label: HFONT, icon: HFONT, small: HFONT) {
    use Button::*;
    let l = &a.layout;
    let px = |n| l.px(n);
    let p = style::pal();
    let bar = style::card();
    fill(dc, Rect::new(0, 0, l.width, l.top), bar);
    fill(dc, Rect::new(0, l.top - 1, l.width, 1), p.line);
    for &(b, r) in &l.controls {
        let hover = a.hover == Some(b) && a.enabled(b);
        let checked = b == Adjust && a.adjusting;
        let active = matches!(a.drag, Some(Drag::Press(id)) if id == b);
        let primary = matches!(b, Save | Apply);
        let ink = if !a.enabled(b) { mix(p.dim, bar, 0.4) }
            else if primary { style::on_accent() } else { p.text };
        let color = if primary { mix(p.accent, style::on_accent(), if hover { 0.13 } else { 0. }) }
            else if checked { mix(bar, p.accent, 0.23) }
            else if active { mix(bar, p.text, 0.18) }
            else if hover { mix(bar, p.text, 0.1) }
            else if b == Cancel { mix(bar, p.text, 0.055) }
            else { bar };
        round(dc, r, px(15), color);
        let (glyph, name) = b.content();
        let mut size = SIZE::default();
        unsafe {
            SelectObject(dc, label);
            GetTextExtentPoint32W(dc, wide(name).as_ptr(), name.encode_utf16().count() as i32, &mut size);
        }
        let show_name = r.w > px(80) && (size.cx <= r.w - px(12) || primary);
        if show_name && size.cx + px(44) <= r.w {
            let x = r.x + (r.w - size.cx - px(26)) / 2;
            text(dc, icon, Rect::new(x, r.y, px(20), r.h), glyph, ink, DT_CENTER);
            text(dc, label, Rect::new(x + px(26), r.y, size.cx + 2, r.h), name, ink, DT_LEFT);
        } else if show_name {
            text(dc, label, r, name, ink, DT_CENTER);
        } else {
            text(dc, icon, r, glyph, ink, DT_CENTER);
        }
    }

    fill(dc, Rect::new(0, l.bottom, l.width, l.height - l.bottom), bar);
    fill(dc, Rect::new(0, l.bottom, l.width, 1), p.line);
    let view = a.view();
    for (i, &r) in l.sliders.iter().enumerate() {
        let name = [strings::brightness, strings::contrast, strings::saturation][i]();
        let level = view.levels[i];
        let y = r.y + r.h / 2;
        let x = r.x + r.w * (level + 100) / 200;
        let mid = r.x + r.w / 2;
        let heading = Rect::new(r.x, r.y - px(30), r.w, px(24));
        text(dc, label, Rect { w: heading.w - px(36), ..heading }, name, p.text, DT_LEFT);
        text(dc, small, heading, &level.to_string(), p.text, DT_RIGHT);
        let t = px(4);
        round(dc, Rect::new(r.x, y - t / 2, r.w, t), t, mix(bar, p.text, 0.25));
        fill(dc, Rect::new(mid.min(x), y - t / 2, (mid - x).abs(), t), p.accent);
        let d = px(16);
        round(dc, Rect::new(x - d / 2, y - d / 2, d, d), d, p.accent);
        round(dc, Rect::new(x - t, y - t, 2 * t, 2 * t), 2 * t, rgb(255, 255, 255));
    }
    let dim = mix(bar, p.text, 0.72);
    let status = Rect::new(px(20), l.height - px(38), l.width - px(40), px(38));
    let size = a.crop.unwrap_or_else(|| Rect::full(view));
    text(dc, small, status, &format!("{} × {}", size.w, size.h), dim, DT_LEFT);
    let percent = (l.image.w as f64 * 100. / view.w as f64).round() as i32;
    text(dc, small, status, &format!("{percent}%"), dim, DT_RIGHT);
    let hint = if a.saving.is_some() { strings::saving().into() }
        else if let Some(b) = a.hover { b.hint() }
        else if a.crop.is_some() { strings::hint().into() }
        else if a.adjusting { strings::help().into() }
        else { String::new() };
    let inset = px(115);
    text(dc, small, Rect { x: inset, w: l.width - 2 * inset, ..status }, &hint, dim, DT_CENTER);
}

fn crop_guides(dc: HDC, l: &Layout, selection: Rect) {
    let img = l.image;
    let r = l.selection(selection);
    unsafe {
        let saved = SaveDC(dc);
        ExcludeClipRect(dc, r.x, r.y, r.right(), r.bottom());
        let black = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, 1, 1);
        let old = SelectObject(black, bitmap);
        SetPixelV(black, 0, 0, 0);
        GdiAlphaBlend(dc, img.x, img.y, img.w, img.h, black, 0, 0, 1, 1,
            BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 160, AlphaFormat: 0 });
        SelectObject(black, old);
        DeleteObject(bitmap);
        DeleteDC(black);
        RestoreDC(dc, saved);
        SetDCBrushColor(dc, 0);
        FrameRect(dc, &rect(Rect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2)), GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, 0xffffff);
        FrameRect(dc, &rect(r), GetStockObject(DC_BRUSH));
    }
    for i in 1..=2 {
        fill(dc, Rect::new(r.x + r.w * i / 3, r.y, 1, r.h), 0xdedede);
        fill(dc, Rect::new(r.x, r.y + r.h * i / 3, r.w, 1), 0xdedede);
    }
    for x in [r.x, r.x + r.w / 2, r.right()] {
        for y in [r.y, r.y + r.h / 2, r.bottom()] {
            if x == r.x + r.w / 2 && y == r.y + r.h / 2 { continue; }
            let d = l.px(10);
            round(dc, Rect::new(x - d / 2 - 1, y - d / 2 - 1, d + 2, d + 2), d, 0x303030);
            round(dc, Rect::new(x - d / 2, y - d / 2, d, d), d, 0xffffff);
        }
    }
}

fn scene(dc: HDC, a: &mut App) {
    let l = &a.layout;
    let r = l.image;
    let view = a.view();
    let pixels = a.preview.pixels(&a.source, view, r.w, r.h);
    unsafe {
        SetBkMode(dc, TRANSPARENT as _);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        fill(dc, Rect::new(0, 0, l.width, l.height), rgb(22, 22, 24));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: r.w, biHeight: -r.h, biPlanes: 1, biBitCount: 32,
            biCompression: BI_RGB, ..Default::default()
        }, ..Default::default() };
        StretchDIBits(dc, r.x, r.y, r.w, r.h, 0, 0, r.w, r.h, pixels.as_ptr().cast(), &bi, DIB_RGB_COLORS, SRCCOPY);
        if let Some(crop) = a.crop { crop_guides(dc, l, crop); }
        let label = font(l.px(14), 500, style::sans_face());
        let icon = font(l.px(17), 400, style::icon_face());
        let small = font(l.px(13), 400, style::sans_face());
        let old = SelectObject(dc, label);
        controls(dc, a, label, icon, small);
        SelectObject(dc, old);
        for f in [label, icon, small] { DeleteObject(f); }
    }
}

pub(super) fn draw(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        if r.right > 0 && r.bottom > 0 {
            let mem = CreateCompatibleDC(dc);
            let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
            let old = SelectObject(mem, bmp);
            state(|a| scene(mem, a));
            BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
        }
        EndPaint(hwnd, &ps);
    }
}
