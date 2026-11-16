//! S3 — The Accumulator: fixed-step engine arithmetic.
//!
//! The Study's third lesson (Rust Book ch. 3, 13; CAST host
//! Cleo, the timekeeper). The exercise is `torogao-engine`'s
//! fixed-step accumulator, and its contract is arithmetic:
//! **integer tick arithmetic — no floats in the contract.**
//! Three candidate accumulators are on the desk, and the
//! player runs each over the same jittered frame sequence
//! (600 frames alternating 8 333 µs / 25 000 µs — real frames
//! are never the nominal step) and reads what each produces:
//!
//! - **A — remainder-dropping:** runs whole steps per frame
//!   and discards the leftover. Simple, and it bleeds time:
//!   over the sequence it produces 300 steps for 9 999 900 µs
//!   of elapsed time. The drift is not subtle; it is half the
//!   clock.
//! - **B — integer, wrong step:** carries the remainder but
//!   steps at 16 666 µs for a 60 Hz contract: 600 steps — one
//!   step too many, a slow fast-forward no single frame ever
//!   shows.
//! - **C — integer, contract step:** carries the remainder at
//!   16 667 µs: 599 steps and 16 367 µs left over — exactly
//!   the floor of elapsed/step, exactly the remainder. This
//!   is the engine's arithmetic.
//!
//! The player adopts the candidate whose numbers are the
//! contract's. Cleo dances to your clock: drift shows on her
//! face before it shows in your numbers — but the numbers
//! are the gate. (The frame sequence itself is yielded by a
//! small iterator here; the 2024 gen-block spelling of the
//! same generator is the lesson's reading note.)

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// The 60 Hz contract step, in microseconds (integer).
pub const STEP_MICROS: u64 = 16_667;
/// Frames in the trial sequence.
pub const FRAMES: usize = 600;

/// The trial frame durations, alternating short/long —
/// yielded in order, deterministically.
pub fn frame_durations() -> impl Iterator<Item = u64> {
    (0..FRAMES).map(|i| if i % 2 == 0 { 8_333 } else { 25_000 })
}

/// Total elapsed microseconds in the trial sequence.
#[must_use]
pub fn total_elapsed() -> u64 {
    frame_durations().sum()
}

/// What one accumulator candidate produces over a sequence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Fixed steps executed.
    pub steps: u64,
    /// Microseconds left unaccounted at the end (the carried
    /// remainder for an honest accumulator; 0 for the
    /// dropper, which throws them away frame by frame).
    pub remainder_micros: u64,
    /// Microseconds silently lost (the dropper's total).
    pub lost_micros: u64,
}

/// Candidate A — remainder-dropping, contract step.
#[must_use]
pub fn run_dropper(durations: impl Iterator<Item = u64>) -> Run {
    let mut steps = 0u64;
    let mut lost = 0u64;
    for d in durations {
        steps += d / STEP_MICROS;
        lost += d % STEP_MICROS;
    }
    Run {
        steps,
        remainder_micros: 0,
        lost_micros: lost,
    }
}

/// Candidate B/C — remainder-carrying at a given step.
#[must_use]
pub fn run_carrying(durations: impl Iterator<Item = u64>, step_micros: u64) -> Run {
    let mut acc = 0u64;
    let mut steps = 0u64;
    for d in durations {
        acc += d;
        while acc >= step_micros {
            acc -= step_micros;
            steps += 1;
        }
    }
    Run {
        steps,
        remainder_micros: acc,
        lost_micros: 0,
    }
}

/// The contract's own answer for the trial sequence: what
/// candidate C must produce, computed from first principles.
#[must_use]
pub fn contract_answer() -> Run {
    let total = total_elapsed();
    Run {
        steps: total / STEP_MICROS,
        remainder_micros: total % STEP_MICROS,
        lost_micros: 0,
    }
}

/// S3 as an [`Exercise`]: run the candidates, adopt the
/// contract's arithmetic.
pub struct Accumulator {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// Results the player has seen, per candidate (A/B/C).
    seen: [Option<Run>; 3],
    /// The adopted candidate index (0=A, 1=B, 2=C).
    adopted: Option<usize>,
}

