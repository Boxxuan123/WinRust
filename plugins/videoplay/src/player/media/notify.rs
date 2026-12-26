//! Each open has its own queue. Callbacks only wake the UI, which owns playback state.
use super::{HWND, MFPCreateMediaPlayerFn, Path, SCREEN_HWND};
use std::{
    cell::RefCell, collections::VecDeque, os::windows::ffi::OsStrExt, ptr::null_mut,
    sync::{Arc, Mutex, Weak},
};
use windows::Win32::{Foundation::E_UNEXPECTED, Media::MediaFoundation::*};
use windows_core::{Error, Interface, PCWSTR, Result, implement};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub(super) struct Event {
    pub kind: MFP_EVENT_TYPE,
    pub playing: bool,
    pub failed: bool,
    pub rate: Option<f32>,
}

struct Inbox {
    owner: isize,
    queue: Mutex<VecDeque<Event>>,
}

thread_local! {
    static INBOX: RefCell<Option<Arc<Inbox>>> = const { RefCell::new(None) };
}

#[implement(IMFPMediaPlayerCallback)]
struct Notify(Weak<Inbox>);

impl IMFPMediaPlayerCallback_Impl for Notify_Impl {
    fn OnMediaPlayerEvent(&self, event: *const MFP_EVENT_HEADER) {
        let Some(inbox) = self.0.upgrade() else { return };
        let Some(e) = (unsafe { event.as_ref() }) else { return };
        let kind = e.eEventType;
        let mut rate = None;
        match kind {
            MFP_EVENT_TYPE_MEDIAITEM_CREATED => {
                // MFPlay owns the item until the callback returns. SetMediaItem acquires its own reference.
                let created = unsafe { &*event.cast::<MFP_MEDIAITEM_CREATED_EVENT>() };
                if e.hrEvent.is_ok() {
                    if let (Some(p), Some(item)) = (e.pMediaPlayer.as_ref(), created.pMediaItem.as_ref()) {
                        if unsafe { p.SetMediaItem(item) }.is_ok() { return; }
                    }
                }
            }
            MFP_EVENT_TYPE_RATE_SET if e.hrEvent.is_ok() => {
                rate = Some(unsafe { (*event.cast::<MFP_RATE_SET_EVENT>()).flRate });
            }
            MFP_EVENT_TYPE_MEDIAITEM_SET | MFP_EVENT_TYPE_ERROR | MFP_EVENT_TYPE_PLAYBACK_ENDED |
            MFP_EVENT_TYPE_RATE_SET | MFP_EVENT_TYPE_PLAY | MFP_EVENT_TYPE_PAUSE | MFP_EVENT_TYPE_POSITION_SET => {}
            _ => return,
        }
        let event = Event { kind, playing: e.eState == MFP_MEDIAPLAYER_STATE_PLAYING, failed: e.hrEvent.is_err(), rate };
        if let Ok(mut q) = inbox.queue.lock() {
            q.push_back(event);
        }
        unsafe { PostMessageW(inbox.owner as HWND, WM_APP + 1, 0, 0) };
    }
}

pub(super) fn next() -> Option<Event> {
    INBOX.with_borrow(|b| b.as_ref()?.queue.lock().ok()?.pop_front())
}

pub(super) fn close() {
    INBOX.set(None);
}

pub(super) fn start(create: MFPCreateMediaPlayerFn, h: HWND, path: &Path) -> Result<IMFPMediaPlayer> {
    let inbox = Arc::new(Inbox { owner: h as isize, queue: Mutex::default() });
    let callback: IMFPMediaPlayerCallback = Notify(Arc::downgrade(&inbox)).into();
    let mut raw = null_mut();
    let screen = windows::Win32::Foundation::HWND(SCREEN_HWND.get() as HWND);
    unsafe {
        let hr = create(PCWSTR::null(), false.into(), MFP_OPTION_NONE, callback.as_raw(), screen, &mut raw);
        let player: Option<IMFPMediaPlayer> = (!raw.is_null()).then(|| Interface::from_raw(raw));
        hr.ok()?;
        let player = player.ok_or_else(|| Error::from_hresult(E_UNEXPECTED))?;
        let url: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        if let Err(e) = player.CreateMediaItemFromURL(PCWSTR(url.as_ptr()), false, 0, None) {
            let _ = player.Shutdown();
            return Err(e);
        }
        INBOX.set(Some(inbox));
        Ok(player)
    }
}
