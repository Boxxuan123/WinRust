use super::{caption, media, state::*, transport};
use fullscreen::Edge;
use crate::{draw, gui::*};

mod fullscreen;
mod overlay;

pub(super) use fullscreen::{HIDE_TIMER, arm_hide, fullscreen, hide, motion};
pub(super) use overlay::{close as close_overlays, invalidate as invalidate_overlay, reposition};

/// All geometry stays in the owner's client coordinates, including floating panels.
fn content(g: &mut Geom, width: i32, height: i32, bottom: i32, list_width: i32, caption: i32, margin: i32) {
    let right = if g.list_shown { width - list_width.min(width * 2 / 5) } else { width };
    if g.list_shown { g.playlist = r(right, 0, width, bottom); }
    let subs = caption.min(bottom / 3);
    if g.full {
        g.screen = r(0, 0, width, height);
        let base = (bottom - margin).max(subs);
        g.subs = r(0, base - subs, right, base);
    } else {
        g.screen = r(0, 0, right, bottom - subs);
        g.subs = r(0, g.screen.bottom, right, bottom);
    }
}

fn geometry(cx: i32, cy: i32, follow_current: bool) -> Geom {
    let full = FULL.get().is_some();
    let mut g = Geom { full, list_shown: LIST_SHOWN.get(), ..EMPTY_GEOM };
    // Keep the popup menu anchor points even when its buttons are hidden.
    transport::arrange(&mut g, cx, cy);
    if full && fullscreen::visible() == Edge::Top { g.caption = caption::bounds(cx, cy); }
    let bottom = if full && fullscreen::visible() != Edge::Bottom {
        g.controls = EMPTY_GEOM.controls;
        cy
    } else {
        (cy - transport::height()).max(0)
    };
    let subs = if SUBS.with_borrow(Vec::is_empty) { 0 } else { px(if full { 88 } else { 56 }) };
    content(&mut g, cx, cy, bottom, px(264), subs, px(12));
    if g.list_shown {
        g.visible = ((bottom - px(51)) / px(32)).max(0) as usize;
        let count = LIST.with_borrow(Vec::len);
        UI.with_borrow_mut(|u| {
            if let Some(i) = CURRENT.get().filter(|_| follow_current) {
                u.scroll = u.scroll.min(i).max((i + 1).saturating_sub(g.visible));
            }
            u.scroll = u.scroll.min(count.saturating_sub(g.visible));
        });
    }
    g
}

pub(super) fn layout(h: HWND) {
    let screen = SCREEN_HWND.get() as HWND;
    if screen.is_null() { return; }
    if unsafe { IsIconic(h) } != 0 {
        if FULL.get().is_some() {
            fullscreen::reset(h);
            overlay::close();
        }
        return media::sync_timer(h);
    }
    let (cx, cy) = client(h);
    let g = geometry(cx, cy, true);
    let old = GEOM.replace(g).screen;
    media::sync_timer(h);
    if old.right != g.screen.right || old.bottom != g.screen.bottom {
        place(screen, 0, 0, g.screen.right, g.screen.bottom);
    }
    if g.full { overlay::sync(h, &g); }
    redraw(h);
    redraw(screen);
}

/// Revealing controls must not resize, repaint or reconfigure the MFPlay surface.
fn update_overlays(h: HWND) {
    let (cx, cy) = client(h);
    let g = geometry(cx, cy, false);
    GEOM.set(g);
    overlay::sync(h, &g);
    media::sync_timer(h);
    if fullscreen::visible() == Edge::Bottom && PLAYING.get() { media::tick(h); }
}

pub(super) fn hit(g: &Geom, x: i32, y: i32) -> Part {
    if let Some(button) = caption::hit(g.caption, (x, y)) { return button; }
    if g.list_shown && draw::inside(&g.playlist, (x, y)) {
        let top = g.playlist.top + px(45);
        if y >= top {
            let idx = ((y - top) / px(32)) as usize;
            let i = UI.with_borrow(|u| u.scroll) + idx;
            if idx < g.visible && i < LIST.with_borrow(Vec::len) {
                return Part::Row(i);
            }
        }
    }
    transport::hit(g, x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_panel_resizes_the_fullscreen_video() {
        for list_shown in [true, false] {
            for bottom in [1080, 984] {
                for captions in [0, 88] {
                    let mut g = Geom { full: true, list_shown, ..EMPTY_GEOM };
                    content(&mut g, 1920, 1080, bottom, 264, captions, 12);
                    let s = g.screen;
                    assert_eq!((s.left, s.top, s.right, s.bottom), (0, 0, 1920, 1080));
                    assert_eq!(g.subs.bottom - g.subs.top, captions);
                    assert!(g.subs.bottom <= bottom);
                    if list_shown {
                        assert_eq!(g.subs.right, g.playlist.left);
                        assert_eq!(g.playlist.bottom, bottom);
                    }
                }
            }
        }
    }

    #[test]
    fn windowed_panels_still_have_their_own_space() {
        let mut g = Geom { list_shown: true, ..EMPTY_GEOM };
        content(&mut g, 960, 620, 524, 264, 56, 12);
        assert_eq!((g.screen.right, g.screen.bottom), (696, 468));
        assert_eq!((g.subs.top, g.subs.bottom), (468, 524));
        assert_eq!((g.playlist.left, g.playlist.right), (696, 960));
    }
}
