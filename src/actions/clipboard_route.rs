//! Where a yank goes when there is no system clipboard, and how `Ctrl-v`
//! gets it back.
//!
//! `ya`, `yr`, `yn` and `yc` used the system clipboard only (`arboard`), and
//! failed where there is none: over SSH, on a server, in a Linux console. The
//! order now, settled in `docs/upcoming_features.md` §2.31:
//!
//! 1. the system clipboard;
//! 2. else the terminal's clipboard, through OSC 52, which works over SSH and
//!    without a desktop in terminals that support it (WezTerm, kitty, iTerm2,
//!    Windows Terminal, foot, Alacritty);
//! 3. and always a clipboard inside Trail, `AppState::last_yank`, which
//!    `Ctrl-v` pastes into the command line, search, and the terminal panel.
//!
//! `[general] clipboard` can skip steps: `terminal` never tries the system
//! clipboard (useful over SSH with X forwarding, where the system clipboard is
//! the remote machine's), and `trail` keeps the yank inside Trail only.
//!
//! OSC 52 is fire and forget: a terminal never says whether it took the text,
//! so the notice says the text was *sent*, and Trail's own copy is kept either
//! way.

/// Explanation attached to a rejected `[general] clipboard` value.
pub const CLIPBOARD_MODE_REASON: &str = "must be auto, terminal or trail";

/// The most a yank may be for OSC 52, in bytes before encoding. Terminals cap
/// what they accept (often around 100 kB) and drop anything longer whole, so a
/// larger yank stays in Trail rather than vanishing.
pub const OSC52_MAX_BYTES: usize = 74_000;

/// Which clipboards a yank may use, from `[general] clipboard`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMode {
    /// The system clipboard, else the terminal's, else Trail's. The default.
    Auto,
    /// The terminal's clipboard (OSC 52), never the system's.
    Terminal,
    /// Trail's own clipboard only.
    Trail,
}

impl ClipboardMode {
    /// Parses a config value, ignoring case and surrounding spaces.
    pub fn parse(value: &str) -> Option<ClipboardMode> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(ClipboardMode::Auto),
            "terminal" => Some(ClipboardMode::Terminal),
            "trail" => Some(ClipboardMode::Trail),
            _ => None,
        }
    }
}

/// Where a yank ended up, which decides the notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landed {
    /// The system clipboard took it.
    System,
    /// It was sent to the terminal's clipboard with OSC 52.
    Terminal,
    /// It is only in Trail.
    TrailOnly,
}

impl Landed {
    /// The status-bar notice for a yank whose summary is `what`.
    pub fn notice(self, what: &str) -> String {
        match self {
            Landed::System => format!("yanked: {what}"),
            Landed::Terminal => format!("yanked through the terminal: {what}"),
            Landed::TrailOnly => format!("copied (Trail only — no system clipboard): {what}"),
        }
    }
}

/// Whether the terminal is likely to take OSC 52 at all.
///
/// Answered from `TERM` alone, since OSC 52 has no reply to detect it by. Only
/// the Linux console is ruled out: it prints an OSC it does not know as text.
/// Every other terminal either takes it or drops it silently, so sending it
/// costs nothing. `term` is the value of `TERM`, if set.
pub fn terminal_may_take(term: Option<&str>) -> bool {
    term != Some("linux")
}

/// Whether `text` may go out as OSC 52: short enough, and the terminal may
/// take it.
pub fn fits_osc52(text: &str, term: Option<&str>) -> bool {
    text.len() <= OSC52_MAX_BYTES && terminal_may_take(term)
}

/// The OSC 52 sequence that puts `text` on the terminal's clipboard.
///
/// Ends with BEL rather than ST: older terminals know only BEL, and every
/// terminal that knows ST knows BEL too.
pub fn osc52(text: &str) -> String {
    format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

/// Standard base64, with padding. Small enough not to need a dependency.
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// What `Ctrl-v` types into a one-line field (the command line, search): the
/// yank with each line break turned into a space, and other control
/// characters dropped, so a multi-line `yc` cannot submit the line halfway.
pub fn one_line(text: &str) -> String {
    text.trim_end_matches(['\r', '\n'])
        .chars()
        .filter_map(|c| match c {
            '\n' => Some(' '),
            '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse() {
        assert_eq!(ClipboardMode::parse("auto"), Some(ClipboardMode::Auto));
        assert_eq!(
            ClipboardMode::parse(" Terminal "),
            Some(ClipboardMode::Terminal)
        );
        assert_eq!(ClipboardMode::parse("trail"), Some(ClipboardMode::Trail));
        assert_eq!(ClipboardMode::parse("system"), None);
    }

    #[test]
    fn base64_matches_the_standard_vectors() {
        // RFC 4648 §10.
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (plain, encoded) in cases {
            assert_eq!(base64(plain.as_bytes()), encoded, "{plain}");
        }
    }

    #[test]
    fn the_sequence_is_osc_52_with_bel() {
        assert_eq!(osc52("foo"), "\x1b]52;c;Zm9v\x07");
    }

    #[test]
    fn the_linux_console_is_left_out() {
        assert!(!terminal_may_take(Some("linux")));
        assert!(terminal_may_take(Some("xterm-256color")));
        assert!(terminal_may_take(None));
    }

    #[test]
    fn a_long_yank_does_not_go_out() {
        let long = "x".repeat(OSC52_MAX_BYTES + 1);
        assert!(!fits_osc52(&long, Some("wezterm")));
        assert!(fits_osc52("short", Some("wezterm")));
    }

    #[test]
    fn notices_say_where_it_went() {
        assert_eq!(Landed::System.notice("a.txt"), "yanked: a.txt");
        assert_eq!(
            Landed::TrailOnly.notice("a.txt"),
            "copied (Trail only — no system clipboard): a.txt"
        );
    }

    #[test]
    fn one_line_flattens_breaks_and_drops_controls() {
        assert_eq!(one_line("a\nb\r\nc\n"), "a b c");
        assert_eq!(one_line("x\x1b[31my"), "x[31my");
        assert_eq!(one_line("C:\\Users\\me"), "C:\\Users\\me");
    }
}
