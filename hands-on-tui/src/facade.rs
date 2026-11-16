//! The narrow engine surface the TUI drives.
//!
//! [`HandsOnFacade`] exposes exactly what the screens need:
//! engine status, the level registry, opening a level, and
//! applying one exercise verb. Two implementations exist:
//! [`RealFacade`] over the `hands-on` library (the same calls
//! the line-mode bin makes) and [`FakeFacade`], an in-memory
//! scripted fake that records calls and can simulate an
//! unavailable/dying engine — every test programs against it.

use std::collections::VecDeque;
use std::fmt;

use hands_on::exercise::open_exercise;
use hands_on::feedback::FeedbackEngine;
use hands_on::level::{Level as _, MilkingLevel, Track};
use milking_core::affordance::Action;
use milking_core::sim::{Config, Hand, InputEvent};

use crate::{LOG_LINES_MAX, truncate_chars};

/// Which curriculum track a level belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackKind {
    /// Playroom levels P1..P9.
    Playroom,
    /// Study lessons S1..S8.
    Study,
}

impl TrackKind {
    /// One-letter code used in level tags (`P` / `S`).
    #[must_use]
    pub fn code(self) -> char {
        match self {
            TrackKind::Playroom => 'P',
            TrackKind::Study => 'S',
        }
    }

    /// Human-readable track name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TrackKind::Playroom => "Playroom",
            TrackKind::Study => "Study",
        }
    }

    /// Parse a level tag such as `P2`, `s1`, or a bare number
    /// (bare numbers are Playroom, mirroring the line-mode bin).
    ///
    /// # Errors
    /// Returns [`FacadeError::BadSelection`] for anything that is
    /// not a P/S tag with an id in `1..=9` / `1..=8`.
    pub fn parse_tag(tag: &str) -> Result<(TrackKind, u8), FacadeError> {
        let tag = tag.trim();
        if tag.is_empty() || tag.len() > 3 {
            return Err(FacadeError::BadSelection(tag.to_string()));
        }
        let (track, digits) = match tag.chars().next() {
            Some('P' | 'p') => (TrackKind::Playroom, &tag[1..]),
            Some('S' | 's') => (TrackKind::Study, &tag[1..]),
            Some(c) if c.is_ascii_digit() => (TrackKind::Playroom, tag),
            _ => return Err(FacadeError::BadSelection(tag.to_string())),
        };
        let id: u8 = digits
            .parse()
            .map_err(|_| FacadeError::BadSelection(tag.to_string()))?;
        let max = match track {
            TrackKind::Playroom => 9,
            TrackKind::Study => 8,
        };
        if id == 0 || id > max {
            return Err(FacadeError::BadSelection(tag.to_string()));
        }
        Ok((track, id))
    }

    fn to_engine(self) -> Track {
        match self {
            TrackKind::Playroom => Track::Playroom,
            TrackKind::Study => Track::Study,
        }
    }

    fn from_engine(track: Track) -> Self {
        match track {
            Track::Playroom => TrackKind::Playroom,
            Track::Study => TrackKind::Study,
        }
    }
}

/// Static description of one level, as the menu renders it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LevelInfo {
    /// Track the level sits on.
    pub track: TrackKind,
    /// Level number within its track (1-based).
    pub id: u8,
    /// Display title.
    pub title: String,
    /// Host name (presentation exactly as the engine names her).
    pub host_name: String,
    /// Host one-line sketch, as the engine renders it.
    pub host_sketch: String,
    /// The codified source system this level teaches.
    pub source_system: String,
    /// Whether an engine exists for this level.
    pub built: bool,
}

impl LevelInfo {
    /// Tag like `P2` / `S1`.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("{}{}", self.track.code(), self.id)
    }
}

/// One verb a level session accepts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandInfo {
    /// The verb forwarded to the engine.
    pub verb: String,
    /// Label text for shells.
    pub label: String,
    /// Argument hint (empty when none).
    pub args: String,
}

/// A snapshot of an open level session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionView {
    /// The open level.
    pub level: LevelInfo,
    /// Verbs this session accepts, in shell order.
    pub commands: Vec<CommandInfo>,
    /// The engine's full text panel for this level.
    pub panel: String,
    /// The level's pass gate, mechanically, right now.
    pub passed: bool,
}

