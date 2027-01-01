# Trail

> A terminal-first workspace for navigating, inspecting and acting on the filesystem without leaving the shell.

## Overview

Trail is a keyboard-driven terminal application designed to make filesystem navigation as fast and fluid as possible. Rather than behaving as a file picker or fuzzy finder, Trail acts as an interactive workspace where users can browse directories, inspect files, execute common filesystem operations and return to the shell in the directory where they finished working.

The application is intended to become part of the user's daily shell workflow. Instead of repeatedly changing directories, listing files and opening editors manually, users perform those actions from a single interface while remaining inside the terminal.

Trail is designed around one principle:

> **Navigation has the highest priority. No feature may make anything ranked above it slower or harder.**

*Navigation* is changing where you are (the directory) or what you are pointing at (the
entry). Trail's features rank:

1. **Moving**: entering and leaving folders, `:cd`, bookmarks, history jumps, tabs, and
   moving the selector. It never waits on anything.
2. **What informs moving**: details, git marks, search, the folder preview. It may arrive
   late, but never holds a move.
3. **File management**: copy, move, delete, rename, marks, yanks.
4. **Workspace features**: the terminal panel, the editor, `gi`, file and image preview,
   commands.

The reasons are in [`decisions.md`](decisions.md) D-104 to D-107.

---

# Interface

Trail occupies the entire terminal window while running.

The interface is divided into three main areas.

## Navigation Panel

Located on the left side of the interface.

Displays the contents of the current directory.

Features:

- Directories listed before files, by default. The listing order is configurable — by
  name, size, modification time or extension, reversed or not, with directory grouping as
  a separate switch — and is held **per tab**, so two tabs may be ordered differently at
  once.
- Optional per-entry details: size, modification time, or both.
- Keyboard selection.
- Incremental filtering.
- Visual indicators.
- Hidden file support.
- Git repository indicators.
- Optional Git status indicators.
- Optional icons or alternative visual markers.
- Automatic refresh after filesystem changes.

The selected entry is always highlighted.

The panel's borders carry the standing information — the directory's name and the active
sort order above the listing, the full current path below it. A border is drawn whether or
not anything is written on it, so none of this costs a row of listing, and unlike the
status bar none of it is covered while a command is being typed.

---

## Preview Panel

Located on the right side.

Displays contextual information about the currently selected entry.

The preview depends on the selected object's type.

### Directory

- Directory contents
- File count
- Directory count
- Hidden files
- Git information
- Additional metadata

### Text file

- File contents
- Syntax highlighting
- Line numbers
- Read-only preview

### Binary file

- Metadata
- File size
- Optional hexadecimal preview

### Image

- The image itself, drawn inline through the terminal's graphics protocol
  (Kitty, iTerm2 or Sixel), falling back to Unicode half-blocks in terminals
  that support none of them
- A caption line: format, dimensions, file size, and the protocol in use

Additional preview providers may be added without changing the navigation workflow.

Changing the selection immediately updates the preview.

### Scrolling

The preview scrolls independently of the selection, by line and by page, so a
document longer than the pane can be read without opening it.

Scrolling never moves the selection, and changing the selection returns the new
preview to its first line.

When the content exceeds the pane, the pane reports which lines are visible, and
marks a preview that stops short of the end of the file.

Line-based previews scroll; an inline image does not.

---

## Status Bar

Displayed at the bottom.

Contains contextual information including:

- Current mode
- Which tab has focus, when more than one is open
- Active filter
- Current Git branch (when applicable)
- Number of visible entries
- Messages: one at a time, cleared on the next keystroke
- Command input

**The current path is not here.** It was, until Command Mode was given the whole row —
a command and its destination need the width, and a destination is often longer than a
third of a terminal. That left the path hidden exactly while a relative destination was
being typed against it, so it moved to the navigation panel's bottom border, which nothing
covers. The requirement is that the path is always legible; the status bar turned out not
to be a surface that can promise it.

---

# Navigation

Navigation is entirely keyboard driven.

Users move through directories by selecting entries and entering directories directly from the interface.

The current directory always represents the workspace location.

The interface supports:

- Enter directory
- Return to parent directory
- Navigate navigation history
- Refresh current directory
- Preserve current selection when possible

The user never needs to manually type paths during normal navigation.

---

# Filtering

Trail provides incremental fuzzy filtering for the current directory.

Filtering is local to the displayed directory.

As the user types:

- Matching entries remain visible.
- Results are continuously reordered.
- Selection updates automatically.

Removing the filter restores the original directory listing.

---

# Preview

Selecting an entry immediately updates the preview.

Preview generation is automatic and read-only.

Previewing never modifies filesystem contents.

Large files may display only an initial portion of their contents to maintain responsiveness.

That portion is scrollable and its extent is configurable, and the preview says when
it is showing less than the whole file.

---

# Actions

Most actions operate on the currently selected entry.

Typical actions include:

- Open in configured editor
- Open with operating system
- Copy absolute path
- Copy filename
- Copy relative path
- Rename
- Move
- Duplicate
- Delete
- Create file
- Create directory
- Reveal metadata
- Refresh current view

Actions should require as little typing as possible.

Frequently used operations are intended to be single-key actions.

Operations requiring parameters use Command Mode.

---

# Modes

Trail is organized around interaction modes.

## Navigation Mode

Default mode.

Used for:

- Moving through entries
- Entering directories
- Returning to parent directory
- Selecting files

This mode is optimized for speed and minimal hand movement.

---

## Search Mode

Activated when the user begins a search.

Provides incremental fuzzy filtering for the current directory.

Leaving Search Mode restores the complete directory listing.

---

## Command Mode

Used for operations that require arguments.

Examples include:

- Create file
- Create directory
- Rename
- Execute shell command
- Git operations
- Configuration
- Future extensions

Command Mode supports:

- History
- Completion
- Validation

---

# Shell Commands

Trail allows shell commands to be executed relative to the currently displayed directory.

Command execution does not terminate the workspace.

Once execution finishes, the interface is restored and the current navigation state remains intact.

This allows users to perform filesystem navigation and command execution from a single workspace.

---

# Session Behavior

Trail maintains an internal current directory throughout the session.

When the user exits normally, the shell continues in the directory currently displayed by Trail.

When the session is cancelled, the shell returns to the directory from which Trail was launched.

This allows users to explore freely without committing to a directory change unless they explicitly finish the session.

---

# Extensibility

Trail is designed to support future extensions without changing the navigation workflow.

Potential extensions include:

- Bookmarks
- Recent directories
- Workspace history
- Multiple tabs
- Split navigation
- Archive preview
- Image preview
- PDF preview
- Git integration
- Plugin system
- Configurable themes
- Custom key bindings
- User-defined commands

---

# Design Philosophy

Trail is not intended to replace the shell.

It is intended to become the shell's navigation workspace.

The shell remains responsible for command execution and scripting, while Trail provides an efficient environment for exploring and manipulating the filesystem.

The selected filesystem entry is the center of interaction. Users navigate first, inspect second and act last. Most operations therefore require little or no typing, allowing the interface to remain focused on speed, discoverability and uninterrupted workflow.
 
