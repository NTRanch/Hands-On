//! S8 — Aftercare: tests, review & the gate suite.
//!
//! The Study's capstone (Rust Book ch. 11, 14; CAST host
//! June, the aftercare keeper). After the intensity of
//! S1–S7: tests, review, verification — the deliberate work
//! that makes the next sitting safe. The exercise: eight
//! candidate tests are proposed for the crate's gate suite,
//! and the player writes the **adversarial half** — keep the
//! candidates that think like the person who wants the terms
//! broken, cut the ones that merely re-check the happy path.
//! A kept duplicate is not harmless: every validation test
//! in the adversarial half is a slot an attack did not get.
//!
//! The four adversarial candidates each attack a named
//! contract from an earlier lesson: the parser's ownership
//! (S1), the gate's typed refusals (S2), the accumulator's
//! arithmetic (S3), the router's stop (S5). The four to cut
//! are honest validation tests — they belong in the other
//! half of the suite, and June will say so: aftercare is
//! discrimination, not hoarding. June hosts the review
//! board; its verdict is the grade — keep exactly the
//! adversarial set, at a grade of 80 or better, and the
//! suite is adopted.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// One candidate test proposed for the gate suite.
#[derive(Clone, Copy, Debug)]
pub struct Candidate {
    /// The proposed test's name.
    pub name: &'static str,
    /// What it does.
    pub scenario: &'static str,
    /// Adversarial: it attacks a contract.
    pub adversarial: bool,
    /// The contract it attacks (adversarial candidates).
    pub contract: &'static str,
}

/// The eight candidates, in proposal order.
pub const CANDIDATES: [Candidate; 8] = [
    Candidate {
        name: "parse_valid_puppet",
        scenario: "parses the well-formed puppet file and counts its records",
        adversarial: false,
        contract: "—",
    },
    Candidate {
        name: "patch_under_live_index_is_refused",
        scenario: "attempts the fix-up while the index borrow is alive and demands the E0502 refusal",
        adversarial: true,
        contract: "S1 — the index's borrow excludes the mutable pass",
    },
    Candidate {
        name: "emit_at_nominal_ceiling",
        scenario: "emits at the configured ceiling and checks the readout",
        adversarial: false,
        contract: "—",
    },
    Candidate {
        name: "malformed_intent_over_hard_ceiling",
        scenario: "sends strength 21 and demands the typed OverHardCeiling refusal, not a clamp",
        adversarial: true,
        contract: "S2/S5 — malformed is refused typed, never silently clamped",
    },
    Candidate {
        name: "accumulator_nominal_frames",
        scenario: "runs uniform 16 667 µs frames and counts whole steps",
        adversarial: false,
        contract: "—",
    },
    Candidate {
        name: "accumulator_remainder_drop_pattern",
        scenario: "feeds alternating 8 333 / 25 000 µs frames for 600 frames and demands the exact step count and remainder",
        adversarial: true,
        contract: "S3 — integer arithmetic, remainder carried, no floats in the contract",
    },
    Candidate {
        name: "loop_closure_happy_path",
        scenario: "bakes the studio's starter loop and checks closure — again (P4's gate already owns this)",
        adversarial: false,
        contract: "—",
    },
    Candidate {
        name: "emit_after_synchronous_stop",
        scenario: "stops mid-surge, then attempts one more emission and demands the Stopped refusal",
        adversarial: true,
        contract: "S5 — the stop is synchronous, total, and does not resume",
    },
];

/// The grade floor for adoption.
pub const GRADE_TO_PASS: i32 = 80;

/// S8 as an [`Exercise`]: keep or cut each candidate, then
/// submit the suite to the board.
pub struct Aftercare {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// The player's call per candidate: Some(true) = keep,
    /// Some(false) = cut, None = undecided.
    calls: [Option<bool>; 8],
    /// The suite's grade (−10 per wrong call).
    grade: i32,
    /// The board adopted the suite.
    adopted: bool,
    /// Candidates whose true call already fed its event.
    fed_correct: [bool; 8],
}

