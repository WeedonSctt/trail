//! How long a status-bar message lasts, and the log `:messages` shows.
//!
//! A message used to go at the very next key, `j` included, so one was easy to
//! lose before reading it. Settled in `docs/upcoming_features.md` §2.37:
//!
//! - **errors stay** until `Esc` or the next message, whatever keys are pressed;
//! - **other messages stay at least [`MIN_SHOWN`]** before a key can clear
//!   them, then go at the next key as before;
//! - **`:messages`** lists the last [`KEEP`] messages of the session with their
//!   time, so one cleared too soon can be read again.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime};

use crate::app::state::{Notice, NoticeLevel};

/// How long an ordinary message survives keys.
pub const MIN_SHOWN: Duration = Duration::from_secs(3);

/// How many messages `:messages` keeps.
pub const KEEP: usize = 20;

/// What a key press does to the message showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnKey {
    /// The message stays.
    Keep,
    /// The message goes, and the key does its usual job.
    Clear,
    /// The message goes, and that is all the key does: `Esc` on an error.
    ClearAndConsume,
}

/// What a key press does to `notice`, posted at `posted`, at `now`.
pub fn on_key(notice: Option<&Notice>, posted: Instant, now: Instant, is_esc: bool) -> OnKey {
    let Some(notice) = notice else {
        return OnKey::Keep;
    };
    match notice.level {
        NoticeLevel::Error if is_esc => OnKey::ClearAndConsume,
        NoticeLevel::Error => OnKey::Keep,
        NoticeLevel::Info if now.duration_since(posted) >= MIN_SHOWN => OnKey::Clear,
        NoticeLevel::Info => OnKey::Keep,
    }
}

/// One message, as `:messages` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logged {
    /// When it was posted.
    pub at: SystemTime,
    /// Whether it was an error.
    pub level: NoticeLevel,
    /// What it said.
    pub text: String,
}

/// The last [`KEEP`] messages, oldest first.
#[derive(Debug, Clone, Default)]
pub struct MessageLog {
    entries: VecDeque<Logged>,
}

impl MessageLog {
    /// Records a message, dropping the oldest past [`KEEP`].
    pub fn push(&mut self, level: NoticeLevel, text: &str) {
        if self.entries.len() == KEEP {
            self.entries.pop_front();
        }
        self.entries.push_back(Logged {
            at: SystemTime::now(),
            level,
            text: text.to_owned(),
        });
    }

    /// The messages, oldest first.
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &Logged> + ExactSizeIterator {
        self.entries.iter()
    }

    /// Whether nothing has been posted yet.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// One line of the `:messages` list: `14:02:31  yanked: notes.txt`, errors
/// marked `!`.
pub fn line(entry: &Logged) -> String {
    let at: chrono::DateTime<chrono::Local> = entry.at.into();
    let mark = match entry.level {
        NoticeLevel::Error => "! ",
        NoticeLevel::Info => "  ",
    };
    format!("{} {mark}{}", at.format("%H:%M:%S"), entry.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(level: NoticeLevel) -> Notice {
        Notice {
            text: "x".to_owned(),
            level,
        }
    }

    #[test]
    fn an_error_stays_until_esc() {
        let t = Instant::now();
        let later = t + Duration::from_secs(60);
        let error = notice(NoticeLevel::Error);
        assert_eq!(on_key(Some(&error), t, later, false), OnKey::Keep);
        assert_eq!(on_key(Some(&error), t, t, true), OnKey::ClearAndConsume);
    }

    #[test]
    fn a_message_survives_keys_for_a_moment() {
        let t = Instant::now();
        let info = notice(NoticeLevel::Info);
        assert_eq!(
            on_key(Some(&info), t, t + Duration::from_secs(1), false),
            OnKey::Keep
        );
        assert_eq!(on_key(Some(&info), t, t + MIN_SHOWN, false), OnKey::Clear);
        // Esc on an ordinary message is an ordinary key.
        assert_eq!(on_key(Some(&info), t, t + MIN_SHOWN, true), OnKey::Clear);
    }

    #[test]
    fn the_log_keeps_the_last_twenty() {
        let mut log = MessageLog::default();
        for i in 0..25 {
            log.push(NoticeLevel::Info, &format!("m{i}"));
        }
        assert_eq!(log.entries().len(), KEEP);
        assert_eq!(log.entries().next().unwrap().text, "m5");
        assert!(line(log.entries().last().unwrap()).ends_with("  m24"));
    }
}
