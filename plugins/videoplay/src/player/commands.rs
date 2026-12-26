//! Mouse, menus and keyboard shortcuts all dispatch the same playback commands.
use super::{layout, media, state::*, strings};
use crate::gui::*;
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;

const OPEN: usize = 3;
const PREV: usize = 4;
pub(super) const PLAY: usize = 5;
const NEXT: usize = 6;
const BACK: usize = 7;
const FORWARD: usize = 8;
const MUTE: usize = 9;
const LOUDER: usize = 10;
const QUIETER: usize = 11;
const SLOWER: usize = 12;
const FASTER: usize = 13;
const NORMAL: usize = 14;
const EDIT: usize = 15;
const SAVE_LIST: usize = 20;
pub(super) const FULLSCREEN: usize = 21;
const LIST_TOGGLE: usize = 22;
const SUBS_LOAD: usize = 23;
const SUBS_OFF: usize = 24;
const EXIT_FULL: usize = 25;
const RATE_START: usize = 30;

pub(super) const KEYS: &[(bool, u16, usize)] = &[
    (true, VK_E, EDIT),
    (true, VK_O, OPEN), (false, VK_SPACE, PLAY), (false, VK_PRIOR, PREV), (false, VK_NEXT, NEXT),
    (false, VK_LEFT, BACK), (false, VK_RIGHT, FORWARD), (false, VK_UP, LOUDER), (false, VK_DOWN, QUIETER),
    (false, VK_M, MUTE), (false, VK_OEM_4, SLOWER), (false, VK_OEM_6, FASTER), (false, VK_0, NORMAL),
    (false, VK_F11, FULLSCREEN), (false, VK_F, FULLSCREEN), (false, VK_ESCAPE, EXIT_FULL), (false, VK_L, LIST_TOGGLE),
];

fn stepped(rate: f32, faster: bool) -> f32 {
    if faster {
        RATES.into_iter().find(|&r| r > rate)
    } else {
        RATES.into_iter().rev().find(|&r| r < rate)
    }.unwrap_or(rate)
}

pub(super) fn volume_steps(h: HWND, steps: i32) {
    let level = (volume() * 100.0).round() + (steps * 5) as f32;
    media::set_vol(level / 100.0);
    redraw_controls(h);
}

pub(super) fn command(h: HWND, id: usize) {
    match id {
        EDIT => super::editor::launch(h, media::edit_position()),
        OPEN => {
            if let Some(p) = open_file(h, &strings::filter()) {
                media::open_all(h, vec![p]);
            }
        }
        PLAY if player().is_none() => command(h, OPEN),
        PLAY => media::toggle(h),
        PREV | NEXT => media::step(h, if id == PREV { -1 } else { 1 }),
        BACK | FORWARD => media::skip(h, if id == BACK { -15 } else { 15 }),
        LOUDER | QUIETER => volume_steps(h, if id == LOUDER { 1 } else { -1 }),
        MUTE => {
            media::toggle_mute();
            redraw_controls(h);
        }
        FASTER | SLOWER => media::set_rate(h, stepped(media::requested_rate(), id == FASTER)),
        NORMAL => media::set_rate(h, 1.0),
        SAVE_LIST => media::save_list(h),
        FULLSCREEN => layout::fullscreen(h, FULL.get().is_none()),
        EXIT_FULL => layout::fullscreen(h, false),
        LIST_TOGGLE => {
            LIST_SHOWN.set(!LIST_SHOWN.get());
            if LIST_SHOWN.get() { media::ensure_list(); }
            layout::layout(h);
        }
        SUBS_LOAD => {
            if let Some(p) = open_file(h, "*.srt|*.srt|") {
                media::load_subs(h, &p);
                if SUBS.with_borrow(Vec::is_empty) {
                    info(h, strings::bad_subs());
                }
            }
        }
        SUBS_OFF => {
            SUBS.set(vec![]);
            SUB_LINE.with_borrow_mut(String::clear);
            layout::layout(h);
        }
        _ => {
            if let Some(rate) = id.checked_sub(RATE_START).and_then(|i| RATES.get(i)) {
                media::set_rate(h, *rate);
            }
        }
    }
}

