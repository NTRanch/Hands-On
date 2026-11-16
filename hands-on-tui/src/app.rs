//! The screen state machine, the key/event handling, and the
//! line mode — all over one shared execute path.
//!
//! [`App::dispatch`] is the single execute path: the full-screen
//! ratatui loop translates keys into [`Command`]s and the
//! non-TTY line mode parses lines into the same [`Command`]s,
//! so a scripted line session and an interactive session drive
//! identical state transitions (the phlow precedent).

use std::collections::{HashSet, VecDeque};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::facade::{
    ApplyResult, EngineStatus, FacadeError, HandsOnFacade, LevelInfo, SessionView, TrackKind,
};
use crate::{ARGS_MAX, INPUT_BYTES_MAX, LOG_LINES_MAX, NARRATION_CHARS_MAX, truncate_chars};

/// The screens of rung 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Screen {
    /// Member status + level completion state.
    Overview,
    /// Track/host selection (Playroom P1..P9, Study S1..S8).
    Menu,
    /// One open level: presentation, input, evaluation.
    Level,
    /// Bounded live event log.
    Log,
    /// Fleet panel: trigger rules (empty by design at rung 1).
    Fleet,
}

impl Screen {
    /// Title used for the panel frame.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Screen::Overview => "Overview",
            Screen::Menu => "Menu — tracks & hosts",
            Screen::Level => "Level",
            Screen::Log => "Log / Live",
            Screen::Fleet => "Fleet / MCP",
        }
    }
}

/// The engine's evaluation result for the open level, honestly:
/// a level that was attempted and has not passed is
/// [`Evaluation::NotPassed`] — it never renders as passed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evaluation {
    /// No verb applied yet in this session.
    NotStarted,
    /// Verbs applied; the engine's pass gate is still false.
    NotPassed,
    /// The engine's pass gate is true.
    Passed,
}

/// One parsed command — the shared vocabulary of both modes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    /// Show the Overview screen.
    ShowOverview,
    /// Show the Menu screen.
    ShowMenu,
    /// Show the Log screen.
    ShowLog,
    /// Show the Fleet screen.
    ShowFleet,
    /// Open a level by track + id.
    Open {
        /// Track of the level.
        track: TrackKind,
        /// Id within the track.
        id: u8,
    },
    /// Apply a verb to the open level.
    Apply {
        /// The verb.
        verb: String,
        /// Its arguments.
        args: Vec<String>,
    },
    /// Close the open level and return to the Menu.
    CloseLevel,
    /// Move the menu selection by a signed delta (bounded).
    MoveSelection {
        /// Signed row delta.
        delta: i32,
    },
    /// Quit.
    Quit,
    /// Print help text.
    Help,
}

/// Application state over a facade `F`.
pub struct App<F: HandsOnFacade> {
    facade: F,
    status: Option<EngineStatus>,
    levels: Vec<LevelInfo>,
    completed: HashSet<String>,
    screen: Screen,
    selected: usize,
    session: Option<SessionView>,
    evaluation: Evaluation,
    input: String,
    log: VecDeque<String>,
    last_narration: Option<String>,
    last_error: Option<String>,
    quit: bool,
}

impl<F: HandsOnFacade> App<F> {
    /// Build the app, loading status and the registry. An
    /// unavailable engine is a recorded error state, not a
    /// panic: the Overview renders it and commands keep
    /// answering honestly.
    pub fn new(mut facade: F) -> Self {
        let status_result = facade.status();
        let levels_result = facade.levels();
        let mut app = Self {
            facade,
            status: None,
            levels: Vec::new(),
            completed: HashSet::new(),
            screen: Screen::Overview,
            selected: 0,
            session: None,
            evaluation: Evaluation::NotStarted,
            input: String::new(),
            log: VecDeque::new(),
            last_narration: None,
            last_error: None,
            quit: false,
        };
        match status_result {
            Ok(status) => app.status = Some(status),
            Err(error) => app.record_error(&error),
        }
        match levels_result {
            Ok(levels) => app.levels = levels,
            Err(error) => app.record_error(&error),
        }
        app.push_log("hands-on-tui started".to_string());
        app
    }

    /// The facade (tests inspect the fake through this).
    #[must_use]
    pub fn facade(&self) -> &F {
        &self.facade
    }

