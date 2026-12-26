use super::{gdip as g, state::*, transport};
use crate::player::text;
use crate::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{
    style::{self, mix, pal},
    t,
};

pub(super) fn label(dc: HDC, s: &str, rect: RECT, colour: u32, pt: i32, weight: i32, format: u32) {
    let f = draw::Font::new(theme::ui_face(), pt, weight);
    text::draw(dc, s, rect, colour, &f, format);
}

pub(super) fn inset(rect: RECT, dx: i32, dy: i32) -> RECT {
    r(rect.left + dx, rect.top + dy, rect.right - dx, rect.bottom - dy)
}

/// MFPlay owns the video surface. Do not allocate a second video-sized bitmap on WM_PAINT.
pub(super) fn paint_screen(h: HWND) {
    let kind = SCREEN.with_borrow(Clone::clone);
    if kind == ScreenKind::Video {
        unsafe {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if !player().is_some_and(|p| p.UpdateVideo().is_ok()) {
                draw::fill(dc, &ps.rcPaint, 0);
            }
            EndPaint(h, &ps);
        }
        return;
    }
    draw::paint(h, |dc, rc| placeholder(dc, rc, kind));
}

fn placeholder(dc: HDC, rc: RECT, kind: ScreenKind) {
    let c = pal();
    let sq = style::style().square();
    if sq || !g::gradient(dc, rc, mix(c.bg, c.accent, 0.07), c.bg) {
        draw::fill(dc, &rc, c.bg);
    }
    let (cx, cy) = (rc.right / 2, rc.bottom / 2);
    if rc.bottom - rc.top < px(60) || rc.right - rc.left < px(90) {
        return;
    }
    let tile = px(108).min(rc.bottom - px(104)).max(px(48));
    let tc = cy - px(24);
    let tr = r(cx - tile / 2, tc - tile / 2, cx + tile / 2, tc + tile / 2);
    let rad = if sq { 0 } else { px(28) };
    g::panel(dc, tr, mix(c.bg, c.accent, 0.16), Some(mix(c.bg, c.accent, 0.42)), rad);
    let (title, sub) = match kind {
        ScreenKind::Empty => {
            let s = px(30) as f32;
            let tx = (tr.left + tr.right) as f32 / 2.0 + s * 0.05;
            let ty = (tr.top + tr.bottom) as f32 / 2.0;
            g::poly(dc, &[(tx - s * 0.32, ty - s * 0.46), (tx - s * 0.32, ty + s * 0.46), (tx + s * 0.50, ty)], c.accent, px(2) as f32);
            (
                t!("Откройте медиафайл", "Open a media file", ar: "افتح ملف وسائط", ja: "メディアファイルを開く", pt: "Abra um arquivo de mídia", zh: "打开媒体文件", es: "Abre un archivo multimedia", de: "Mediendatei öffnen", fr: "Ouvrir un fichier multimédia", tr: "Bir medya dosyası aç", tw: "開啟媒體檔案", uk: "Відкрийте медіафайл").to_string(),
                t!("…или перетащите его сюда", "or drop it here", ar: "أو أفلته هنا", ja: "またはここへドロップ", pt: "ou solte-o aqui", zh: "或将其拖放到这里", es: "o suéltalo aquí", de: "oder hierher ziehen", fr: "ou déposez-le ici", tr: "veya buraya bırakın", tw: "或將它拖放到這裡", uk: "…або перетягніть його сюди").to_string(),
            )
        }
        ScreenKind::Audio(name, line) => {
            label(dc, "♫", tr, c.accent, 32, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            (name, line)
        }
        ScreenKind::Video => return,
    };
    let y = tr.bottom + px(16);
    if y + px(24) < rc.bottom {
        label(dc, &title, r(rc.left + px(20), y, rc.right - px(20), y + px(24)), c.text, 11, 600, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if !sub.is_empty() && y + px(48) < rc.bottom {
        label(dc, &sub, r(rc.left + px(20), y + px(26), rc.right - px(20), y + px(46)), c.dim, 9, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
}

/// Full-screen subtitles key out all pixels except the text and its small backing plate.
pub(super) const KEY: u32 = 0x010101;

fn paint_caption(dc: HDC, rect: RECT, s: &str, full: bool) {
    let c = pal();
    let f = draw::Font::new(theme::ui_face(), if full { 16 } else { 11 }, 400);
    let mut box_r = inset(rect, px(24), px(4));
    let width = (box_r.right - box_r.left).max(1);
    let (line_width, height) = text::measure(dc, s, width, &f, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL);
    if height < box_r.bottom - box_r.top {
        let off = ((box_r.bottom - box_r.top) - height) / 2;
        box_r.top += off;
        box_r.bottom = box_r.top + height + px(2);
    }
    if full {
        let pad = ((width - line_width) / 2 - px(10)).max(0);
        draw::fill(dc, &inset(box_r, pad, -px(4)), 0);
    }
    let colour = if full { 0xffffff } else { c.text };
    text::draw(dc, s, box_r, colour, &f, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL);
}

fn paint_playlist(dc: HDC, list: RECT, layout: &Geom) {
    let visible = layout.visible;
    let c = pal();
    let sq = style::style().square();
    let surface = mix(c.bg, c.text, 0.04);
    draw::fill(dc, &list, surface);
    draw::fill(dc, &r(0, 0, 1, list.bottom), c.line);
    // The floating window buttons share the top row with the playlist header.
    let reserve = layout.caption.right - layout.caption.left;
    let hdr = r(list.left + px(14), list.top + px(9), list.right - reserve - px(14), list.top + px(39));
    let count = LIST.with_borrow(Vec::len);
    let total = count.to_string();
    let title = RECT { right: hdr.right - px(8 + 9 * total.len() as i32), ..hdr };
    label(dc, t!("Список", "Playlist", ar: "قائمة التشغيل", ja: "プレイリスト", pt: "Lista", zh: "播放列表", es: "Lista", de: "Wiedergabeliste", fr: "Liste de lecture", tr: "Oynatma listesi", tw: "播放清單", uk: "Список відтворення"), title, c.text, 9, 600, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    label(dc, &total, hdr, c.dim, 9, 400, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    draw::fill(dc, &r(list.left + px(12), list.top + px(39), list.right - px(12), list.top + px(40)), c.line);
    let top = list.top + px(45);
    if count == 0 {
        label(dc, t!("Нет файлов", "No tracks", ar: "لا توجد مسارات", ja: "曲がありません", pt: "Nenhuma faixa", zh: "没有曲目", es: "Sin pistas", de: "Keine Titel", fr: "Aucune piste", tr: "Parça yok", tw: "沒有曲目", uk: "Немає файлів"), r(list.left, top, list.right, top + px(48)), c.dim, 9, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        return;
    }
    let cur = CURRENT.get();
    let (hot, scroll) = UI.with_borrow(|u| (u.hot, u.scroll));
    let font = draw::Font::new(theme::ui_face(), 9, 400);
    let rh = px(32);
    for row_i in 0..visible {
        let i = scroll + row_i;
        if i >= count {
            break;
        }
        let row = r(list.left + px(8), top + row_i as i32 * rh, list.right - px(8), top + (row_i as i32 + 1) * rh - px(3));
        let is_cur = Some(i) == cur;
        let is_hot = hot == Part::Row(i);
        let rr = if sq { 0 } else { px(8) };
        if is_cur {
            g::round_fill(dc, row, mix(surface, c.accent, 0.16), rr);
            g::round_fill(dc, r(row.left + px(4), row.top + px(7), row.left + px(7), row.bottom - px(7)), c.accent, if sq { 0 } else { px(3) });
        } else if is_hot {
            g::round_fill(dc, row, c.hover, rr);
        }
        text::draw(dc, &(i + 1).to_string(), r(row.left + px(12), row.top, row.left + px(38), row.bottom), if is_cur { c.accent } else { c.dim }, &font, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        let name = LIST.with_borrow(|l| l.get(i).map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default());
        text::draw(dc, &name, r(row.left + px(46), row.top, row.right - px(8), row.bottom), c.text, &font, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if count > visible && visible > 0 {
        let track = r(list.right - px(7), top, list.right - px(4), top + visible as i32 * rh - px(3));
        let track_h = (track.bottom - track.top).max(1);
        let thumb_h = ((track_h * visible as i32 / count as i32).max(px(24))).min(track_h);
        let max_scroll = (count - visible).max(1) as i32;
        let ty = track.top + (track_h - thumb_h) * scroll as i32 / max_scroll;
        let srad = if sq { 0 } else { px(3) };
        g::round_fill(dc, track, c.line, srad);
        g::round_fill(dc, r(track.left, ty, track.right, ty + thumb_h), c.dim, srad);
    }
}

/// Keep GDI+ shapes and text in the same local bitmap coordinates.
fn section(dc: HDC, area: RECT, draw_section: impl FnOnce(HDC, RECT)) {
    draw::buffered(dc, area, |mem, rc| {
        unsafe { SetViewportOrgEx(mem, 0, 0, std::ptr::null_mut()) };
        let local = r(0, 0, rc.right - rc.left, rc.bottom - rc.top);
        draw_section(mem, local);
    });
}

pub(super) fn paint_main(h: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(h, &mut ps);
        panels(dc);
        EndPaint(h, &ps);
    }
}

/// WM_PRINTCLIENT supplies its own DC, independent of the normal update region.
pub(super) fn panels(dc: HDC) {
    let g = geom();
    if g.full { return; }
    for panel in [Panel::Controls, Panel::Subtitles, Panel::Playlist] {
        paint_panel(dc, &g, panel, panel.bounds(&g));
    }
}

pub(super) fn floating(dc: HDC, panel: Panel) {
    let g = geom();
    let area = panel.bounds(&g);
    paint_panel(dc, &g, panel, r(0, 0, area.right - area.left, area.bottom - area.top));
}

fn paint_panel(dc: HDC, g: &Geom, panel: Panel, mut area: RECT) {
    // RectVisible respects disjoint invalid regions, unlike the bounding box in rcPaint.
    let visible = |a: RECT| a.right > a.left && a.bottom > a.top && unsafe { RectVisible(dc, &a) } != 0;
    if !visible(area) { return; }
    match panel {
        Panel::Controls => {
            let split = area.top + px(35);
            let seek_only = !visible(RECT { top: split, ..area });
            if seek_only { area.bottom = split.min(area.bottom); }
            section(dc, area, |mem, rc| {
                draw::fill(mem, &rc, pal().bg);
                transport::paint(mem, g, seek_only);
            });
        }
        Panel::Subtitles => section(dc, area, |mem, rc| {
            draw::fill(mem, &rc, if g.full { KEY } else { pal().bg });
            let caption = SUB_LINE.with_borrow(Clone::clone);
            if !caption.is_empty() { paint_caption(mem, rc, &caption, g.full); }
        }),
        Panel::Playlist => section(dc, area, |mem, rc| paint_playlist(mem, rc, g)),
        Panel::Caption => section(dc, area, super::caption::paint),
    }
}
