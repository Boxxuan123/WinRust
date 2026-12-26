//! MFPlay acknowledges transport commands asynchronously. Keep just one in flight,
//! coalescing further input to the latest target until its completion arrives.
use super::TICKS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Command {
    Open,
    Play(bool),
    Seek(i64),
    Rate(f32),
}

#[derive(Default)]
pub(super) struct Queue {
    pub playing: bool, // requested state, never used to paint the play/pause icon
    pub pending: Option<Command>,
    pub seek: Option<i64>,
    pub rate: Option<f32>,
}

impl Queue {
    pub fn opening(rate: f32) -> Self {
        Self { playing: true, pending: Some(Command::Open), seek: None, rate: (rate != 1.0).then_some(rate) }
    }

    pub fn next(&mut self, actual: bool, speed: f32) -> Option<Command> {
        if self.pending.is_some() {
            return None;
        }
        self.pending = if self.playing != actual {
            Some(Command::Play(self.playing))
        } else if let Some(to) = self.seek.take() {
            Some(Command::Seek(to))
        } else {
            self.rate.take().filter(|r| *r != speed).map(Command::Rate)
        };
        self.pending
    }

    pub fn finish(&mut self, actual: bool) {
        // Don't retry a rejected play/pause command on every timer tick. A newer click still wins.
        if self.pending == Some(Command::Play(self.playing)) {
            self.playing = actual;
        }
        self.pending = None;
    }

    pub fn target(&self) -> Option<i64> {
        self.seek.or(match self.pending {
            Some(Command::Seek(to)) => Some(to),
            _ => None,
        })
    }

    /// Seeking to the duration can make MFPlay report 0, or advance the playlist.
    /// Land on the last playable part of the clip and leave the frame visible.
    pub fn seek_to(&mut self, to: i64, length: i64) {
        if to >= length {
            self.playing = false;
            self.seek = Some((length - TICKS / 10).max(0));
        } else {
            self.seek = Some(to);
        }
    }
}

pub(super) fn offset(base: i64, seconds: i32, length: i64) -> Option<i64> {
    (length > 0).then(|| base.saturating_add(i64::from(seconds) * TICKS).clamp(0, length))
}

pub(super) fn fraction(f: f32, length: i64) -> Option<i64> {
    (length > 0 && f.is_finite()).then(|| {
        ((length as f64 * f64::from(f.clamp(0.0, 1.0))).round() as i64).min(length)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_skips_accumulate_while_the_first_seek_is_pending() {
        let len = 120 * TICKS;
        let mut q = Queue { playing: true, seek: offset(0, 15, len), ..Default::default() };
        assert_eq!(q.next(true, 1.0), Some(Command::Seek(15 * TICKS)));
        for delta in [15, 15, 15, -15] {
            q.seek = offset(q.target().unwrap(), delta, len);
            assert_eq!(q.next(true, 1.0), None);
        }
        q.finish(true);
        assert_eq!(q.next(true, 1.0), Some(Command::Seek(45 * TICKS)));
    }

    #[test]
    fn bounds_and_unknown_durations() {
        assert_eq!(offset(TICKS, -15, 60 * TICKS), Some(0));
        assert_eq!(offset(59 * TICKS, 15, 60 * TICKS), Some(60 * TICKS));
        assert_eq!(offset(i64::MAX - 5, i32::MAX, i64::MAX), Some(i64::MAX));
        assert_eq!(offset(100, 15, 0), None);
        assert_eq!(fraction(0.5, -1), None);
        assert_eq!(fraction(f32::NAN, 100), None);
        assert_eq!(fraction(0.75, 100), Some(75));
        assert_eq!(fraction(1.2, 100), Some(100));
    }

    #[test]
    fn seeking_to_end_keeps_the_current_clip_and_can_step_back() {
        let mut q = Queue { playing: true, ..Default::default() };
        let len = 90 * TICKS;
        q.seek_to(len, len);
        let end = q.target().unwrap();
        assert!(end < len && end > len - TICKS);
        assert_eq!(q.next(true, 1.0), Some(Command::Play(false)));
        q.finish(false);
        assert_eq!(q.next(false, 1.0), Some(Command::Seek(end)));
        assert_eq!(offset(end, -15, len), Some(end - 15 * TICKS));
        q.seek_to(1, 1);
        assert_eq!(q.target(), Some(0));
    }

    #[test]
    fn seek_or_speed_change_does_not_resume_paused_playback() {
        let mut q = Queue { seek: Some(TICKS), rate: Some(1.75), ..Default::default() };
        assert_eq!(q.next(false, 1.0), Some(Command::Seek(TICKS)));
        q.finish(true); // source resumed as a side effect of the seek
        assert_eq!(q.next(true, 1.0), Some(Command::Play(false)));
        q.finish(false);
        assert_eq!(q.next(false, 1.0), Some(Command::Rate(1.75)));
        q.finish(false);
        assert_eq!(q.next(false, 1.0), None); // unsupported rate, keep current speed
    }

    #[test]
    fn two_clicks_during_transition_and_a_rejected_pause() {
        let mut q = Queue::opening(1.0);
        q.finish(false);
        assert_eq!(q.next(false, 1.0), Some(Command::Play(true)));
        q.playing = false;
        q.finish(true);
        assert_eq!(q.next(true, 1.0), Some(Command::Play(false)));
        q.finish(true);
        assert_eq!(q.next(true, 1.0), None);
        assert!(q.playing);
    }
}
