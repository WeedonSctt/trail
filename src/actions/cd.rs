//! `:cd`: go to a typed or pasted path.
//!
//! For a path that is already somewhere else, the clipboard most often
//! (`Ctrl+V` pastes into the command line). Settled in
//! `docs/upcoming_features.md` §2.38:
//!
//! - an absolute path, one relative to the current folder, `~`, `..`, and
//!   `@name` for a bookmark;
//! - a file's path goes to its folder and selects the file;
//! - quotes around it are dropped (Windows' "Copy as path" adds them), and so
//!   is surrounding white space; `/` and `\` both work on Windows;
//! - `:cd -` goes back to the previous folder, and `:cd` alone to the anchor
//!   (the folder Trail started in, unless `:anchor` moved it);
//! - it counts as a jump, so `U` returns to where `:cd` was typed;
//! - a path that does not exist leaves Trail where it is, and says so.

use std::path::{Path, PathBuf};

use crate::app::state::{AppState, StateError};

/// What a `:cd` argument names, before it is checked against the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// `:cd` alone: the anchor.
    Anchor,
    /// `:cd -`: the previous folder.
    Previous,
    /// `:cd @name` or `:cd @name/route`.
    Bookmark {
        /// The bookmark's name.
        name: String,
        /// What follows it, possibly empty.
        route: String,
    },
    /// `~` or `~/route`: under the home folder.
    Home(String),
    /// Anything else, absolute or relative to the current folder.
    Path(PathBuf),
}

/// Reads a `:cd` argument: white space and one pair of surrounding quotes
/// dropped, then the special forms recognized.
pub fn parse(arg: &str) -> Target {
    let arg = unquote(arg.trim());
    if arg.is_empty() {
        return Target::Anchor;
    }
    if arg == "-" {
        return Target::Previous;
    }
    if let Some(after) = arg.strip_prefix('@') {
        let (name, route) = match after.find(['/', '\\']) {
            Some(split) => (&after[..split], &after[split + 1..]),
            None => (after, ""),
        };
        return Target::Bookmark {
            name: name.to_owned(),
            route: route.to_owned(),
        };
    }
    if arg == "~" {
        return Target::Home(String::new());
    }
    if let Some(route) = arg.strip_prefix("~/").or_else(|| arg.strip_prefix("~\\")) {
        return Target::Home(route.to_owned());
    }
    Target::Path(PathBuf::from(arg))
}

/// `text` without one pair of matching quotes around it.
fn unquote(text: &str) -> &str {
    for quote in ['"', '\''] {
        if let Some(inner) = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner.trim();
        }
    }
    text
}

/// Where a target lands, resolved against `cwd`: the folder to enter, and the
/// entry to select in it when the target was a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    /// The folder.
    pub dir: PathBuf,
    /// The file to select, when the path named one.
    pub select: Option<PathBuf>,
}

/// Checks `path` against the disk: a folder is entered, a file's folder is
/// entered with the file selected, anything else is `None`.
pub fn land(path: &Path, cwd: &Path) -> Option<Landing> {
    let full = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let meta = std::fs::metadata(&full).ok()?;
    let full = crate::pathfmt::canonicalize(&full).unwrap_or(full);
    if meta.is_dir() {
        return Some(Landing {
            dir: full,
            select: None,
        });
    }
    let dir = full.parent()?.to_path_buf();
    Some(Landing {
        dir,
        select: Some(full),
    })
}

/// Runs `:cd <arg>`. Reports what went wrong in the status bar; an error is
/// returned only when the folder exists but cannot be listed.
///
/// # Errors
///
/// [`StateError`] if the destination cannot be listed.
pub fn run(state: &mut AppState, arg: &str) -> Result<(), StateError> {
    let path = match parse(arg) {
        Target::Anchor => crate::app::anchor::base(state).to_path_buf(),
        Target::Previous => match state.previous_dir.clone() {
            Some(dir) => dir,
            None => {
                state.notify("cd: no previous folder yet");
                return Ok(());
            }
        },
        Target::Bookmark { name, route } => {
            let base = state
                .bookmark_store
                .as_ref()
                .and_then(|store| store.get(&name))
                .map(Path::to_path_buf);
            match base {
                Some(base) if route.is_empty() => base,
                Some(base) => base.join(route),
                None => {
                    state.set_error(format!(
                        "cd: no bookmark named '{name}' — :bookmark {name} makes one"
                    ));
                    return Ok(());
                }
            }
        }
        Target::Home(route) => match crate::paths::home_dir() {
            Some(home) if route.is_empty() => home,
            Some(home) => home.join(route),
            None => {
                state.set_error("cd: the home folder is not known");
                return Ok(());
            }
        },
        Target::Path(path) => path,
    };

    let Some(landing) = land(&path, &state.cwd) else {
        state.set_error(format!(
            "no such folder: {}",
            crate::pathfmt::display(&path)
        ));
        return Ok(());
    };
    // A jump, so `U` comes back here; unless it goes nowhere.
    let simplified = crate::pathfmt::simplified(&landing.dir);
    if simplified != state.cwd {
        state.history.push_jump(state.cwd.clone());
        state.enter_dir(landing.dir)?;
    }
    if let Some(file) = landing.select {
        state.refresh_onto(&crate::pathfmt::simplified(&file))?;
    }
    state.clear_notice();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_and_spaces_go() {
        assert_eq!(
            parse("  \"C:\\Users\\me\\notes.txt\"  "),
            Target::Path(PathBuf::from("C:\\Users\\me\\notes.txt"))
        );
        assert_eq!(parse("'/tmp/x'"), Target::Path(PathBuf::from("/tmp/x")));
        // Unmatched quotes are part of the name.
        assert_eq!(parse("\"half"), Target::Path(PathBuf::from("\"half")));
    }

    #[test]
    fn the_special_forms() {
        assert_eq!(parse(""), Target::Anchor);
        assert_eq!(parse("-"), Target::Previous);
        assert_eq!(parse("~"), Target::Home(String::new()));
        assert_eq!(parse("~/src"), Target::Home("src".to_owned()));
        assert_eq!(
            parse("@docs/next"),
            Target::Bookmark {
                name: "docs".to_owned(),
                route: "next".to_owned()
            }
        );
        assert_eq!(parse(".."), Target::Path(PathBuf::from("..")));
    }

    #[test]
    fn a_file_lands_in_its_folder_selected() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub").join("a.txt"), b"").unwrap();

        let landing = land(Path::new("sub/a.txt"), dir.path()).unwrap();
        assert!(landing.dir.ends_with("sub"));
        assert!(landing.select.unwrap().ends_with("a.txt"));

        let landing = land(Path::new("sub"), dir.path()).unwrap();
        assert!(landing.dir.ends_with("sub"));
        assert_eq!(landing.select, None);

        assert_eq!(land(Path::new("missing"), dir.path()), None);
    }
}
