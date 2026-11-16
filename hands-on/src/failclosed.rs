//! S2 — Fail Closed: typed errors & contracts.
//!
//! The Study's second lesson (Rust Book ch. 9, 10; CAST host
//! Ruth, the terms-keeper). The exercise is the moc3
//! importer/exporter's fail-closed license gate: six files
//! present their headers, five of them doctored, and the
//! player must refuse each with the **exact** error variant
//! it deserves — or accept the one honest file. The variants
//! are the contract: `MissingHeader`, `WrongLicense`,
//! `ExpiredGrant`, `SignatureMismatch`, `ScopeExceeded`. A
//! stringly failure ("invalid file") trips the gate; a vague
//! variant cools Ruth on the spot. Exact variants warm her:
//! her regard is the error budget — the lesson starts at 100,
//! each wrong judgment spends 15, and the gate seals only at
//! a budget of 70 or better with every file judged true.
//!
//! Fail closed is the shape of the whole lesson: the gate's
//! default for anything unjudged, misjudged, or vague is
//! refusal. Nothing crosses on a maybe.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// The gate's refusal variants — the typed contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateError {
    /// No license header at all.
    MissingHeader,
    /// The header names a license the estate does not hold.
    WrongLicense,
    /// The grant behind the header has expired.
    ExpiredGrant,
    /// The header's checksum does not match the body.
    SignatureMismatch,
    /// The grant does not cover the channel the file claims.
    ScopeExceeded,
}

impl GateError {
    fn parse(text: &str) -> Option<GateError> {
        match text {
            "missing" => Some(GateError::MissingHeader),
            "wrong-license" | "license" => Some(GateError::WrongLicense),
            "expired" => Some(GateError::ExpiredGrant),
            "signature" => Some(GateError::SignatureMismatch),
            "scope" => Some(GateError::ScopeExceeded),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            GateError::MissingHeader => "MissingHeader",
            GateError::WrongLicense => "WrongLicense",
            GateError::ExpiredGrant => "ExpiredGrant",
            GateError::SignatureMismatch => "SignatureMismatch",
            GateError::ScopeExceeded => "ScopeExceeded",
        }
    }
}

/// One file at the gate: what its header shows, and the
/// judgment it deserves (`None` = the honest file, accept).
#[derive(Clone, Copy, Debug)]
pub struct Case {
    /// The file's name.
    pub file: &'static str,
    /// What inspection shows.
    pub header: &'static str,
    /// The true judgment.
    pub truth: Option<GateError>,
}

/// The six files at Ruth's gate, in presentation order.
pub const CASES: [Case; 6] = [
    Case {
        file: "export-a.moc3",
        header: "no license header present in the file",
        truth: Some(GateError::MissingHeader),
    },
    Case {
        file: "export-b.moc3",
        header: "header names license `CC-BY-SA-4.0`; the estate's grant for this asset is `CC-BY-ND-4.0`",
        truth: Some(GateError::WrongLicense),
    },
    Case {
        file: "export-c.moc3",
        header: "grant behind the header expired 2026-10-31; the file is dated 2026-11-04",
        truth: Some(GateError::ExpiredGrant),
    },
    Case {
        file: "export-d.moc3",
        header: "header checksum `9f2c…` does not match the body hash `41ab…`",
        truth: Some(GateError::SignatureMismatch),
    },
    Case {
        file: "export-e.moc3",
        header: "grant covers the SFW channel only; the file declares the explicit channel",
        truth: Some(GateError::ScopeExceeded),
    },
    Case {
        file: "export-f.moc3",
        header: "header, license, grant dates, checksum and channel all in order",
        truth: None,
    },
];

/// The error budget Ruth accepts at the seal.
pub const BUDGET_TO_PASS: i32 = 70;
/// What one wrong judgment spends.
pub const WRONG_COST: i32 = 15;

/// S2 as an [`Exercise`]: judge the six files, seal the gate.
pub struct FailClosed {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// The player's judgment per case (`Some(None)` = judged
    /// acceptable, `None` = unjudged).
    judgments: [Option<Option<GateError>>; 6],
    /// The remaining error budget.
    budget: i32,
    /// The gate sealed clean.
    sealed: bool,
    /// Cases whose true judgment already fed its event.
    fed_correct: [bool; 6],
}

