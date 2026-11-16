//! P8 — Funscript Timeline: the authored curve, the lawful
//! emission.
//!
//! The level's source systems are the Lumen funscript writer
//! and the `torogao-haptics` player (CURRICULUM P8). Noor's
//! motion curve — authored in the core's track model — is
//! sampled to a funscript timeline (`at` ms / `pos` 0..=100),
//! then played through the router contract of P5: the same
//! [`Router`], the same pure `decide()`. What reaches the
//! device is the **lawful emission**, and the level's lesson
//! is the difference between the two: the authored peak is
//! pos 100 (strength 20 on the wire scale); this shift's
//! brief configures the ceiling at [`BRIEF_CEILING`], so the
//! lawful peak is pos 60 — and every clamp on the way is
//! reported, counted and named, never silent (the ache
//! contract's rule, P5).
//!
//! Playing the timeline advances the router's clock six
//! ticks per 100 ms step (60 Hz), so the whole 2000 ms curve
//! spans 120 ticks — inside the watchdog's 300, with the
//! arm's heartbeat. An emission attempted unarmed or
//! unconnected is denied by the gate itself, typed.

use milking_core::authoring::{Easing, Keyform, Track};

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;
use crate::router::Router;

/// The authored curve's cycle, ms.
pub const CYCLE_MS: u32 = 2000;
/// The sampling step for the funscript timeline, ms.
pub const SAMPLE_MS: u32 = 100;
/// This shift's configured ceiling (wire scale 0..=20).
pub const BRIEF_CEILING: u8 = 12;

/// Noor's authored motion curve: closed, peaking at 1.0.
#[must_use]
pub fn authored_curve() -> Track {
    Track::new(
        CYCLE_MS,
        vec![
            Keyform {
                at_ms: 0,
                value: 0.0,
            },
            Keyform {
                at_ms: 500,
                value: 1.0,
            },
            Keyform {
                at_ms: 1000,
                value: 0.2,
            },
            Keyform {
                at_ms: 1500,
                value: 0.9,
            },
            Keyform {
                at_ms: CYCLE_MS,
                value: 0.0,
            },
        ],
        Easing::Smooth,
    )
    .expect("the authored curve is well-formed")
}

/// One funscript action: a position at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    /// Milliseconds from the timeline's start.
    pub at: u32,
    /// Position, 0..=100.
    pub pos: u8,
}

/// Sample the curve to a funscript timeline: one action per
/// [`SAMPLE_MS`] step, the endpoint omitted (it duplicates
/// the start of the next loop).
#[must_use]
pub fn sample(curve: &Track) -> Vec<Action> {
    let mut actions = Vec::new();
    let mut phase = 0u32;
    while phase < curve.cycle_ms() {
        let pos = (curve.evaluate(phase) * 100.0).round().clamp(0.0, 100.0) as u8;
        actions.push(Action { at: phase, pos });
        phase += SAMPLE_MS;
    }
    actions
}

/// The timeline as funscript JSON — the artifact the writer
/// ships, byte-stable for a given curve.
#[must_use]
pub fn funscript_json(actions: &[Action]) -> String {
    let mut out =
        String::from("{\"version\":\"1.0\",\"inverted\":false,\"range\":90,\"actions\":[");
    for (i, a) in actions.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!("{{\"at\":{},\"pos\":{}}}", a.at, a.pos));
    }
    out.push_str("]}");
    out
}

/// P8 as an [`Exercise`]: sample the curve, bring the line
/// up, set the brief's ceiling, arm, emit — and read the
/// authored-vs-lawful report.
pub struct FunscriptTimeline {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    curve: Track,
    router: Router,
    /// The sampled timeline, once `sample` has run.
    timeline: Option<Vec<Action>>,
    /// The last emission report's closing verdict.
    emitted_lawful: bool,
    /// The passing emission already fed its successes.
    fed_pass: bool,
}

