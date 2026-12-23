//! Application state management.
//!
//! Owns the core data model: current directory, selection, mode, navigation
//! history, tabs, and the dirty flag that drives rendering.

pub mod anchor;
pub mod deep_search;
pub mod git_view;
pub mod history;
pub mod marks;
pub mod messages;
pub mod mode;
pub mod scroll;
pub mod sort;
pub mod state;
pub mod tabs;