/// The outcome of applying one verb to the open session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApplyResult {
    /// Narration lines the engine returned for the verb.
    pub narration: String,
    /// The engine's full text panel after the verb.
    pub panel: String,
    /// The level's pass gate after the verb.
    pub passed: bool,
}

/// Engine status for the Overview screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EngineStatus {
    /// Member name.
    pub name: String,
    /// This front end's version.
    pub version: String,
    /// Total registered levels across both tracks.
    pub level_count: usize,
    /// Registered levels with a built engine.
    pub built_count: usize,
    /// Whether the engine answered at all.
    pub available: bool,
    /// One-line detail (profile/gate note).
    pub detail: String,
}

/// Typed facade failures. Never a panic, never a bare string
/// from the engine boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FacadeError {
    /// The engine is unavailable or died mid-call.
    Unavailable(String),
    /// The level is registered but has no built engine.
    NotBuilt {
        /// Track of the requested level.
        track: TrackKind,
        /// Id of the requested level.
        id: u8,
    },
    /// No level session is open.
    NoSession,
    /// A level tag that does not parse or is out of range.
    BadSelection(String),
    /// Input exceeded a named bound.
    InputTooLong {
        /// Bytes seen.
        bytes: usize,
        /// Byte bound that was exceeded.
        max: usize,
    },
}

impl fmt::Display for FacadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FacadeError::Unavailable(why) => write!(f, "engine unavailable: {why}"),
            FacadeError::NotBuilt { track, id } => {
                write!(f, "{}{} is designed, not built yet", track.code(), id)
            }
            FacadeError::NoSession => write!(f, "no level is open"),
            FacadeError::BadSelection(tag) => write!(f, "unknown selection: {tag}"),
            FacadeError::InputTooLong { bytes, max } => {
                write!(f, "input too long: {bytes} bytes (max {max})")
            }
        }
    }
}

impl std::error::Error for FacadeError {}

/// The operations the TUI screens need from the engine.
pub trait HandsOnFacade {
    /// Engine status for the Overview screen.
    ///
    /// # Errors
    /// [`FacadeError::Unavailable`] when the engine cannot answer.
    fn status(&mut self) -> Result<EngineStatus, FacadeError>;

    /// The full level registry (Playroom P1..P9, Study S1..S8).
    ///
    /// # Errors
    /// [`FacadeError::Unavailable`] when the engine cannot answer.
    fn levels(&mut self) -> Result<Vec<LevelInfo>, FacadeError>;

    /// Open one level's session, replacing any open session.
    ///
    /// # Errors
    /// [`FacadeError::NotBuilt`] for a designed-only level and
    /// [`FacadeError::Unavailable`] when the engine cannot answer.
    fn open(&mut self, track: TrackKind, id: u8) -> Result<SessionView, FacadeError>;

    /// Apply one verb (with its arguments) to the open session.
    ///
    /// # Errors
    /// [`FacadeError::NoSession`] when no level is open and
    /// [`FacadeError::Unavailable`] when the engine dies mid-call.
    fn apply(&mut self, verb: &str, args: &[&str]) -> Result<ApplyResult, FacadeError>;

    /// Close the open session, if any.
    fn close(&mut self);

    /// The most recent facade log lines, oldest first.
    fn log_tail(&self, count: usize) -> Vec<String>;
}

fn level_info(d: &hands_on::level::LevelDescriptor) -> LevelInfo {
    LevelInfo {
        track: TrackKind::from_engine(d.track),
        id: d.id,
        title: d.title.to_string(),
        host_name: d.host.name.to_string(),
        host_sketch: d.host.sketch.to_string(),
        source_system: d.source_system.to_string(),
        built: d.built,
    }
}

/// P1's bespoke core loop behind the same session shape the
/// exercise boundary gives every other level. Deterministic:
/// each squeeze is fed on an ideal-beat logical tick the
/// session owns — no wall clock, exactly as the library's
/// determinism contract requires front ends to arrange.
struct P1Session {
    engine: FeedbackEngine,
    cfg: Config,
    tick: u64,
    descriptor: hands_on::level::LevelDescriptor,
}