impl FunscriptTimeline {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Playroom, 8);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            curve: authored_curve(),
            router: Router::new(),
            timeline: None,
            emitted_lawful: false,
            fed_pass: false,
        }
    }

    fn do_sample(&mut self) -> String {
        let actions = sample(&self.curve);
        let peak = actions.iter().map(|a| a.pos).max().unwrap_or(0);
        let json = funscript_json(&actions);
        self.timeline = Some(actions);
        format!(
            "sampled: {} actions at {} ms steps · authored peak pos {} · timeline {} bytes",
            self.timeline.as_ref().map_or(0, Vec::len),
            SAMPLE_MS,
            peak,
            json.len()
        )
    }

    fn do_ceiling(&mut self, args: &[&str]) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<u8>().ok()) else {
            return "usage: ceiling <1-20>".to_string();
        };
        match self.router.set_ceiling(n) {
            Ok(()) => format!(
                "ceiling configured at {n} (the brief calls {})",
                BRIEF_CEILING
            ),
            Err(e) => e.ruling(),
        }
    }

    fn emit(&mut self) -> String {
        let Some(actions) = self.timeline.clone() else {
            return "nothing to emit — sample the curve first.".to_string();
        };
        let mut lines = Vec::new();
        let mut clamped: Vec<String> = Vec::new();
        let mut emitted_peak = 0u8;
        for a in &actions {
            // 100 ms of timeline is 6 ticks of the router's
            // 60 Hz clock; the emission walks the same clock
            // the watchdog watches.
            self.router.advance(6);
            let strength = a.pos / 5;
            match self.router.emit(strength) {
                Ok(allow) => {
                    let emitted_pos = allow.effective * 5;
                    emitted_peak = emitted_peak.max(emitted_pos);
                    if allow.clamped {
                        clamped.push(format!(
                            "at {} ms: authored pos {} (strength {}) → emitted pos {}",
                            a.at, a.pos, strength, emitted_pos
                        ));
                    }
                }
                Err(e) => {
                    self.feeder.failure();
                    return format!("the emission stops at {} ms — {}", a.at, e.ruling());
                }
            }
        }
        lines.push(format!(
            "emitted {} actions through the gate · {} clamped (reported, never silent)",
            actions.len(),
            clamped.len()
        ));
        for c in &clamped {
            lines.push(format!("  clamp: {c}"));
        }
        lines.push(format!(
            "authored peak pos 100 → lawful peak pos {emitted_peak} at ceiling {}",
            self.router.ceiling()
        ));
        if self.router.ceiling() == BRIEF_CEILING {
            self.emitted_lawful = true;
            if !self.fed_pass {
                self.fed_pass = true;
                self.feeder.success();
                self.feeder.success();
            }
            lines.push(
                "Noor's verdict: that is the lawful emission — the curve, as the contract \
                 allows it to be felt. The difference above is the lesson."
                    .to_string(),
            );
        } else if self.router.ceiling() > BRIEF_CEILING {
            self.feeder.failure();
            lines.push(format!(
                "Noor's verdict: wire-lawful, brief-broken — the contract allows 20, but \
                 this shift's device is configured for {BRIEF_CEILING}. You would have \
                 overdriven it."
            ));
        } else {
            self.feeder.failure();
            lines.push(format!(
                "Noor's verdict: under-delivered — the brief calls {BRIEF_CEILING}; the \
                 curve was authored to be felt closer than this."
            ));
        }
        lines.join("\n")
    }
}

impl Default for FunscriptTimeline {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "sample",
        label: "Sample the curve",
        args: "",
    },
    ExerciseCommand {
        verb: "connect",
        label: "Connect the line",
        args: "",
    },
    ExerciseCommand {
        verb: "ceiling",
        label: "Set ceiling",
        args: "<1-20>",
    },
    ExerciseCommand {
        verb: "arm",
        label: "Arm the gate",
        args: "",
    },
    ExerciseCommand {
        verb: "emit",
        label: "Emit the timeline",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for FunscriptTimeline {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P8 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "the authored curve: {} ms, Smooth, peaks 1.0 / 0.9 · the brief: ceiling {} \
             on the wire scale (hard max 20)\n",
            CYCLE_MS, BRIEF_CEILING
        ));
        match &self.timeline {
            Some(actions) => {
                out.push_str(&format!(
                    "timeline: {} actions · {}\n",
                    actions.len(),
                    funscript_json(actions)
                ));
            }
            None => out.push_str("timeline: not sampled yet — run: sample\n"),
        }
        out.push_str(&format!(
            "router: {:?} · ceiling {} · emitted {}\n",
            self.router.state(),
            self.router.ceiling(),
            self.router.emitted()
        ));
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "sample" => self.do_sample(),
            "connect" => {
                self.router.connect();
                "the line is up: a target is configured.".to_string()
            }
            "ceiling" => self.do_ceiling(args),
            "arm" => {
                self.router.arm();
                format!("gate state: {:?}", self.router.state())
            }
            "emit" => self.emit(),
            "reset" => {
                *self = Self::new();
                "the studio resets: curve unplayed, line down.".to_string()
            }
            _ => format!("unknown verb '{verb}' — sample, connect, ceiling, arm, emit, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.emitted_lawful
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        out.push_str(&self.do_sample());
        out.push('\n');
        out.push_str(&self.apply("connect", &[]));
        out.push('\n');
        out.push_str(&self.do_ceiling(&[BRIEF_CEILING.to_string().as_str()]));
        out.push('\n');
        out.push_str(&self.apply("arm", &[]));
        out.push('\n');
        out.push_str(&self.emit());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_produces_the_funscript_timeline() {
        let actions = sample(&authored_curve());
        assert_eq!(actions.len(), (CYCLE_MS / SAMPLE_MS) as usize);
        assert_eq!(
            actions[5],
            Action { at: 500, pos: 100 },
            "the authored peak"
        );
        assert_eq!(actions[0], Action { at: 0, pos: 0 });
        let json = funscript_json(&actions);
        assert!(json.starts_with("{\"version\":\"1.0\""), "{json}");
        assert!(json.contains("\"at\":500,\"pos\":100"), "{json}");
    }

    #[test]
    fn solve_emits_the_lawful_timeline() {
        let mut ex = FunscriptTimeline::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert!(out.contains("lawful peak pos 60"), "{out}");
        assert!(out.contains("clamp:"), "the clamps are reported: {out}");
    }

    #[test]
    fn the_hard_ceiling_is_wire_lawful_but_brief_broken() {
        let mut ex = FunscriptTimeline::new();
        let _ = ex.do_sample();
        let _ = ex.apply("connect", &[]);
        let _ = ex.do_ceiling(&["20"]);
        let _ = ex.apply("arm", &[]);
        let out = ex.emit();
        assert!(out.contains("brief-broken"), "{out}");
        assert!(!ex.passed());
    }

    #[test]
    fn an_unarmed_emission_is_denied_by_the_gate() {
        let mut ex = FunscriptTimeline::new();
        let _ = ex.do_sample();
        let out = ex.emit();
        assert!(out.contains("denied"), "{out}");
        assert!(!ex.passed());
    }
}
