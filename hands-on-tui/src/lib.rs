//! hands-on-tui — the ratatui front end for Hands-On
//! (fleet TUI programme D-1562, rung 1; DESIGN pattern D2).
//!
//! The crate is a shell over the `hands-on` library/engine: the
//! facade ([`facade`]) makes exactly the calls the existing
//! line-mode bin (`hands-on/src/main.rs`) makes — `registry()`,
//! `playroom_levels()`, `study_levels()`, `open_exercise()`, and
//! for P1 the `MilkingLevel` + `FeedbackEngine` loop. No game
//! logic lives here, no device is reached here: exercise
//! outcomes enter the shared feedback engine inside the
//! `hands-on` library, behind its existing gates, exactly as
//! they do for the line-mode bin and the egui app.
//!
//! Layout (the fleet pattern): [`facade`] is the narrow trait
//! the UI programs against (real + fake implementations),
//! [`app`] is the event loop and screen state machine plus the
//! line mode that shares its execute path, [`panels`] are pure
//! ratatui widget constructors, and [`screens`] builds the
//! per-screen text both renderers consume.
//!
//! # Bounds (named, with units)
//!
//! - [`INPUT_BYTES_MAX`] — one input line, bytes.
//! - [`ARGS_MAX`] — whitespace-split arguments per command.
//! - [`LOG_LINES_MAX`] — retained log/event lines.
//! - [`LINE_CHARS_MAX`] — one rendered line, characters.
//! - [`PANEL_LINES_MAX`] — lines handed to one panel render.
//! - [`NARRATION_CHARS_MAX`] — one evaluation narration, chars.

#![forbid(unsafe_code)]

pub mod app;
pub mod facade;
pub mod panels;
pub mod screens;

/// Maximum bytes in one input/command line.
pub const INPUT_BYTES_MAX: usize = 256;
/// Maximum whitespace-split arguments in one command.
pub const ARGS_MAX: usize = 16;
/// Maximum retained log/event lines (oldest drop first).
pub const LOG_LINES_MAX: usize = 256;
/// Maximum characters rendered from one text line.
pub const LINE_CHARS_MAX: usize = 200;
/// Maximum lines handed to one panel render.
pub const PANEL_LINES_MAX: usize = 128;
/// Maximum characters kept from one evaluation narration.
pub const NARRATION_CHARS_MAX: usize = 512;

/// Truncate `text` to at most `max_chars` characters on a char
/// boundary, appending an ellipsis marker when truncated.
#[must_use]
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let kept: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{kept}…")
}
