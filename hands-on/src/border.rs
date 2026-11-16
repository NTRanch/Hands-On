//! P6 — Format Border: predict what survives the crossing.
//!
//! The level's source system is the Live2D Cubism model
//! format border (CURRICULUM P6): a shipping manifest of
//! constructs crosses from the authoring model to the moc3
//! **V3_0** target, and the player predicts, per construct,
//! whether it survives **EXACT**, degrades **LOSSY**, or has
//! **NO-MAP** — no mapping exists, and the border refuses it,
//! typed. Petra grades the loss report: every LOSSY call must
//! name its degradation, and a NO-MAP construct classed as
//! shippable is refused at the border, not waved through.
//!
//! The style law crosses too (CAST.md, the eye rule): a
//! construct that survives EXACT must still render **on-lane**
//! in the target. The iris layer crosses byte-exact — and the
//! target's default pupil overlay would render it off-lane.
//! The eye rule is carried explicitly (`carry`), or the level
//! fails at the border: heart-shaped pupils only, iris keeps
//! its natural colour, in every format the estate ships.
//!
//! Truths of the manifest, as designed: parameters, bindings,
//! mesh geometry, deformers and glue cross EXACT; the
//! multiply and screen per-form colours are version-gated —
//! exact only from V4_2, so on the V3_0 target they bake to a
//! static tint (LOSSY); three of the eighteen blend modes
//! (overlay, soft light, colour dodge) and part-opacity
//! keyforms have NO-MAP on this target.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// How a construct crosses the border.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class {
    /// Survives byte-for-byte.
    Exact,
    /// Crosses, degraded in a named way.
    Lossy,
    /// No mapping exists; the border refuses it, typed.
    NoMap,
}

impl Class {
    fn parse(text: &str) -> Option<Class> {
        match text {
            "exact" => Some(Class::Exact),
            "lossy" => Some(Class::Lossy),
            "nomap" | "no-map" | "none" => Some(Class::NoMap),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Class::Exact => "EXACT",
            Class::Lossy => "LOSSY",
            Class::NoMap => "NO-MAP",
        }
    }
}

