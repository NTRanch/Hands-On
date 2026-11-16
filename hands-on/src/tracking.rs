//! S7 — Track the Performer: state machines & calibration.
//!
//! The Study's seventh lesson (Rust Book ch. 6, 19, and the
//! 2024 let chains; CAST host Odette, the watcher in the
//! booth). The exercise is the live-mode tracking state
//! machine: five states — Lost, Searching, Locked,
//! Calibrating, Tracking — and the player writes its
//! transition table by answering eight (state, event) pairs.
//! The discipline is exhaustiveness: a transition the table
//! does not name is a pattern the compiler rejects, so every
//! pair has exactly one true next state, and Odette's booth
//! view is the state diagram, live — exhaustiveness reads as
//! her composure.
//!
//! The eight pairs are the machine's whole reachable
//! frontier from a cold start: find the signal, lock, ask
//! for calibration, finish it, track — and lose the performer
//! two different ways, because occlusion and signal loss are
//! different events with different recoveries.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// The tracking states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    /// No signal, no performer.
    Lost,
    /// Looking for the signal.
    Searching,
    /// Signal held, not yet tracking.
    Locked,
    /// Calibrating against the performer.
    Calibrating,
    /// Tracking the performer live.
    Tracking,
}

impl State {
    fn parse(text: &str) -> Option<State> {
        match text {
            "lost" => Some(State::Lost),
            "searching" => Some(State::Searching),
            "locked" => Some(State::Locked),
            "calibrating" => Some(State::Calibrating),
            "tracking" => Some(State::Tracking),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            State::Lost => "Lost",
            State::Searching => "Searching",
            State::Locked => "Locked",
            State::Calibrating => "Calibrating",
            State::Tracking => "Tracking",
        }
    }
}

/// One (state, event) pair on the frontier, with its true
/// next state.
#[derive(Clone, Copy, Debug)]
pub struct Transition {
    /// The state the machine is in.
    pub from: State,
    /// The event that arrives.
    pub event: &'static str,
    /// The one true next state.
    pub to: State,
}

/// The eight frontier pairs, in the order the booth asks.
pub const TRANSITIONS: [Transition; 8] = [
    Transition {
        from: State::Searching,
        event: "signal found",
        to: State::Locked,
    },
    Transition {
        from: State::Locked,
        event: "calibration requested",
        to: State::Calibrating,
    },
    Transition {
        from: State::Calibrating,
        event: "calibration done",
        to: State::Tracking,
    },
    Transition {
        from: State::Tracking,
        event: "performer occluded",
        to: State::Searching,
    },
    Transition {
        from: State::Tracking,
        event: "signal lost",
        to: State::Lost,
    },
    Transition {
        from: State::Locked,
        event: "signal lost",
        to: State::Lost,
    },
    Transition {
        from: State::Lost,
        event: "signal found",
        to: State::Searching,
    },
    Transition {
        from: State::Searching,
        event: "signal lost",
        to: State::Lost,
    },
];

/// The grade floor Odette accepts for the table.
pub const GRADE_TO_PASS: i32 = 80;

/// S7 as an [`Exercise`]: write the transition table, run
/// the machine through its frontier.
pub struct TrackThePerformer {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// The player's answer per pair.
    answers: [Option<State>; 8],
    /// The table's grade, 0..=100 (−10 a wrong arm).
    grade: i32,
    /// The machine ran the frontier on the player's table
    /// and every arm was true.
    ran: bool,
    /// Pairs whose true answer already fed its event.
    fed_correct: [bool; 8],
}