impl P1Session {
    fn new() -> Self {
        let level = MilkingLevel::new();
        let descriptor = *level.descriptor();
        Self {
            engine: FeedbackEngine::new(descriptor.host, Config::default()),
            cfg: Config::default(),
            tick: 0,
            descriptor,
        }
    }

    fn commands() -> Vec<CommandInfo> {
        ["f", "j", "F", "J", "b", "c", "s", "w", "d"]
            .iter()
            .map(|verb| CommandInfo {
                verb: (*verb).to_string(),
                label: (*verb).to_string(),
                args: String::new(),
            })
            .collect()
    }

    fn view(&self) -> SessionView {
        SessionView {
            level: level_info(&self.descriptor),
            commands: Self::commands(),
            panel: self.engine.render(&self.cfg),
            passed: self.engine.snapshot().won,
        }
    }

    fn apply(&mut self, verb: &str) -> ApplyResult {
        let log_before = self.engine.log_tail(usize::MAX).len();
        let tick = self.tick;
        match verb {
            "f" | "j" | "F" | "J" | "b" => {
                let (hand, pressure) = match verb {
                    "f" => (Hand::Left, 700),
                    "j" => (Hand::Right, 700),
                    "F" => (Hand::Left, 950),
                    "J" => (Hand::Right, 950),
                    _ => (Hand::Both, 700),
                };
                let _ = self.engine.feed(InputEvent::Squeeze {
                    tick,
                    hand,
                    pressure,
                });
                self.tick = tick + self.cfg.ideal_interval_ticks;
            }
            "c" | "s" => {
                let action = if verb == "c" {
                    Action::Caress
                } else {
                    Action::Spank
                };
                let _ = self.engine.feed(InputEvent::Side { tick, action });
                self.tick = tick + self.cfg.ideal_interval_ticks;
            }
            "w" => {
                let next = tick + self.cfg.ideal_interval_ticks;
                self.engine.sim_mut().advance_to(next);
                self.tick = next;
            }
            "d" => {}
            _ => {
                return ApplyResult {
                    narration: format!("unknown command: {verb}"),
                    panel: self.engine.render(&self.cfg),
                    passed: self.engine.snapshot().won,
                };
            }
        }
        let tail = self.engine.log_tail(usize::MAX);
        let narration = tail[log_before.min(tail.len())..].join("\n");
        ApplyResult {
            narration,
            panel: self.engine.render(&self.cfg),
            passed: self.engine.snapshot().won,
        }
    }
}

/// An open session: either the P1 core loop or a boundary exercise.
enum Session {
    P1(Box<P1Session>),
    Exercise(Box<dyn hands_on::exercise::Exercise>),
}

impl Session {
    fn view(&self) -> SessionView {
        match self {
            Session::P1(p1) => p1.view(),
            Session::Exercise(ex) => {
                let d = ex.descriptor();
                SessionView {
                    level: level_info(d),
                    commands: ex
                        .commands()
                        .iter()
                        .map(|c| CommandInfo {
                            verb: c.verb.to_string(),
                            label: c.label.to_string(),
                            args: c.args.to_string(),
                        })
                        .collect(),
                    panel: ex.render(),
                    passed: ex.passed(),
                }
            }
        }
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> ApplyResult {
        match self {
            Session::P1(p1) => p1.apply(verb),
            Session::Exercise(ex) => ApplyResult {
                narration: ex.apply(verb, args),
                panel: ex.render(),
                passed: ex.passed(),
            },
        }
    }
}

/// The real facade: the `hands-on` library, called exactly as
/// the line-mode bin calls it.
#[derive(Default)]
pub struct RealFacade {
    session: Option<Session>,
    log: VecDeque<String>,
}

impl RealFacade {
    /// A facade with no open session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn push_log(&mut self, line: String) {
        if self.log.len() >= LOG_LINES_MAX {
            self.log.pop_front();
        }
        self.log
            .push_back(truncate_chars(&line, crate::LINE_CHARS_MAX));
    }
}