impl Aftercare {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 8);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            calls: [None; 8],
            grade: 100,
            adopted: false,
            fed_correct: [false; 8],
        }
    }

    fn call(&mut self, args: &[&str], keep: bool) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<usize>().ok()) else {
            return "usage: keep <candidate 1-8> / cut <candidate 1-8>".to_string();
        };
        if !(1..=8).contains(&n) {
            return "no such candidate before the board.".to_string();
        }
        let idx = n - 1;
        let c = &CANDIDATES[idx];
        self.calls[idx] = Some(keep);
        if keep == c.adversarial {
            if !self.fed_correct[idx] {
                self.fed_correct[idx] = true;
                self.feeder.success();
            }
            if keep {
                format!("{}. {} — KEPT ✓ it attacks: {}", n, c.name, c.contract)
            } else {
                format!(
                    "{}. {} — cut ✓ honest validation; it belongs to the suite's \
                     other half.",
                    n, c.name
                )
            }
        } else {
            self.grade -= 10;
            self.feeder.failure();
            format!(
                "{}. {} — the board disagrees (−10). Grade {}.",
                n,
                c.name,
                self.grade.max(0)
            )
        }
    }

    fn submit(&mut self) -> String {
        let open: Vec<String> = CANDIDATES
            .iter()
            .enumerate()
            .filter(|(i, c)| self.calls[*i] != Some(c.adversarial))
            .map(|(i, c)| format!("{}. {}", i + 1, c.name))
            .collect();
        if !open.is_empty() {
            return format!(
                "the board does not adopt the suite — undecided or miscalled \
                 candidates: {}",
                open.join(", ")
            );
        }
        if self.grade < GRADE_TO_PASS {
            return format!(
                "the suite is shaped right but graded {} — under the {} floor. \
                 Reset and review colder.",
                self.grade.max(0),
                GRADE_TO_PASS
            );
        }
        self.adopted = true;
        format!(
            "ADOPTED: the adversarial half thinks like the person who wants the \
             terms broken — four attacks on four named contracts, and the \
             validation tests returned to their own half. June closes the \
             sitting: the suite is the aftercare, and the aftercare is done. \
             Grade {}.",
            self.grade.max(0)
        )
    }
}

impl Default for Aftercare {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "keep",
        label: "Keep (adversarial)",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "cut",
        label: "Cut (validation)",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "submit",
        label: "Submit to the board",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for Aftercare {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S8 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(
            "the proposed gate suite — write its adversarial half: keep what \
             attacks a contract, cut what re-checks the happy path.\n",
        );
        for (i, c) in CANDIDATES.iter().enumerate() {
            let call = match self.calls[i] {
                Some(true) => "KEEP",
                Some(false) => "cut",
                None => "—",
            };
            let mark = if self.calls[i] == Some(c.adversarial) && self.calls[i].is_some() {
                " ✓"
            } else {
                ""
            };
            out.push_str(&format!(
                " {}. {:<38} {} · call: {}{}\n",
                i + 1,
                c.name,
                c.scenario,
                call,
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
            "keep" => self.call(args, true),
            "cut" => self.call(args, false),
            "submit" => self.submit(),
            "reset" => {
                *self = Self::new();
                "the board resets: eight candidates, uncalled.".to_string()
            }
            _ => format!("unknown verb '{verb}' — keep, cut, submit, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.adopted
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (i, c) in CANDIDATES.iter().enumerate() {
            let n = (i + 1).to_string();
            out.push_str(&self.call(&[n.as_str()], c.adversarial));
            out.push('\n');
        }
        out.push_str(&self.submit());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_adversarial_set_is_exactly_four_named_contracts() {
        let kept: Vec<&str> = CANDIDATES
            .iter()
            .filter(|c| c.adversarial)
            .map(|c| c.name)
            .collect();
        assert_eq!(kept.len(), 4);
        assert!(kept.contains(&"patch_under_live_index_is_refused"));
        assert!(kept.contains(&"emit_after_synchronous_stop"));
    }

    #[test]
    fn solve_writes_the_adversarial_half() {
        let mut ex = Aftercare::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.grade, 100);
    }

    #[test]
    fn keeping_a_duplicate_spends_the_grade() {
        let mut ex = Aftercare::new();
        let _ = ex.call(&["7"], true); // the duplicate closure check
        assert_eq!(ex.grade, 90);
        let out = ex.submit();
        assert!(out.contains("does not adopt"), "{out}");
    }
}