impl TrackThePerformer {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 7);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            answers: [None; 8],
            grade: 100,
            ran: false,
            fed_correct: [false; 8],
        }
    }

    fn answer(&mut self, args: &[&str]) -> String {
        let (Some(n), Some(state)) = (
            args.first().and_then(|a| a.parse::<usize>().ok()),
            args.get(1).and_then(|a| State::parse(a)),
        ) else {
            return "usage: answer <pair 1-8> <lost|searching|locked|calibrating|tracking>"
                .to_string();
        };
        if !(1..=8).contains(&n) {
            return "no such pair on the frontier.".to_string();
        }
        let idx = n - 1;
        let t = &TRANSITIONS[idx];
        self.answers[idx] = Some(state);
        if state == t.to {
            if !self.fed_correct[idx] {
                self.fed_correct[idx] = true;
                self.feeder.success();
            }
            format!(
                "{}. {} + {} → {} ✓ the arm is true.",
                n,
                t.from.name(),
                t.event,
                state.name()
            )
        } else {
            self.grade -= 10;
            self.feeder.failure();
            format!(
                "{}. {} + {} → {} ✗ the machine cannot go there (−10). Grade {}.",
                n,
                t.from.name(),
                t.event,
                state.name(),
                self.grade.max(0)
            )
        }
    }

    fn run(&mut self) -> String {
        let wrong: Vec<String> = TRANSITIONS
            .iter()
            .enumerate()
            .filter(|(i, t)| self.answers[*i] != Some(t.to))
            .map(|(i, t)| format!("{}. {} + {}", i + 1, t.from.name(), t.event))
            .collect();
        if !wrong.is_empty() {
            return format!(
                "the compiler rejects the table — non-exhaustive or untrue arms at: {}. \
                 A transition the table does not name does not compile, and Odette \
                 does not track on a maybe.",
                wrong.join("; ")
            );
        }
        if self.grade < GRADE_TO_PASS {
            return format!(
                "the table is true but graded {} — under Odette's {} floor. Reset \
                 and write it colder.",
                self.grade.max(0),
                GRADE_TO_PASS
            );
        }
        self.ran = true;
        format!(
            "THE MACHINE RUNS: Lost → Searching → Locked → Calibrating → Tracking, \
             and both ways back are named. Eight arms, exhaustive. Odette's \
             composure is the table compiling. Grade {}.",
            self.grade.max(0)
        )
    }
}

impl Default for TrackThePerformer {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "answer",
        label: "Answer a pair",
        args: "<n> <state>",
    },
    ExerciseCommand {
        verb: "run",
        label: "Run the machine",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for TrackThePerformer {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S7 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str("the frontier: name the next state for every (state, event) pair.\n");
        for (i, t) in TRANSITIONS.iter().enumerate() {
            let answer = match self.answers[i] {
                Some(s) => s.name(),
                None => "—",
            };
            let mark = if self.answers[i] == Some(t.to) && self.answers[i].is_some() {
                " ✓"
            } else {
                ""
            };
            out.push_str(&format!(
                " {}. {:<12} + {:<22} → {}{}\n",
                i + 1,
                t.from.name(),
                t.event,
                answer,
                mark
            ));
        }
        out.push_str(&format!(
            "grade {} (floor {})\n",
            self.grade.max(0),
            GRADE_TO_PASS
        ));
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "answer" => self.answer(args),
            "run" => self.run(),
            "reset" => {
                *self = Self::new();
                "the booth resets: the table is blank.".to_string()
            }
            _ => format!("unknown verb '{verb}' — answer, run, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.ran
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (i, t) in TRANSITIONS.iter().enumerate() {
            let n = (i + 1).to_string();
            let state = t.to.name().to_lowercase();
            out.push_str(&self.answer(&[n.as_str(), state.as_str()]));
            out.push('\n');
        }
        out.push_str(&self.run());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_writes_the_true_table_and_runs() {
        let mut ex = TrackThePerformer::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.grade, 100);
    }

    #[test]
    fn occlusion_and_signal_loss_are_different_recoveries() {
        let mut ex = TrackThePerformer::new();
        // Tracking + occluded → Searching, not Lost.
        let out = ex.answer(&["4", "lost"]);
        assert!(out.contains("✗"), "{out}");
        let out = ex.answer(&["4", "searching"]);
        assert!(out.contains("✓"), "{out}");
    }

    #[test]
    fn an_incomplete_table_does_not_compile() {
        let mut ex = TrackThePerformer::new();
        let _ = ex.answer(&["1", "locked"]);
        let out = ex.run();
        assert!(out.contains("rejects the table"), "{out}");
        assert!(!ex.passed());
    }
}