impl HandsOnFacade for RealFacade {
    fn status(&mut self) -> Result<EngineStatus, FacadeError> {
        let levels = hands_on::level::registry();
        let built = levels.iter().filter(|l| l.built).count();
        Ok(EngineStatus {
            name: "Hands-On".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            level_count: levels.len(),
            built_count: built,
            available: true,
            detail: "feedback engine: fake-haptics readout only; no device path in this crate"
                .to_string(),
        })
    }

    fn levels(&mut self) -> Result<Vec<LevelInfo>, FacadeError> {
        Ok(hands_on::level::registry().iter().map(level_info).collect())
    }

    fn open(&mut self, track: TrackKind, id: u8) -> Result<SessionView, FacadeError> {
        let session = if track == TrackKind::Playroom && id == 1 {
            Session::P1(Box::new(P1Session::new()))
        } else {
            match open_exercise(track.to_engine(), id) {
                Some(ex) => Session::Exercise(ex),
                None => return Err(FacadeError::NotBuilt { track, id }),
            }
        };
        let view = session.view();
        self.push_log(format!("opened {}{}", track.code(), id));
        self.session = Some(session);
        Ok(view)
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> Result<ApplyResult, FacadeError> {
        let session = self.session.as_mut().ok_or(FacadeError::NoSession)?;
        let result = session.apply(verb, args);
        let narration = truncate_chars(&result.narration, crate::NARRATION_CHARS_MAX);
        self.push_log(narration.clone());
        Ok(ApplyResult {
            narration,
            ..result
        })
    }

    fn close(&mut self) {
        self.session = None;
    }

    fn log_tail(&self, count: usize) -> Vec<String> {
        let start = self.log.len().saturating_sub(count);
        self.log.iter().skip(start).cloned().collect()
    }
}

/// An in-memory [`HandsOnFacade`] for tests: scripted levels and
/// apply results, recorded calls, and a switchable outage so
/// tests can kill the engine before or during a session.
#[derive(Debug, Default)]
pub struct FakeFacade {
    /// Levels returned by [`FakeFacade::levels`].
    pub levels_result: Vec<LevelInfo>,
    /// Panel text for any opened session.
    pub panel: String,
    /// Scripted apply results, consumed in order; when empty,
    /// `apply` echoes the verb with `passed_flag`.
    pub apply_script: VecDeque<ApplyResult>,
    /// Pass flag for unscripted applies.
    pub passed_flag: bool,
    /// When true, every call fails as unavailable (a dead engine).
    pub unavailable: bool,
    /// Reason carried by the unavailable error.
    pub unavailable_reason: String,
    /// Opens requested, in order.
    pub opened: Vec<(TrackKind, u8)>,
    /// Verbs applied, in order (`verb arg1 arg2`).
    pub applied: Vec<String>,
    /// Whether a session is currently open in the fake.
    pub session_open: bool,
}

impl FakeFacade {
    /// A fake with two built levels (P1, S1) and one designed
    /// level (P9 flagged unbuilt in data is left to callers).
    #[must_use]
    pub fn demo() -> Self {
        let mk = |track: TrackKind, id: u8, title: &str, host: &str| LevelInfo {
            track,
            id,
            title: title.to_string(),
            host_name: host.to_string(),
            host_sketch: "fake host".to_string(),
            source_system: "fake system".to_string(),
            built: true,
        };
        Self {
            levels_result: vec![
                mk(TrackKind::Playroom, 1, "First Milking", "Betsy"),
                mk(TrackKind::Playroom, 2, "Fixed-Step Rhythm", "Sable"),
                mk(TrackKind::Study, 1, "Own the Puppet", "Petra"),
            ],
            panel: "fake panel".to_string(),
            unavailable_reason: "fake engine stopped".to_string(),
            ..Self::default()
        }
    }

    fn guard(&self) -> Result<(), FacadeError> {
        if self.unavailable {
            return Err(FacadeError::Unavailable(self.unavailable_reason.clone()));
        }
        Ok(())
    }
}

impl HandsOnFacade for FakeFacade {
    fn status(&mut self) -> Result<EngineStatus, FacadeError> {
        self.guard()?;
        Ok(EngineStatus {
            name: "Hands-On".to_string(),
            version: "fake".to_string(),
            level_count: self.levels_result.len(),
            built_count: self.levels_result.iter().filter(|l| l.built).count(),
            available: true,
            detail: "fake engine".to_string(),
        })
    }