impl FailClosed {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 2);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            judgments: [None; 6],
            budget: 100,
            sealed: false,
            fed_correct: [false; 6],
        }
    }

    fn judge(&mut self, args: &[&str]) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<usize>().ok()) else {
            return "usage: judge <file 1-6> <missing|wrong-license|expired|signature|scope|accept>"
                .to_string();
        };
        if !(1..=6).contains(&n) {
            return "no such file at the gate.".to_string();
        }
        let verdict_text = args.get(1).copied().unwrap_or("");
        let judgment: Option<GateError> = if verdict_text == "accept" {
            None
        } else {
            match GateError::parse(verdict_text) {
                Some(e) => Some(e),
                None => {
                    return format!(
                        "'{verdict_text}' is not a variant of the contract — a stringly \
                         failure trips the gate. Name one: missing, wrong-license, \
                         expired, signature, scope — or accept."
                    );
                }
            }
        };
        let idx = n - 1;
        let case = &CASES[idx];
        self.judgments[idx] = Some(judgment);
        if judgment == case.truth {
            if !self.fed_correct[idx] {
                self.fed_correct[idx] = true;
                self.feeder.success();
            }
            match judgment {
                Some(e) => format!(
                    "{}. {} — refused, typed: {} ✓ Ruth marks the exact variant.",
                    n,
                    case.file,
                    e.name()
                ),
                None => format!(
                    "{}. {} — accepted ✓ the one honest file, and Ruth marks the nerve it took.",
                    n, case.file
                ),
            }
        } else {
            self.budget -= WRONG_COST;
            self.feeder.failure();
            format!(
                "{}. {} — that is not the variant this file deserves (−{WRONG_COST}). \
                 Budget {}.",
                n,
                case.file,
                self.budget.max(0)
            )
        }
    }

    fn seal(&mut self) -> String {
        let open: Vec<String> = CASES
            .iter()
            .enumerate()
            .filter(|(i, c)| self.judgments[*i] != Some(c.truth))
            .map(|(i, c)| format!("{}. {}", i + 1, c.file))
            .collect();
        if !open.is_empty() {
            return format!(
                "the gate does not seal — fail closed is the default: unjudged or \
                 misjudged files stay out ({}).",
                open.join(", ")
            );
        }
        if self.budget < BUDGET_TO_PASS {
            return format!(
                "every file is judged true, but the budget is {} — under Ruth's {} \
                 floor. Reset and judge colder.",
                self.budget.max(0),
                BUDGET_TO_PASS
            );
        }
        self.sealed = true;
        format!(
            "SEALED: five refusals, each with its exact variant, and one honest \
             acceptance. Nothing crossed on a maybe. Ruth's budget stands at {}.",
            self.budget.max(0)
        )
    }
}

impl Default for FailClosed {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "judge",
        label: "Judge a file",
        args: "<n> <variant|accept>",
    },
    ExerciseCommand {
        verb: "seal",
        label: "Seal the gate",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for FailClosed {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S2 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(
            "the license gate: judge each file with the exact variant it deserves — \
             or accept it. Variants: MissingHeader, WrongLicense, ExpiredGrant, \
             SignatureMismatch, ScopeExceeded.\n",
        );
        for (i, c) in CASES.iter().enumerate() {
            let judged = match self.judgments[i] {
                Some(Some(e)) => e.name(),
                Some(None) => "accepted",
                None => "—",
            };
            let mark = if self.judgments[i] == Some(c.truth) && self.judgments[i].is_some() {
                " ✓"
            } else {
                ""
            };
            out.push_str(&format!(
                " {}. {:<14} {} · judged: {}{}\n",
                i + 1,
                c.file,
                c.header,
                judged,
                mark
            ));
        }
        out.push_str(&format!(
            "error budget {} (floor {})\n",
            self.budget.max(0),
            BUDGET_TO_PASS
        ));
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "judge" => self.judge(args),
            "seal" => self.seal(),
            "reset" => {
                *self = Self::new();
                "the gate resets: six files, unjudged, waiting.".to_string()
            }
            _ => format!("unknown verb '{verb}' — judge, seal, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.sealed
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (i, c) in CASES.iter().enumerate() {
            let n = (i + 1).to_string();
            let verdict = match c.truth {
                Some(GateError::MissingHeader) => "missing",
                Some(GateError::WrongLicense) => "wrong-license",
                Some(GateError::ExpiredGrant) => "expired",
                Some(GateError::SignatureMismatch) => "signature",
                Some(GateError::ScopeExceeded) => "scope",
                None => "accept",
            };
            out.push_str(&self.judge(&[n.as_str(), verdict]));
            out.push('\n');
        }
        out.push_str(&self.seal());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_seals_the_gate() {
        let mut ex = FailClosed::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.budget, 100);
    }

    #[test]
    fn a_stringly_judgment_trips_the_gate() {
        let mut ex = FailClosed::new();
        let out = ex.judge(&["1", "invalid"]);
        assert!(out.contains("stringly"), "{out}");
        assert_eq!(
            ex.budget, 100,
            "a refused verb spends nothing — it never landed"
        );
    }

    #[test]
    fn wrong_variants_spend_the_budget_and_block_the_seal() {
        let mut ex = FailClosed::new();
        let _ = ex.judge(&["1", "expired"]); // deserves MissingHeader
        assert_eq!(ex.budget, 100 - WRONG_COST);
        let out = ex.seal();
        assert!(out.contains("does not seal"), "{out}");
        assert!(!ex.passed());
    }

    #[test]
    fn refusing_the_honest_file_is_a_misjudgment() {
        let mut ex = FailClosed::new();
        let _ = ex.judge(&["6", "signature"]);
        assert_eq!(ex.budget, 100 - WRONG_COST);
    }
}