    /// Mutable facade access (tests kill the fake mid-session).
    pub fn facade_mut(&mut self) -> &mut F {
        &mut self.facade
    }

    /// Active screen.
    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Engine status, if it ever answered.
    #[must_use]
    pub fn status(&self) -> Option<&EngineStatus> {
        self.status.as_ref()
    }

    /// Loaded registry rows, in registry order.
    #[must_use]
    pub fn levels(&self) -> &[LevelInfo] {
        &self.levels
    }

    /// Menu selection index (bounded to the registry size).
    #[must_use]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The open level session, if any.
    #[must_use]
    pub fn session(&self) -> Option<&SessionView> {
        self.session.as_ref()
    }

    /// Evaluation state of the open session.
    #[must_use]
    pub fn evaluation(&self) -> Evaluation {
        self.evaluation
    }

    /// Current level-input line being typed (full-screen mode).
    #[must_use]
    pub fn input(&self) -> &str {
        &self.input
    }

    /// Retained log lines, oldest first.
    #[must_use]
    pub fn log(&self) -> &VecDeque<String> {
        &self.log
    }

    /// Narration of the most recent applied verb.
    #[must_use]
    pub fn last_narration(&self) -> Option<&str> {
        self.last_narration.as_deref()
    }

    /// Most recent error, rendered on Overview/Menu/Level.
    #[must_use]
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Whether a quit was requested.
    #[must_use]
    pub fn should_quit(&self) -> bool {
        self.quit
    }

    /// Whether the level with `tag` (e.g. `P2`) has passed in
    /// this TUI session.
    #[must_use]
    pub fn is_completed(&self, tag: &str) -> bool {
        self.completed.contains(tag)
    }

    fn record_error(&mut self, error: &FacadeError) {
        let text = error.to_string();
        self.last_error = Some(text.clone());
        self.push_log(format!("error: {text}"));
    }

    fn push_log(&mut self, line: String) {
        if self.log.len() >= LOG_LINES_MAX {
            self.log.pop_front();
        }
        self.log
            .push_back(truncate_chars(&line, crate::LINE_CHARS_MAX));
    }

    /// The shared execute path. Returns a one-to-several-line
    /// text answer (line mode prints it; the full-screen loop
    /// ignores it beyond state).
    pub fn dispatch(&mut self, command: Command) -> String {
        match command {
            Command::ShowOverview => {
                self.screen = Screen::Overview;
                "overview".to_string()
            }
            Command::ShowMenu => {
                self.screen = Screen::Menu;
                "menu".to_string()
            }
            Command::ShowLog => {
                self.screen = Screen::Log;
                "log".to_string()
            }
            Command::ShowFleet => {
                self.screen = Screen::Fleet;
                "fleet".to_string()
            }
            Command::MoveSelection { delta } => self.move_selection(delta),
            Command::Open { track, id } => self.open_level(track, id),
            Command::Apply { verb, args } => self.apply_verb(&verb, &args),
            Command::CloseLevel => {
                self.facade.close();
                self.session = None;
                self.evaluation = Evaluation::NotStarted;
                self.screen = Screen::Menu;
                "closed; back to menu".to_string()
            }
            Command::Quit => {
                self.quit = true;
                "bye".to_string()
            }
            Command::Help => help_text().to_string(),
        }
    }

    fn move_selection(&mut self, delta: i32) -> String {
        if self.levels.is_empty() {
            self.selected = 0;
            return "no levels loaded".to_string();
        }
        let last = self.levels.len() - 1;
        let next = i64::from(self.selected as i32) + i64::from(delta);
        self.selected = next.clamp(0, last as i64) as usize;
        format!("selected {}", self.levels[self.selected].tag())
    }

    fn open_level(&mut self, track: TrackKind, id: u8) -> String {
        match self.facade.open(track, id) {
            Ok(view) => {
                if let Some(index) = self
                    .levels
                    .iter()
                    .position(|l| l.track == track && l.id == id)
                {
                    self.selected = index;
                }
                let tag = view.level.tag();
                self.evaluation = if view.passed {
                    Evaluation::Passed
                } else {
                    Evaluation::NotStarted
                };
                if view.passed {
                    self.completed.insert(tag.clone());
                }
                self.session = Some(view);
                self.screen = Screen::Level;
                self.last_error = None;
                self.push_log(format!("opened {tag}"));
                format!("opened {tag}")
            }
            Err(error) => {
                self.record_error(&error);
                error.to_string()
            }
        }
    }

