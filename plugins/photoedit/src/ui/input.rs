use super::*;
use Button::*;
use shortcuts::{Action, Table};

pub(super) fn key(t: &Table, vk: u32, mods: u32) -> Option<Button> {
    if mods == 0 {
        if vk == VK_ESCAPE as u32 { return Some(Cancel); }
        if vk == VK_RETURN as u32 { return Some(Apply); }
    }
    [Undo, Redo, Save, Rotate, Left].into_iter().find(|b| t[b.action().unwrap() as usize].matches(mods, vk))
}

impl Button {
    pub(super) fn action(self) -> Option<Action> {
        match self {
            Undo => Some(Action::PhotoUndo),
            Redo => Some(Action::PhotoRedo),
            Save => Some(Action::PhotoSaveCopy),
            Rotate => Some(Action::PhotoRotateCw),
            Left => Some(Action::PhotoRotateCcw),
            _ => None,
        }
    }
}

pub(super) fn close(hwnd: HWND) {
    if state(|a| a.saving.is_some()) { return; }
    let dirty = state(|a| a.history.changed() || a.crop.is_some_and(|c| c != Rect::full(a.view())));
    unsafe {
        if !dirty || MessageBoxW(hwnd, wide(strings::discard()).as_ptr(), wide(strings::title()).as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
            close_window(hwnd, false);
        }
    }
}

pub(super) fn execute(hwnd: HWND, b: Button) {
    if !state(|a| a.enabled(b) && a.drag.is_none()) { return; }
    if b == Cancel && state(|a| a.crop.is_none()) {
        close(hwnd);
        return;
    }
    state(|a| {
        let v = a.history.current();
        match b {
            Undo => a.history.undo(),
            Redo => a.history.redo(),
            Rotate => a.history.commit(v.rotate()),
            Left => a.history.commit(v.rotate().rotate().rotate()),
            Mirror => a.history.commit(v.mirror()),
            Adjust => a.adjusting = !a.adjusting,
            Crop => { a.adjusting = false; a.crop = Some(Rect::full(v)); }
            Cancel => a.crop = None,
            Apply | Save => {
                if let Some(r) = a.crop.take() {
                    a.history.commit(v.crop(r.x, r.y, r.w, r.h));
                }
            }
        }
        a.hover = None;
        a.resize(a.layout.width, a.layout.height);
    });
    redraw(hwnd);
    if b == Save { save::start(hwnd); }
}

pub(super) fn cursor(a: &App, p: Point) -> *const u16 {
    if a.saving.is_some() { return IDC_WAIT; }
    if a.layout.button(p).is_some_and(|b| a.enabled(b)) || a.layout.slider(p).is_some() { return IDC_HAND; }
    match a.crop.and_then(|r| a.layout.handle(r, p)) {
        Some(Handle::New) => IDC_CROSS,
        Some(Handle::Move) => IDC_SIZEALL,
        Some(Handle::Edge(0, _)) => IDC_SIZENS,
        Some(Handle::Edge(_, 0)) => IDC_SIZEWE,
        Some(Handle::Edge(x, y)) if x == y => IDC_SIZENWSE,
        Some(Handle::Edge(..)) => IDC_SIZENESW,
        None => IDC_ARROW,
    }
}

pub(super) fn press(hwnd: HWND, p: Point, double: bool) {
    let capture = state(|a| {
        if a.saving.is_some() { return false; }
        let l = &a.layout;
        if let Some(b) = l.button(p).filter(|b| a.enabled(*b)) {
            a.drag = Some(Drag::Press(b));
        } else if let Some(i) = l.slider(p) {
            let mut v = a.history.current();
            if double {
                v.levels[i] = 0;
                a.history.commit(v);
                return false;
            }
            v.levels[i] = l.level(i, p.0);
            a.drag = Some(Drag::Slider(i, v));
        } else if let Some(initial) = a.crop {
            if let Some(handle) = l.handle(initial, p) {
                a.drag = Some(Drag::Select(Sweep { handle, initial, start: l.photo_point(p) }));
            }
        }
        a.drag.is_some()
    });
    if capture { unsafe { SetCapture(hwnd) }; }
    redraw(hwnd);
}

fn drag(a: &mut App, p: Point) -> bool {
    match &mut a.drag {
        Some(Drag::Slider(i, view)) => view.levels[*i] = a.layout.level(*i, p.0),
        Some(Drag::Select(sweep)) => a.crop = Some(sweep.update(a.layout.photo_point(p), Rect::full(a.history.current()))),
        _ => return false,
    }
    true
}

pub(super) fn motion(hwnd: HWND, p: Point) {
    let (changed, track) = state(|a| {
        let old = a.hover;
        a.hover = a.layout.button(p);
        (drag(a, p) || a.hover != old, old.is_none() && a.hover.is_some())
    });
    if track {
        let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
        unsafe { TrackMouseEvent(&mut t) };
    }
    if changed { redraw(hwnd); }
}

pub(super) fn release(hwnd: HWND, p: Point) {
    let button = state(|a| {
        drag(a, p);
        match a.drag.take() {
            Some(Drag::Press(b)) if a.layout.button(p) == Some(b) => return Some(b),
            Some(Drag::Slider(_, v)) => a.history.commit(v),
            _ => {}
        }
        None
    });
    unsafe { ReleaseCapture() };
    if let Some(b) = button { execute(hwnd, b); }
    redraw(hwnd);
}

#[cfg(test)]
mod tests {
    use super::*;
    use shortcuts::{MOD_CONTROL, MOD_ALT, NONE, Shortcut};

    #[test]
    fn editor_bindings_follow_the_photo_shortcuts_table() {
        let mut t = shortcuts::defaults();
        assert_eq!(key(&t, 0x5a, MOD_CONTROL), Some(Undo));
        assert_eq!(key(&t, 0x59, MOD_CONTROL), Some(Redo));
        assert_eq!(key(&t, 0x52, shortcuts::MOD_SHIFT), Some(Left));
        assert_eq!(key(&t, 0x53, MOD_CONTROL), Some(Save));
        t[Action::PhotoUndo as usize] = NONE;
        t[Action::PhotoSaveCopy as usize] = Shortcut::new(MOD_ALT, 0x44);
        assert_eq!(key(&t, 0x5a, MOD_CONTROL), None);
        assert_eq!(key(&t, 0x53, MOD_CONTROL), None);
        assert_eq!(key(&t, 0x44, MOD_ALT), Some(Save));
    }
}
