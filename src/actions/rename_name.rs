//! What `:rename` turns the typed text into: the extension kept unless a new
//! one is given, and `\.` / `\\` as escapes.
//!
//! The rules, settled in `docs/upcoming_features.md` §2.29:
//!
//! - With no unescaped dot in the typed text, a file keeps its old extension:
//!   `foo` on `notes.txt` gives `foo.txt`.
//! - The last unescaped dot starts a new extension: `foo.md` gives `foo.md`.
//! - A last dot with nothing after it removes the extension: `foo.` gives `foo`.
//! - `\.` is a plain dot and `\\` is one backslash. Any other `\` stays as typed.
//!   A name ending in `\.` really ends in a dot, and gains no extension.
//! - The extension is only the last part (`backup.tar.gz` has `gz`), and a
//!   dot-file such as `.bashrc` has none.
//! - A folder is renamed as typed: the escapes apply, the extension rule does not.
//! - On Windows a backslash left in the final name is an error, since Windows
//!   does not allow one in a file name, and trailing dots and spaces are
//!   dropped, as Windows itself would drop them.
//!
//! Pure string work, so it is tested without touching the filesystem.

/// Why a typed name could not become a file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameNameError {
    /// Nothing is left once the rules are applied (`:rename .` on a folder).
    Empty,
    /// `.` or `..`, which name a directory rather than an entry.
    Reserved(String),
    /// The name contains `/`, which no platform allows in a file name.
    Slash,
    /// The final name keeps a backslash, which Windows does not allow.
    Backslash(String),
}

impl std::fmt::Display for RenameNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "the new name is empty"),
            Self::Reserved(name) => write!(f, "'{name}' cannot be used as a name"),
            Self::Slash => write!(f, "a name cannot contain '/'"),
            Self::Backslash(name) => {
                write!(f, "'{name}': Windows does not allow '\\' in a name")
            }
        }
    }
}

impl std::error::Error for RenameNameError {}

/// The name `typed` gives an entry now called `old_name`.
///
/// `is_dir` turns the extension rule off. `windows` says whether a backslash
/// left in the result is an error; callers pass `cfg!(windows)`, and tests pass
/// both values.
///
/// # Errors
///
/// [`RenameNameError`] when the result would be empty, `.` or `..`, contains a
/// `/`, or keeps a backslash on Windows.
pub fn new_name(
    typed: &str,
    old_name: &str,
    is_dir: bool,
    windows: bool,
) -> Result<String, RenameNameError> {
    if typed.contains('/') {
        return Err(RenameNameError::Slash);
    }
    let (text, last_dot) = unescape(typed);

    let name = if is_dir {
        text
    } else {
        match last_dot {
            // A dot with nothing after it removes the extension.
            Some(at) if at + 1 == text.len() => text[..at].to_owned(),
            // A dot with something after it is the new extension.
            Some(_) => text,
            // `foo\.`: a name that really ends in a dot, taken as typed.
            None if typed.ends_with("\\.") => text,
            // No dot: keep the old extension, if there was one.
            None => match extension(old_name) {
                Some(ext) => format!("{text}.{ext}"),
                None => text,
            },
        }
    };

    if name == "." || name == ".." {
        return Err(RenameNameError::Reserved(name));
    }
    // Windows drops trailing dots and spaces from a name when it creates the
    // entry, so `foo\.` lands as `foo`. Drop them here too, so the name
    // reported, and the one the cursor follows, is the one that exists.
    let name = if windows {
        name.trim_end_matches(['.', ' ']).to_owned()
    } else {
        name
    };
    if name.is_empty() {
        return Err(RenameNameError::Empty);
    }
    if name == "." || name == ".." {
        return Err(RenameNameError::Reserved(name));
    }
    if windows && name.contains('\\') {
        return Err(RenameNameError::Backslash(name));
    }
    Ok(name)
}

/// `typed` with `\.` and `\\` resolved, and the byte offset in the result of
/// the last dot that was not escaped.
fn unescape(typed: &str) -> (String, Option<usize>) {
    let mut out = String::with_capacity(typed.len());
    let mut last_dot = None;
    let mut chars = typed.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.peek() {
                Some('.') => {
                    chars.next();
                    out.push('.');
                }
                Some('\\') => {
                    chars.next();
                    out.push('\\');
                }
                // Any other backslash is kept as it is.
                _ => out.push('\\'),
            },
            '.' => {
                last_dot = Some(out.len());
                out.push('.');
            }
            other => out.push(other),
        }
    }
    (out, last_dot)
}