    fn apply_verb(&mut self, verb: &str, args: &[String]) -> String {
        if verb.len() > INPUT_BYTES_MAX {
            let error = FacadeError::InputTooLong {
                bytes: verb.len(),
                max: INPUT_BYTES_MAX,
            };
            self.record_error(&error);
            return error.to_string();
        }
        if args.len() > ARGS_MAX {
            let error = FacadeError::InputTooLong {
                bytes: args.len(),
                max: ARGS_MAX,
            };
            self.record_error(&error);
            return error.to_string();
        }
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        match self.facade.apply(verb, &arg_refs) {
            Ok(result) => self.apply_ok(result),
            Err(error) => {
                // Engine death mid-session: surface it, keep the
                // session view (its last panel) on screen, and
                // never mark anything passed on a failed call.
                self.record_error(&error);
                error.to_string()
            }
        }
    }

    fn apply_ok(&mut self, result: ApplyResult) -> String {
        let narration = truncate_chars(&result.narration, NARRATION_CHARS_MAX);
        self.last_narration = Some(narration.clone());
        self.push_log(narration.clone());
        self.evaluation = if result.passed {
            Evaluation::Passed
        } else {
            Evaluation::NotPassed
        };
        if let Some(session) = self.session.as_mut() {
            session.panel = result.panel;
            session.passed = result.passed;
            if result.passed {
                let tag = session.level.tag();
                self.completed.insert(tag);
            }
        }
        narration
    }

    /// Open the currently selected menu row.
    pub fn open_selected(&mut self) -> String {
        let Some(level) = self.levels.get(self.selected) else {
            return "no levels loaded".to_string();
        };
        let (track, id) = (level.track, level.id);
        self.dispatch(Command::Open { track, id })
    }

    /// Translate one full-screen key into state changes.
    /// Returns a short answer string (usually ignored by the
    /// ratatui loop, handy in tests).
    pub fn handle_key(&mut self, key: KeyEvent) -> String {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return self.dispatch(Command::Quit);
        }
        match self.screen {
            Screen::Level => self.handle_level_key(key),
            _ => self.handle_nav_key(key),
        }
    }

    fn handle_nav_key(&mut self, key: KeyEvent) -> String {
        match key.code {
            KeyCode::Char('q') => self.dispatch(Command::Quit),
            KeyCode::Char('o') => self.dispatch(Command::ShowOverview),
            KeyCode::Char('m') => self.dispatch(Command::ShowMenu),
            KeyCode::Char('l') => self.dispatch(Command::ShowLog),
            KeyCode::Char('f') => self.dispatch(Command::ShowFleet),
            KeyCode::Up => self.dispatch(Command::MoveSelection { delta: -1 }),
            KeyCode::Down => self.dispatch(Command::MoveSelection { delta: 1 }),
            KeyCode::Enter if self.screen == Screen::Menu => self.open_selected(),
            _ => String::new(),
        }
    }

    fn handle_level_key(&mut self, key: KeyEvent) -> String {
        match key.code {
            KeyCode::Esc => self.dispatch(Command::CloseLevel),
            KeyCode::Backspace => {
                self.input.pop();
                String::new()
            }
            KeyCode::Enter => {
                let line = std::mem::take(&mut self.input);
                self.execute_line(&line)
            }
            KeyCode::Char(c) => {
                if self.input.len() < INPUT_BYTES_MAX {
                    self.input.push(c);
                }
                String::new()
            }
            _ => String::new(),
        }
    }

    /// Parse and execute one line-mode line through the shared
    /// execute path. Input is bounded before parsing.
    pub fn execute_line(&mut self, line: &str) -> String {
        if line.len() > INPUT_BYTES_MAX {
            let error = FacadeError::InputTooLong {
                bytes: line.len(),
                max: INPUT_BYTES_MAX,
            };
            self.record_error(&error);
            return error.to_string();
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        match trimmed {
            "overview" => return self.dispatch(Command::ShowOverview),
            "menu" if self.screen != Screen::Level => {
                return self.dispatch(Command::ShowMenu);
            }
            "log" => return self.dispatch(Command::ShowLog),
            "fleet" => return self.dispatch(Command::ShowFleet),
            "help" => return self.dispatch(Command::Help),
            "quit" | "q" if self.screen != Screen::Level => {
                return self.dispatch(Command::Quit);
            }
            _ => {}
        }
        if self.screen == Screen::Level {
            if trimmed == "menu" || trimmed == "q" {
                return self.dispatch(Command::CloseLevel);
            }
            let mut parts = trimmed.split_whitespace();
            let verb = parts.next().unwrap_or_default().to_string();
            let args: Vec<String> = parts.map(ToString::to_string).collect();
            if args.len() > ARGS_MAX {
                let error = FacadeError::InputTooLong {
                    bytes: args.len(),
                    max: ARGS_MAX,
                };
                self.record_error(&error);
                return error.to_string();
            }
            return self.dispatch(Command::Apply { verb, args });
        }
        // Outside a level, a level tag opens that level.
        if let Ok((track, id)) = TrackKind::parse_tag(trimmed) {
            return self.dispatch(Command::Open { track, id });
        }
        if let Some(rest) = trimmed.strip_prefix("open ") {
            return match TrackKind::parse_tag(rest) {
                Ok((track, id)) => self.dispatch(Command::Open { track, id }),
                Err(error) => {
                    self.record_error(&error);
                    error.to_string()
                }
            };
        }
        format!("unknown command: {trimmed} (try: help)")
    }
}