/// One construct on the shipping manifest.
#[derive(Clone, Copy, Debug)]
pub struct Construct {
    /// What crosses.
    pub name: &'static str,
    /// The truth of its crossing to moc3 V3_0.
    pub truth: Class,
    /// For a LOSSY construct, the degradation options the
    /// loss report offers; the true one is at `true_loss`.
    pub loss_options: [&'static str; 3],
    /// Index into `loss_options` of the true degradation.
    pub true_loss: usize,
    /// The eye-rule asset: crosses EXACT but renders off-lane
    /// in the target unless the eye rule is carried.
    pub eye_rule: bool,
}

const NO_LOSS: [&str; 3] = ["—", "—", "—"];

/// The shipping manifest: twelve constructs for the V3_0
/// crossing, in manifest order (the player's numbering).
pub const MANIFEST: [Construct; 12] = [
    Construct {
        name: "parameter values & ranges",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "parameter bindings (keyform tables)",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "ArtMesh geometry (vertices, UVs, indices)",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "deformer hierarchy (warp + rotation)",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "multiply colour, per form",
        truth: Class::Lossy,
        loss_options: [
            "baked to a static tint at export (version-gated: exact only from V4_2)",
            "dropped silently at export",
            "converted to the screen colour",
        ],
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "screen colour, per form",
        truth: Class::Lossy,
        loss_options: [
            "converted to the multiply colour",
            "baked to a static tint at export (version-gated: exact only from V4_2)",
            "kept live, at half strength",
        ],
        true_loss: 1,
        eye_rule: false,
    },
    Construct {
        name: "blend mode: overlay (1 of the 3 of 18 that do not cross)",
        truth: Class::NoMap,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "blend mode: soft light",
        truth: Class::NoMap,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "blend mode: colour dodge",
        truth: Class::NoMap,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "part opacity keyforms",
        truth: Class::NoMap,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "glue pairs",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: false,
    },
    Construct {
        name: "iris layer (heart pupils, natural iris colour)",
        truth: Class::Exact,
        loss_options: NO_LOSS,
        true_loss: 0,
        eye_rule: true,
    },
];

/// The grade floor Petra accepts on the loss report.
pub const GRADE_TO_PASS: i32 = 80;

/// P6 as an [`Exercise`]: classify the manifest, write the
/// loss report, carry the eye rule, ship.
pub struct FormatBorder {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// The player's call per construct.
    calls: [Option<Class>; 12],
    /// The player's loss-note pick per construct.
    loss_picks: [Option<usize>; 12],
    /// Lane check done per construct (EXACT constructs only).
    lane_checked: [bool; 12],
    /// The eye rule has been carried for the iris layer.
    eye_carried: bool,
    /// The loss-report grade, 0..=100.
    grade: i32,
    /// The manifest shipped clean.
    shipped: bool,
    /// Constructs whose correct call already fed its event.
    fed_correct: [bool; 12],
}

impl FormatBorder {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Playroom, 6);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            calls: [None; 12],
            loss_picks: [None; 12],
            lane_checked: [false; 12],
            eye_carried: false,
            grade: 100,
            shipped: false,
            fed_correct: [false; 12],
        }
    }

    fn feed_correct(&mut self, idx: usize) {
        if !self.fed_correct[idx] {
            self.fed_correct[idx] = true;
            self.feeder.success();
        }
    }

    fn classify(&mut self, args: &[&str]) -> String {
        let (Some(n), Some(class)) = (
            args.first().and_then(|a| a.parse::<usize>().ok()),
            args.get(1).and_then(|a| Class::parse(a)),
        ) else {
            return "usage: classify <construct 1-12> <exact|lossy|nomap>".to_string();
        };
        if !(1..=12).contains(&n) {
            return format!("no construct {n} on the manifest (1-12).");
        }
        let idx = n - 1;
        let c = &MANIFEST[idx];
        self.calls[idx] = Some(class);
        if class == c.truth {
            self.feed_correct(idx);
            format!("{n}. {} — {} ✓ Petra marks it.", c.name, class.name())
        } else {
            self.grade -= 10;
            self.feeder.failure();
            format!(
                "{n}. {} — {} ✗ not what crosses. Grade {} (−10).",
                c.name,
                class.name(),
                self.grade.max(0)
            )
        }
    }

    fn loss(&mut self, args: &[&str]) -> String {
        let (Some(n), Some(k)) = (
            args.first().and_then(|a| a.parse::<usize>().ok()),
            args.get(1).and_then(|a| a.parse::<usize>().ok()),
        ) else {
            return "usage: loss <construct> <option 1-3> — the options print in the panel \
                    once the construct is classed LOSSY"
                .to_string();
        };
        if !(1..=12).contains(&n) || !(1..=3).contains(&k) {
            return "no such construct or option.".to_string();
        }
        let idx = n - 1;
        let c = &MANIFEST[idx];
        if c.truth != Class::Lossy {
            return format!(
                "{n}. {} crosses {} — no loss to report.",
                c.name,
                c.truth.name()
            );
        }
        self.loss_picks[idx] = Some(k - 1);
        if k - 1 == c.true_loss {
            self.feed_correct(idx);
            format!("{n}. loss noted: {} ✓", c.loss_options[c.true_loss])
        } else {
            self.grade -= 5;
            self.feeder.failure();
            format!(
                "{n}. that is not how it degrades (−5). Grade {}.",
                self.grade.max(0)
            )
        }
    }

    fn lane(&mut self, args: &[&str]) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<usize>().ok()) else {
            return "usage: lane <construct> — run the on-lane render check".to_string();
        };
        if !(1..=12).contains(&n) {
            return "no such construct.".to_string();
        }
        let idx = n - 1;
        let c = &MANIFEST[idx];
        if self.calls[idx] != Some(Class::Exact) {
            return format!(
                "{n}. {} is not classed EXACT — the lane check judges what survives exact.",
                c.name
            );
        }
        self.lane_checked[idx] = true;
        if c.eye_rule && !self.eye_carried {
            format!(
                "{n}. {} crosses EXACT — and renders OFF-LANE: the target's default pupil \
                 overlay rounds the pupils. The eye rule does not cross on its own. \
                 Run: carry {n}",
                c.name
            )
        } else {
            format!("{n}. {} — renders on-lane in the target ✓", c.name)
        }
    }

    fn carry(&mut self, args: &[&str]) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<usize>().ok()) else {
            return "usage: carry <construct> — carry the eye rule across the border".to_string();
        };
        if !(1..=12).contains(&n) {
            return "no such construct.".to_string();
        }
        let idx = n - 1;
        let c = &MANIFEST[idx];
        if !c.eye_rule {
            return format!("{n}. {} carries no style law — it crosses as data.", c.name);
        }
        self.eye_carried = true;
        self.lane_checked[idx] = true;
        self.feed_correct(idx);
        format!(
            "{n}. eye rule carried: heart-shaped pupils, iris keeps its natural colour — \
             the layer renders on-lane in the target ✓"
        )
    }

    fn ship(&mut self) -> String {
        // The border refuses a NO-MAP construct classed as
        // shippable — typed, before any grading.
        for (i, c) in MANIFEST.iter().enumerate() {
            if c.truth == Class::NoMap
                && matches!(self.calls[i], Some(Class::Exact) | Some(Class::Lossy))
            {
                return format!(
                    "BORDER REFUSAL (typed): {}. {} has NO-MAP on moc3 V3_0 — there is \
                     nothing to ship. Reclassify it.",
                    i + 1,
                    c.name
                );
            }
        }
        let mut problems: Vec<String> = Vec::new();
        for (i, c) in MANIFEST.iter().enumerate() {
            if self.calls[i] != Some(c.truth) {
                problems.push(format!("{}. {} is not correctly classed", i + 1, c.name));
            }
            if c.truth == Class::Lossy && self.loss_picks[i] != Some(c.true_loss) {
                problems.push(format!("{}. the loss is not correctly reported", i + 1));
            }
            if c.truth == Class::Exact && !self.lane_checked[i] {
                problems.push(format!("{}. no lane check on an EXACT survivor", i + 1));
            }
        }
        if !self.eye_carried {
            problems
                .push("the eye rule was not carried — the iris layer renders off-lane".to_string());
        }
        if !problems.is_empty() {
            return format!(
                "the manifest does not ship: {} open item(s) — {}",
                problems.len(),
                problems.join("; ")
            );
        }
        if self.grade < GRADE_TO_PASS {
            return format!(
                "Petra grades the loss report {} — under the {} floor. Reset and re-survey.",
                self.grade.max(0),
                GRADE_TO_PASS
            );
        }
        self.shipped = true;
        format!(
            "SHIPPED: the manifest crosses to moc3 V3_0 with every call true, every loss \
             reported, and the eye rule carried. Petra grades the report {}.",
            self.grade.max(0)
        )
    }
}