/// The last part of `name` after a dot, or `None` for a name with no dot, a
/// dot-file such as `.bashrc`, or a name ending in a dot.
fn extension(name: &str) -> Option<&str> {
    let at = name.rfind('.')?;
    if at == 0 || at + 1 == name.len() {
        return None;
    }
    Some(&name[at + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(typed: &str, old: &str) -> Result<String, RenameNameError> {
        new_name(typed, old, false, false)
    }

    #[test]
    fn no_dot_keeps_the_old_extension() {
        assert_eq!(file("foo", "notes.txt").unwrap(), "foo.txt");
    }

    #[test]
    fn a_new_extension_replaces_the_old_one() {
        assert_eq!(file("foo.md", "notes.txt").unwrap(), "foo.md");
    }

    #[test]
    fn a_trailing_dot_removes_the_extension() {
        assert_eq!(file("foo.", "notes.txt").unwrap(), "foo");
    }

    #[test]
    fn an_escaped_dot_is_plain() {
        assert_eq!(file("v1\\.2", "notes.txt").unwrap(), "v1.2.txt");
    }

    #[test]
    fn a_double_backslash_is_one_backslash() {
        assert_eq!(file("a\\\\b", "notes.txt").unwrap(), "a\\b.txt");
    }

    #[test]
    fn other_backslashes_are_kept() {
        assert_eq!(
            file("backup\\.10\\05\\2026", "notes.txt").unwrap(),
            "backup.10\\05\\2026.txt"
        );
    }

    #[test]
    fn a_backslash_left_over_is_an_error_on_windows() {
        let err = new_name("a\\\\b", "notes.txt", false, true).unwrap_err();
        assert_eq!(err, RenameNameError::Backslash("a\\b.txt".to_owned()));
        // An escaped dot leaves no backslash, so it is fine on Windows.
        assert_eq!(
            new_name("v1\\.2", "notes.txt", false, true).unwrap(),
            "v1.2.txt"
        );
    }

    #[test]
    fn windows_drops_trailing_dots_and_spaces() {
        let win = |typed: &str, old: &str, is_dir: bool| new_name(typed, old, is_dir, true);
        assert_eq!(win("bar\\.", "notes.txt", false).unwrap(), "bar");
        assert_eq!(win("bar\\.", "Makefile", false).unwrap(), "bar");
        assert_eq!(win("bar\\.", "src", true).unwrap(), "bar");
        assert_eq!(win("bar. ", "src", true).unwrap(), "bar");
        assert_eq!(
            win("\\.\\.\\.", "src", true).unwrap_err(),
            RenameNameError::Empty
        );
        // Elsewhere a trailing dot is part of the name.
        assert_eq!(new_name("bar\\.", "src", true, false).unwrap(), "bar.");
    }

    #[test]
    fn only_the_last_part_is_the_extension() {
        assert_eq!(file("old", "backup.tar.gz").unwrap(), "old.gz");
    }

    #[test]
    fn earlier_dots_are_plain_already() {
        assert_eq!(file("a.b.c", "notes.txt").unwrap(), "a.b.c");
    }

    #[test]
    fn a_dot_file_has_no_extension() {
        assert_eq!(file("profile", ".bashrc").unwrap(), "profile");
        assert_eq!(file("cfg", ".config.toml").unwrap(), "cfg.toml");
    }

    #[test]
    fn a_name_without_a_dot_gains_nothing() {
        assert_eq!(file("other", "Makefile").unwrap(), "other");
    }

    #[test]
    fn an_escaped_trailing_dot_stays() {
        assert_eq!(file("foo\\.", "notes.txt").unwrap(), "foo.");
    }

    #[test]
    fn a_new_dot_file_name_is_taken_as_typed() {
        assert_eq!(file(".env", "notes.txt").unwrap(), ".env");
    }

    #[test]
    fn folders_are_renamed_as_typed() {
        assert_eq!(new_name("src.old", "src", true, false).unwrap(), "src.old");
        assert_eq!(new_name("v1\\.2", "v1", true, false).unwrap(), "v1.2");
        assert_eq!(new_name("lib", "lib.d", true, false).unwrap(), "lib");
    }

    #[test]
    fn a_slash_is_refused() {
        assert_eq!(
            file("a/b", "notes.txt").unwrap_err(),
            RenameNameError::Slash
        );
    }

    #[test]
    fn nothing_left_is_refused() {
        assert_eq!(file(".", "notes.txt").unwrap_err(), RenameNameError::Empty);
        assert_eq!(
            new_name("..", "src", true, false).unwrap_err(),
            RenameNameError::Reserved("..".to_owned())
        );
    }
}
