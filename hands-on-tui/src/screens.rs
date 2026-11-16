//! Per-screen text builders.
//!
//! Each function returns the screen's lines as plain strings,
//! truncated to the crate's named bounds. Both renderers — the
//! ratatui panels and the line mode — consume these builders,
//! so what a screen says cannot diverge between modes. The
//! level panel text itself is the engine's own render output,
//! passed through unchanged apart from the line/char bounds:
//! placeholder/part-set presentation stays exactly as the
//! engine already renders it.

use crate::app::{App, Evaluation, Screen};
use crate::facade::TrackKind;
use crate::{LINE_CHARS_MAX, PANEL_LINES_MAX, truncate_chars};

/// The Fleet panel's trigger-rule state: empty by design.
///
/// Feedback-engine events into ache are an Owner-gated design
/// question, so rung 1 declares no trigger rules. The panel
/// shows the emptiness and the reason — never a fake rule.
pub const FLEET_RULES_EMPTY_REASON: &str = "no trigger rules (empty by design): feedback-engine events into ache \
     are an Owner-gated design question";

fn bound(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .take(PANEL_LINES_MAX)
        .map(|line| truncate_chars(&line, LINE_CHARS_MAX))
        .collect()
}

/// Lines for whichever screen is active.
#[must_use]
pub fn screen_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    match app.screen() {
        Screen::Overview => overview_lines(app),
        Screen::Menu => menu_lines(app),
        Screen::Level => level_lines(app),
        Screen::Log => log_lines(app),
        Screen::Fleet => fleet_lines(app),
    }
}

/// Overview: member identity, engine status, level completion.
#[must_use]
pub fn overview_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    let mut lines = vec!["Hands-On — learn the systems by playing them".to_string()];
    match app.status() {
        Some(status) => {
            lines.push(format!("front end: hands-on-tui {}", status.version));
            lines.push(format!(
                "engine: {} ({} of {} levels built)",
                if status.available {
                    "available"
                } else {
                    "unavailable"
                },
                status.built_count,
                status.level_count
            ));
            lines.push(format!("note: {}", status.detail));
        }
        None => lines.push("engine: unavailable (no status)".to_string()),
    }
    if let Some(error) = app.last_error() {
        lines.push(format!("last error: {error}"));
    }
    lines.push(String::new());
    lines.push("Level completion:".to_string());
    if app.levels().is_empty() {
        lines.push("  (no levels loaded)".to_string());
    }
    for level in app.levels() {
        let state = if app.is_completed(&level.tag()) {
            "completed"
        } else if level.built {
            "playable"
        } else {
            "designed"
        };
        lines.push(format!(
            "  {} {} [{}] host: {}",
            level.tag(),
            level.title,
            state,
            level.host_name
        ));
    }
    bound(lines)
}

/// Menu: track/host selection mirroring the engine's registry —
/// Playroom P1..P9 first, then Study S1..S8, registry order.
#[must_use]
pub fn menu_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    let mut lines = vec!["-- The Playroom (game systems + deterministic animation) --".to_string()];
    let mut study_started = false;
    for (index, level) in app.levels().iter().enumerate() {
        if level.track == TrackKind::Study && !study_started {
            study_started = true;
            lines.push("-- The Study (Rust mastery lessons) --".to_string());
        }
        let cursor = if index == app.selected() { ">" } else { " " };
        lines.push(format!(
            "{cursor} {}. {} [{}] host: {} — {}",
            level.tag(),
            level.title,
            if level.built { "playable" } else { "designed" },
            level.host_name,
            level.source_system
        ));
    }
    lines.push("Pick a level: ↑/↓ then Enter, or type its tag (P1..P9, S1..S8).".to_string());
    if let Some(error) = app.last_error() {
        lines.push(format!("last error: {error}"));
    }
    bound(lines)
}

/// Level view: exercise presentation, the engine's evaluation
/// result, and live feedback state (the pass gate as the
/// engine reports it — a level that has not passed renders
/// NOT PASSED, never a softer word).
#[must_use]
pub fn level_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    let Some(session) = app.session() else {
        return bound(vec![
            "No level is open.".to_string(),
            "Go to the Menu (m) and pick a level.".to_string(),
        ]);
    };
    let mut lines = vec![format!(
        "{} — {} · host {} ({})",
        session.level.tag(),
        session.level.title,
        session.level.host_name,
        session.level.host_sketch
    )];
    let evaluation = match app.evaluation() {
        Evaluation::NotStarted => "NOT STARTED",
        Evaluation::NotPassed => "NOT PASSED",
        Evaluation::Passed => "PASSED",
    };
    lines.push(format!("evaluation: {evaluation}"));
    if let Some(narration) = app.last_narration() {
        lines.push(format!("last result: {narration}"));
    }
    if let Some(error) = app.last_error() {
        lines.push(format!("last error: {error}"));
    }
    lines.push("--- engine panel ---".to_string());
    for line in session.panel.lines() {
        lines.push(line.to_string());
    }
    lines.push("--- input ---".to_string());
    let verbs: Vec<String> = session
        .commands
        .iter()
        .map(|c| {
            if c.args.is_empty() {
                c.verb.clone()
            } else {
                format!("{} {}", c.verb, c.args)
            }
        })
        .collect();
    lines.push(format!("commands: {}", verbs.join(" · ")));
    lines.push(format!("> {}", app.input()));
    bound(lines)
}

/// Log/Live: the bounded event view (facade events + session
/// events, oldest first, newest last).
#[must_use]
pub fn log_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    let mut lines = vec!["Log / Live — session events".to_string()];
    if app.log().is_empty() {
        lines.push("(no events yet)".to_string());
    }
    for line in app.log() {
        lines.push(line.clone());
    }
    bound(lines)
}

/// Fleet: this member's declared trigger rules. Empty by
/// design at rung 1 — see [`FLEET_RULES_EMPTY_REASON`].
#[must_use]
pub fn fleet_lines<F>(app: &App<F>) -> Vec<String>
where
    F: crate::facade::HandsOnFacade,
{
    let mut lines = vec![
        "Fleet / MCP".to_string(),
        "member: Hands-On (ntranch/nsfw lane)".to_string(),
        format!("trigger rules: 0 — {FLEET_RULES_EMPTY_REASON}"),
        "audit log: (empty — no rules, nothing fires)".to_string(),
    ];
    if let Some(status) = app.status() {
        lines.push(format!(
            "engine reachability: {}",
            if status.available { "up" } else { "down" }
        ));
    }
    bound(lines)
}