impl Accumulator {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 3);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            seen: [None; 3],
            adopted: None,
        }
    }

    fn run_candidate(&mut self, args: &[&str]) -> String {
        let idx = match args.first().copied() {
            Some("a") | Some("A") => 0,
            Some("b") | Some("B") => 1,
            Some("c") | Some("C") => 2,
            _ => return "usage: run <a|b|c>".to_string(),
        };
        let run = match idx {
            0 => run_dropper(frame_durations()),
            1 => run_carrying(frame_durations(), 16_666),
            _ => run_carrying(frame_durations(), STEP_MICROS),
        };
        self.seen[idx] = Some(run);
        let name = [
            "A (remainder-dropping)",
            "B (integer, step 16 666)",
            "C (integer, step 16 667)",
        ][idx];
        if run == contract_answer() {
            format!(
                "candidate {name}: {} steps, remainder {} µs, lost {} µs — these are the \
                 contract's numbers.",
                run.steps, run.remainder_micros, run.lost_micros
            )
        } else {
            format!(
                "candidate {name}: {} steps, remainder {} µs, lost {} µs — over {} µs \
                 elapsed. Not the contract's numbers.",
                run.steps,
                run.remainder_micros,
                run.lost_micros,
                total_elapsed()
            )
        }
    }

    fn adopt(&mut self, args: &[&str]) -> String {
        let idx = match args.first().copied() {
            Some("a") | Some("A") => 0,
            Some("b") | Some("B") => 1,
            Some("c") | Some("C") => 2,
            _ => return "usage: adopt <a|b|c>".to_string(),
        };
        if self.seen[idx].is_none() {
            return "run the candidate first — Cleo does not adopt a clock she has not \
                    watched."
                .to_string();
        }
        self.adopted = Some(idx);
        if self.seen[idx] == Some(contract_answer()) {
            self.feeder.success();
            self.feeder.success();
            "adopted: the integer accumulator at the contract step, remainder carried. \
             Cleo's clock and the engine's clock are the same clock."
                .to_string()
        } else {
            self.feeder.failure();
            "adopted — and the drift comes with it. Cleo's smile thins: those are not \
             the contract's numbers. Run the others."
                .to_string()
        }
    }
}

impl Default for Accumulator {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "run",
        label: "Run a candidate",
        args: "<a|b|c>",
    },
    ExerciseCommand {
        verb: "adopt",
        label: "Adopt a candidate",
        args: "<a|b|c>",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for Accumulator {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S3 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        let answer = contract_answer();
        out.push_str(&format!(
            "the trial: {FRAMES} frames alternating 8 333 / 25 000 µs = {} µs elapsed. \
             the contract: integer arithmetic, step {STEP_MICROS} µs, remainder carried \
             — {} steps and {} µs over is the only exact answer.\n",
            total_elapsed(),
            answer.steps,
            answer.remainder_micros
        ));
        for (i, name) in [
            "A remainder-dropping",
            "B integer @16 666",
            "C integer @16 667",
        ]
        .iter()
        .enumerate()
        {
            match self.seen[i] {
                Some(r) => out.push_str(&format!(
                    "  candidate {name}: {} steps · remainder {} µs · lost {} µs{}\n",
                    r.steps,
                    r.remainder_micros,
                    r.lost_micros,
                    if self.adopted == Some(i) {
                        " · ADOPTED"
                    } else {
                        ""
                    }
                )),
                None => out.push_str(&format!("  candidate {name}: not run\n")),
            }
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "run" => self.run_candidate(args),
            "adopt" => self.adopt(args),
            "reset" => {
                *self = Self::new();
                "the desk resets: three candidates, unwatched.".to_string()
            }
            _ => format!("unknown verb '{verb}' — run, adopt, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.adopted == Some(2)
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for c in ["a", "b", "c"] {
            out.push_str(&self.run_candidate(&[c]));
            out.push('\n');
        }
        out.push_str(&self.adopt(&["c"]));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_answer_is_exact_division() {
        let answer = contract_answer();
        assert_eq!(answer.steps, 599);
        assert_eq!(answer.remainder_micros, 16_367);
        assert_eq!(answer.lost_micros, 0);
    }

    #[test]
    fn only_candidate_c_matches_the_contract() {
        assert_eq!(
            run_carrying(frame_durations(), STEP_MICROS),
            contract_answer()
        );
        assert_ne!(run_dropper(frame_durations()), contract_answer());
        assert_ne!(run_carrying(frame_durations(), 16_666), contract_answer());
        assert_eq!(run_dropper(frame_durations()).steps, 300);
        assert_eq!(run_carrying(frame_durations(), 16_666).steps, 600);
    }

    #[test]
    fn solve_adopts_the_contract_clock() {
        let mut ex = Accumulator::new();
        let _ = ex.solve();
        assert!(ex.passed());
    }

    #[test]
    fn adopting_drift_does_not_pass() {
        let mut ex = Accumulator::new();
        let _ = ex.run_candidate(&["b"]);
        let _ = ex.adopt(&["b"]);
        assert!(!ex.passed());
    }
}