/// Line-mode help: the command vocabulary of the shared path.
#[must_use]
pub fn help_text() -> &'static str {
    "commands: overview · menu · log · fleet · open P2|S1 · P2 · S1 · \
     (in a level: <verb> [args…], menu/q to leave) · help · quit"
}

/// Run the non-TTY line mode over any line iterator: one line
/// in, the dispatch answer plus the active screen's text out.
/// Shares [`App::dispatch`] with the full-screen loop.
pub fn run_line_mode<F, I>(app: &mut App<F>, lines: I, out: &mut String)
where
    F: HandsOnFacade,
    I: Iterator<Item = String>,
{
    for line in lines {
        let answer = app.execute_line(&line);
        if !answer.is_empty() {
            out.push_str(&answer);
            out.push('\n');
        }
        if app.should_quit() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facade::{ApplyResult, FakeFacade};

    fn demo_app() -> App<FakeFacade> {
        App::new(FakeFacade::demo())
    }

    #[test]
    fn overview_loads_registry() {
        let app = demo_app();
        assert_eq!(app.screen(), Screen::Overview);
        assert_eq!(app.levels().len(), 3);
        assert!(app.status().is_some());
    }

    #[test]
    fn menu_selection_moves_and_clamps() {
        let mut app = demo_app();
        app.dispatch(Command::ShowMenu);
        assert_eq!(app.selected(), 0);
        app.dispatch(Command::MoveSelection { delta: 1 });
        assert_eq!(app.selected(), 1);
        // Adversarial: huge delta clamps to the last row.
        app.dispatch(Command::MoveSelection { delta: 99 });
        assert_eq!(app.selected(), 2);
        app.dispatch(Command::MoveSelection { delta: -99 });
        assert_eq!(app.selected(), 0);
    }

    #[test]
    fn open_level_transitions_to_level_screen() {
        let mut app = demo_app();
        let answer = app.execute_line("P2");
        assert_eq!(answer, "opened P2");
        assert_eq!(app.screen(), Screen::Level);
        assert_eq!(app.evaluation(), Evaluation::NotStarted);
        assert_eq!(app.facade().opened, vec![(TrackKind::Playroom, 2)]);
    }

    #[test]
    fn open_unbuilt_level_stays_off_level_screen() {
        let mut app = demo_app();
        let answer = app.execute_line("P9");
        assert!(answer.contains("not built"), "{answer}");
        assert_ne!(app.screen(), Screen::Level);
        assert!(app.last_error().is_some());
    }

    #[test]
    fn passed_apply_marks_passed_and_completed() {
        let mut fake = FakeFacade::demo();
        fake.passed_flag = true;
        let mut app = App::new(fake);
        app.execute_line("S1");
        let answer = app.execute_line("hit");
        assert_eq!(answer, "applied hit");
        assert_eq!(app.evaluation(), Evaluation::Passed);
        assert!(app.is_completed("S1"));
    }

    #[test]
    fn failed_apply_renders_not_passed_never_passed() {
        let mut fake = FakeFacade::demo();
        fake.apply_script.push_back(ApplyResult {
            narration: "closure FAIL (end 0.4 != start 0.0)".to_string(),
            panel: "fake panel after failure".to_string(),
            passed: false,
        });
        let mut app = App::new(fake);
        app.execute_line("P1");
        app.execute_line("hit");
        assert_eq!(app.evaluation(), Evaluation::NotPassed);
        assert!(!app.is_completed("P1"));
        let lines = crate::screens::level_lines(&app);
        assert!(
            lines.iter().any(|l| l == "evaluation: NOT PASSED"),
            "{lines:?}"
        );
        assert!(!lines.iter().any(|l| l == "evaluation: PASSED"));
    }

    #[test]
    fn oversized_input_is_rejected_not_panicked() {
        let mut app = demo_app();
        let big = "x".repeat(INPUT_BYTES_MAX + 1);
        let answer = app.execute_line(&big);
        assert!(answer.contains("input too long"), "{answer}");
        // Too many args inside a level is also bounded.
        app.execute_line("P1");
        let many = format!("hit {}", vec!["a"; ARGS_MAX + 1].join(" "));
        let answer = app.execute_line(&many);
        assert!(answer.contains("input too long"), "{answer}");
        assert!(app.facade().applied.is_empty());
    }

    #[test]
    fn malformed_selections_are_errors_not_panics() {
        let mut app = demo_app();
        for bad in ["P0", "P99", "S9", "X1", "", "open ", "open ZZZ"] {
            let answer = app.execute_line(bad);
            assert!(!answer.contains("panicked"), "{bad}: {answer}");
            assert_ne!(app.screen(), Screen::Level, "{bad}");
        }
    }

    #[test]
    fn unavailable_engine_at_start_is_an_honest_error_state() {
        let mut fake = FakeFacade::demo();
        fake.unavailable = true;
        let mut app = App::new(fake);
        assert!(app.levels().is_empty());
        assert!(app.last_error().is_some());
        let answer = app.execute_line("P1");
        assert!(answer.contains("engine unavailable"), "{answer}");
        assert_ne!(app.screen(), Screen::Level);
    }

    #[test]
    fn engine_death_mid_session_surfaces_and_never_passes() {
        let mut app = demo_app();
        app.execute_line("P2");
        app.facade_mut().unavailable = true;
        let answer = app.execute_line("hit");
        assert!(answer.contains("engine unavailable"), "{answer}");
        assert_eq!(app.evaluation(), Evaluation::NotStarted);
        assert!(!app.is_completed("P2"));
        // The session's last panel stays on screen.
        assert!(app.session().is_some());
    }

    #[test]
    fn apply_without_session_is_typed_error() {
        let mut app = demo_app();
        let answer = app.dispatch(Command::Apply {
            verb: "hit".to_string(),
            args: Vec::new(),
        });
        assert!(answer.contains("no level is open"), "{answer}");
    }

    #[test]
    fn log_is_bounded() {
        let mut app = demo_app();
        app.execute_line("P1");
        for _ in 0..(LOG_LINES_MAX + 40) {
            app.execute_line("hit");
        }
        assert!(app.log().len() <= LOG_LINES_MAX);
    }

    #[test]
    fn line_mode_shares_the_execute_path() {
        let mut app = demo_app();
        let mut out = String::new();
        run_line_mode(
            &mut app,
            vec!["menu".to_string(), "P2".to_string(), "hit".to_string()].into_iter(),
            &mut out,
        );
        assert_eq!(app.screen(), Screen::Level);
        assert_eq!(app.facade().applied, vec!["hit".to_string()]);
        assert!(out.contains("opened P2"), "{out}");
    }

    #[test]
    fn fleet_panel_shows_rules_empty_by_design() {
        let app = demo_app();
        let lines = crate::screens::fleet_lines(&app);
        let joined = lines.join("\n");
        assert!(joined.contains("trigger rules: 0"), "{joined}");
        assert!(joined.contains("Owner-gated"), "{joined}");
    }

    #[test]
    fn quit_via_line_mode() {
        let mut app = demo_app();
        app.execute_line("quit");
        assert!(app.should_quit());
    }
}