pub(super) fn activate(h: HWND, part: Part) {
    let id = match part {
        Part::Open => OPEN,
        Part::Edit => EDIT,
        Part::List => LIST_TOGGLE,
        Part::Prev => PREV,
        Part::Back => BACK,
        Part::Play => PLAY,
        Part::Forward => FORWARD,
        Part::Next => NEXT,
        Part::Mute => MUTE,
        Part::Fullscreen => FULLSCREEN,
        Part::Restore => EXIT_FULL,
        Part::Minimize => {
            unsafe { ShowWindow(h, SW_MINIMIZE) };
            return;
        }
        Part::Close => {
            unsafe { PostMessageW(h, WM_CLOSE, 0, 0) };
            return;
        }
        Part::More | Part::Speed => {
            let speed = part == Part::Speed;
            let rc = if speed { geom().speed } else { geom().more };
            let mut pt = POINT { x: (rc.left + rc.right) / 2, y: rc.top - px(4) };
            unsafe { ClientToScreen(h, &mut pt) };
            return popup(h, speed, pt);
        }
        Part::Row(i) => {
            if let Some(p) = LIST.with_borrow(|l| l.get(i).cloned()) {
                media::open(h, p);
            }
            return;
        }
        _ => return,
    };
    command(h, id);
}

fn more(m: HMENU) {
    let mute = if volume() == 0.0 { strings::unmute() } else { strings::mute() };
    let full = if FULL.get().is_some() { strings::exit_full() } else { strings::full() };
    for (cmd, text, key) in [
        (OPEN, strings::open(), "Ctrl+O"), (EDIT, super::editor::label(), "Ctrl+E"),
        (LIST_TOGGLE, strings::playlist(), "L"), (SAVE_LIST, strings::save_list(), ""),
        (0, "", ""), (BACK, strings::back(), "←"), (FORWARD, strings::forward(), "→"), (MUTE, mute, "M"),
        (0, "", ""), (SLOWER, strings::slower(), "["), (FASTER, strings::faster(), "]"), (NORMAL, strings::normal(), "0"),
        (0, "", ""), (SUBS_LOAD, strings::subtitles(), ""), (SUBS_OFF, strings::no_subs(), ""), (FULLSCREEN, full, "F11"),
    ] {
        let flags = match cmd {
            0 => MF_SEPARATOR,
            SAVE_LIST if LIST.with_borrow(Vec::is_empty) && player().is_none() => MF_GRAYED,
            SUBS_OFF if SUBS.with_borrow(Vec::is_empty) => MF_GRAYED,
            LIST_TOGGLE if LIST_SHOWN.get() => MF_CHECKED,
            _ => MF_STRING,
        };
        unsafe { AppendMenuW(m, flags, cmd, w(&format!("{text}\t{key}")).as_ptr()) };
    }
}

pub(super) fn popup(h: HWND, speed: bool, pt: POINT) {
    unsafe {
        let m = CreatePopupMenu();
        if m.is_null() { return; }
        if speed {
            for (i, rate) in RATES.iter().enumerate() {
                let flags = if RATE.get() == *rate { MF_CHECKED } else { MF_STRING };
                AppendMenuW(m, flags, RATE_START + i, w(&format!("{rate}×")).as_ptr());
            }
        } else {
            more(m);
        }
        UI.with_borrow_mut(|u| u.popup = true);
        let id = TrackPopupMenu(m, TPM_CENTERALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, h, std::ptr::null());
        DestroyMenu(m);
        UI.with_borrow_mut(|u| u.popup = false);
        layout::arm_hide(h);
        if id > 0 {
            command(h, id as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_steps_stop_at_the_limits() {
        assert_eq!(stepped(0.5, false), 0.5);
        assert_eq!(stepped(2.0, true), 2.0);
        assert_eq!(stepped(1.0, false), 0.75);
        assert_eq!(stepped(1.5, true), 1.75);
        assert_eq!(stepped(1.75, true), 2.0);
    }

    #[test]
    fn shortcuts_are_unique() {
        for (i, &(ctrl, key, _)) in KEYS.iter().enumerate() {
            assert!(!KEYS[..i].iter().any(|&(c, k, _)| (c, k) == (ctrl, key)));
        }
    }
}