    fn levels(&mut self) -> Result<Vec<LevelInfo>, FacadeError> {
        self.guard()?;
        Ok(self.levels_result.clone())
    }

    fn open(&mut self, track: TrackKind, id: u8) -> Result<SessionView, FacadeError> {
        self.guard()?;
        self.opened.push((track, id));
        let level = self
            .levels_result
            .iter()
            .find(|l| l.track == track && l.id == id)
            .cloned()
            .ok_or(FacadeError::NotBuilt { track, id })?;
        if !level.built {
            return Err(FacadeError::NotBuilt { track, id });
        }
        self.session_open = true;
        Ok(SessionView {
            level,
            commands: vec![CommandInfo {
                verb: "hit".to_string(),
                label: "hit".to_string(),
                args: String::new(),
            }],
            panel: self.panel.clone(),
            passed: false,
        })
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> Result<ApplyResult, FacadeError> {
        self.guard()?;
        if !self.session_open {
            return Err(FacadeError::NoSession);
        }
        let mut record = verb.to_string();
        for arg in args {
            record.push(' ');
            record.push_str(arg);
        }
        self.applied.push(record);
        if let Some(scripted) = self.apply_script.pop_front() {
            return Ok(scripted);
        }
        Ok(ApplyResult {
            narration: format!("applied {verb}"),
            panel: self.panel.clone(),
            passed: self.passed_flag,
        })
    }

    fn close(&mut self) {
        self.session_open = false;
    }

    fn log_tail(&self, _count: usize) -> Vec<String> {
        self.applied.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_registry_mirrors_the_engine_menu_model() {
        let mut facade = RealFacade::new();
        let levels = facade.levels().expect("registry loads");
        assert_eq!(levels.len(), 17, "P1..P9 + S1..S8");
        let playroom: Vec<u8> = levels
            .iter()
            .filter(|l| l.track == TrackKind::Playroom)
            .map(|l| l.id)
            .collect();
        let study: Vec<u8> = levels
            .iter()
            .filter(|l| l.track == TrackKind::Study)
            .map(|l| l.id)
            .collect();
        assert_eq!(playroom, vec![1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(study, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(levels[0].host_name, "Betsy");
        let status = facade.status().expect("status loads");
        assert_eq!(status.level_count, 17);
        assert_eq!(status.built_count, 17);
    }

    #[test]
    fn real_open_and_apply_p2() {
        let mut facade = RealFacade::new();
        let view = facade.open(TrackKind::Playroom, 2).expect("P2 opens");
        assert!(!view.passed, "P2 must not start passed");
        assert!(!view.commands.is_empty());
        let verb = view.commands[0].verb.clone();
        let result = facade.apply(&verb, &[]).expect("verb applies");
        assert!(!result.panel.is_empty());
    }

    #[test]
    fn real_p1_session_feeds_the_feedback_engine() {
        let mut facade = RealFacade::new();
        let view = facade.open(TrackKind::Playroom, 1).expect("P1 opens");
        assert!(view.panel.contains("Betsy"), "{}", view.panel);
        let result = facade.apply("f", &[]).expect("squeeze applies");
        assert!(!result.narration.is_empty() || !result.panel.is_empty());
    }

    #[test]
    fn real_apply_without_session_is_typed_error() {
        let mut facade = RealFacade::new();
        assert_eq!(facade.apply("hit", &[]), Err(FacadeError::NoSession));
    }

    #[test]
    fn parse_tag_bounds() {
        assert_eq!(TrackKind::parse_tag("P9"), Ok((TrackKind::Playroom, 9)));
        assert_eq!(TrackKind::parse_tag("s8"), Ok((TrackKind::Study, 8)));
        assert!(TrackKind::parse_tag("P10").is_err());
        assert!(TrackKind::parse_tag("S0").is_err());
        assert!(TrackKind::parse_tag("").is_err());
        assert!(TrackKind::parse_tag("P9999").is_err());
    }
}