impl Default for FormatBorder {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "classify",
        label: "Classify",
        args: "<n> <exact|lossy|nomap>",
    },
    ExerciseCommand {
        verb: "loss",
        label: "Loss note",
        args: "<n> <option 1-3>",
    },
    ExerciseCommand {
        verb: "lane",
        label: "Lane check",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "carry",
        label: "Carry eye rule",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "ship",
        label: "Ship the manifest",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for FormatBorder {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P6 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(
            "THE MANIFEST — crossing to moc3 V3_0. Classify every construct; \
             report every loss; lane-check every EXACT survivor.\n",
        );
        for (i, c) in MANIFEST.iter().enumerate() {
            let call = match self.calls[i] {
                Some(cl) => cl.name(),
                None => "—",
            };
            let mark = if self.calls[i].is_some() && self.calls[i] == Some(c.truth) {
                " ✓"
            } else {
                ""
            };
            out.push_str(&format!(
                " {:>2}. {:<52} call: {}{}\n",
                i + 1,
                c.name,
                call,
                mark
            ));
            if c.truth == Class::Lossy && self.calls[i] == Some(Class::Lossy) {
                for (k, opt) in c.loss_options.iter().enumerate() {
                    let picked = if self.loss_picks[i] == Some(k) {
                        " ← noted"
                    } else {
                        ""
                    };
                    out.push_str(&format!("      loss {}: {}{}\n", k + 1, opt, picked));
                }
            }
        }
        out.push_str(&format!(
            "grade {} (floor {}) · eye rule: {}\n",
            self.grade.max(0),
            GRADE_TO_PASS,
            if self.eye_carried {
                "carried ✓"
            } else {
                "not carried"
            }
        ));
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "classify" => self.classify(args),
            "loss" => self.loss(args),
            "lane" => self.lane(args),
            "carry" => self.carry(args),
            "ship" => self.ship(),
            "reset" => {
                *self = Self::new();
                "the manifest is back on the desk, unclassed.".to_string()
            }
            _ => format!("unknown verb '{verb}' — classify, loss, lane, carry, ship, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.shipped
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (i, c) in MANIFEST.iter().enumerate() {
            let class = match c.truth {
                Class::Exact => "exact",
                Class::Lossy => "lossy",
                Class::NoMap => "nomap",
            };
            let n = (i + 1).to_string();
            out.push_str(&self.classify(&[n.as_str(), class]));
            out.push('\n');
            if c.truth == Class::Lossy {
                let k = (c.true_loss + 1).to_string();
                out.push_str(&self.loss(&[n.as_str(), k.as_str()]));
                out.push('\n');
            }
            if c.truth == Class::Exact {
                out.push_str(&self.lane(&[n.as_str()]));
                out.push('\n');
            }
            if c.eye_rule {
                out.push_str(&self.carry(&[n.as_str()]));
                out.push('\n');
            }
        }
        out.push_str(&self.ship());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_truths_are_the_designed_counts() {
        let exact = MANIFEST.iter().filter(|c| c.truth == Class::Exact).count();
        let lossy = MANIFEST.iter().filter(|c| c.truth == Class::Lossy).count();
        let nomap = MANIFEST.iter().filter(|c| c.truth == Class::NoMap).count();
        assert_eq!((exact, lossy, nomap), (6, 2, 4));
        assert_eq!(MANIFEST.iter().filter(|c| c.eye_rule).count(), 1);
    }

    #[test]
    fn solve_ships_the_manifest() {
        let mut ex = FormatBorder::new();
        let _ = ex.solve();
        assert!(ex.passed());
        assert!(ex.grade >= GRADE_TO_PASS);
    }

    #[test]
    fn a_nomap_classed_shippable_is_refused_typed() {
        let mut ex = FormatBorder::new();
        let _ = ex.classify(&["7", "exact"]); // overlay has NO-MAP
        let out = ex.ship();
        assert!(out.contains("BORDER REFUSAL (typed)"), "{out}");
        assert!(!ex.passed());
    }

    #[test]
    fn the_eye_rule_blocks_the_ship_until_carried() {
        let mut ex = FormatBorder::new();
        for (i, c) in MANIFEST.iter().enumerate() {
            let class = match c.truth {
                Class::Exact => "exact",
                Class::Lossy => "lossy",
                Class::NoMap => "nomap",
            };
            let n = (i + 1).to_string();
            let _ = ex.classify(&[n.as_str(), class]);
            if c.truth == Class::Lossy {
                let k = (c.true_loss + 1).to_string();
                let _ = ex.loss(&[n.as_str(), k.as_str()]);
            }
            if c.truth == Class::Exact {
                let _ = ex.lane(&[n.as_str()]);
            }
        }
        let out = ex.ship();
        assert!(out.contains("eye rule was not carried"), "{out}");
        assert!(!ex.passed());
        let _ = ex.carry(&["12"]);
        let out = ex.ship();
        assert!(out.contains("SHIPPED"), "{out}");
        assert!(ex.passed());
    }

    #[test]
    fn wrong_calls_cost_the_grade() {
        let mut ex = FormatBorder::new();
        let _ = ex.classify(&["1", "lossy"]); // parameters cross EXACT
        assert_eq!(ex.grade, 90);
        let _ = ex.classify(&["5", "lossy"]);
        let _ = ex.loss(&["5", "2"]); // wrong degradation
        assert_eq!(ex.grade, 85);
    }
}
