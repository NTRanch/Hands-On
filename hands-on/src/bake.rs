//! P7 — Sprite & GIF Bake: frames that loop.
//!
//! The level's source system is the Lumen sprite baker
//! (CURRICULUM P7). Wren's authored loop — 1200 ms, closed in
//! the core's authoring model — must be baked to a GIF: the
//! player chooses the bake's frame interval, and the baked
//! artifact is judged, not the intention:
//!
//! - **Closure across the bake.** A loop that closes at 10 ms
//!   sampling can open at GIF frame rates: the bake is closed
//!   only when the interval divides the cycle exactly, so the
//!   closing frame lands on the sampling grid with the start
//!   frame's value. An interval that leaves a ragged final
//!   partial frame bakes an open loop — the wrap pops.
//! - **The frame budget.** A GIF bake ships at most
//!   [`FRAME_BUDGET`] frames; finer sampling than the budget
//!   affords is refused.
//! - **Peak survival.** Sampling is selection: the baked
//!   table's peak must keep at least [`PEAK_FLOOR`] of the
//!   authored peak, or the loop's character did not survive
//!   the bake even though its endpoints did.
//! - **The twin-run hash.** The bake runs twice and the
//!   baked tables must hash identical (FNV-1a over the frame
//!   values) — the artifact is the judge.
//!
//! And the style law at GIF resolution: the baker's cheap
//! default reduces the pupil detail pass, and at GIF
//! resolution a reduced heart pupil collapses to a dot —
//! off-lane. Wren refuses the bake until the detail pass is
//! full: a heart pupil is a handful of pixels and still
//! required (CAST.md, the eye rule).

use milking_core::authoring::{Easing, Keyform, Track};

use crate::exercise::{Exercise, ExerciseCommand, Feeder, fnv1a};
use crate::level::LevelDescriptor;

/// The authored loop's cycle, ms.
pub const CYCLE_MS: u32 = 1200;
/// The most frames a GIF bake may ship.
pub const FRAME_BUDGET: usize = 24;
/// The fraction of the authored peak the baked peak must keep.
pub const PEAK_FLOOR: f64 = 0.92;
/// The frame intervals the baker offers, ms.
pub const INTERVALS: [u32; 8] = [40, 50, 80, 90, 100, 120, 150, 200];

/// Wren's authored loop: closed by construction (the core's
/// closure check is the level's first render line).
#[must_use]
pub fn authored_loop() -> Track {
    Track::new(
        CYCLE_MS,
        vec![
            Keyform {
                at_ms: 0,
                value: 0.0,
            },
            Keyform {
                at_ms: 300,
                value: 1.0,
            },
            Keyform {
                at_ms: 600,
                value: 0.35,
            },
            Keyform {
                at_ms: 900,
                value: 0.75,
            },
            Keyform {
                at_ms: CYCLE_MS,
                value: 0.0,
            },
        ],
        Easing::EaseInOut,
    )
    .expect("the authored loop is well-formed")
}

/// One bake of the authored loop at `interval_ms`: the sampled
/// frame values (phases 0, i, 2i, … below the cycle), the
/// closure verdict, the baked peak, and the twin-run hash.
#[derive(Clone, Debug, PartialEq)]
pub struct Bake {
    /// Frame interval, ms.
    pub interval_ms: u32,
    /// Sampled values, one per baked frame.
    pub frames: Vec<f64>,
    /// The interval divides the cycle: the closing frame
    /// lands on-grid with the start value.
    pub closed: bool,
    /// The highest sampled value.
    pub peak: f64,
    /// FNV-1a over the frame table.
    pub hash: u64,
}

/// Bake the authored loop at `interval_ms`. Pure: the same
/// interval always produces the same table, which is what
/// makes the twin-run hash a judge rather than a hope.
#[must_use]
pub fn bake(track: &Track, interval_ms: u32) -> Bake {
    let mut frames = Vec::new();
    let mut phase = 0u32;
    while phase < track.cycle_ms() {
        frames.push(track.evaluate(phase));
        phase += interval_ms.max(1);
    }
    let closed = track.cycle_ms().is_multiple_of(interval_ms.max(1));
    let peak = frames.iter().copied().fold(0.0f64, f64::max);
    let mut bytes = Vec::with_capacity(frames.len() * 8);
    for v in &frames {
        bytes.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    Bake {
        interval_ms,
        frames,
        closed,
        peak,
        hash: fnv1a(&bytes),
    }
}

/// P7 as an [`Exercise`]: set the pupil detail, choose the
/// interval, bake, be judged by the artifact.
pub struct SpriteBake {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    track: Track,
    /// Chosen frame interval, ms (the baker's default: 90 —
    /// a ragged bake, and the level's first lesson).
    interval_ms: u32,
    /// The pupil detail pass is full (the baker's cheap
    /// default is reduced; Wren refuses a reduced bake).
    detail_full: bool,
    /// The last bake's verdict lines.
    last: Option<Bake>,
    /// A lawful bake has shipped.
    baked: bool,
    /// The passing bake already fed its successes.
    fed_pass: bool,
}

impl SpriteBake {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Playroom, 7);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            track: authored_loop(),
            interval_ms: 90,
            detail_full: false,
            last: None,
            baked: false,
            fed_pass: false,
        }
    }

    fn rate(&mut self, args: &[&str]) -> String {
        let Some(ms) = args.first().and_then(|a| a.parse::<u32>().ok()) else {
            return format!(
                "usage: rate <ms> — the baker offers {}",
                INTERVALS
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join("/")
            );
        };
        if !INTERVALS.contains(&ms) {
            return format!("the baker does not offer {ms} ms frames.");
        }
        self.interval_ms = ms;
        self.last = None;
        format!(
            "frame interval {} ms → {} frames over the {} ms cycle",
            ms,
            CYCLE_MS.div_ceil(ms),
            CYCLE_MS
        )
    }

    fn detail(&mut self, args: &[&str]) -> String {
        match args.first().copied() {
            Some("full") => {
                self.detail_full = true;
                "pupil detail pass: FULL — the heart pupil survives at GIF resolution.".to_string()
            }
            Some("reduced") => {
                self.detail_full = false;
                "pupil detail pass: reduced — faster, and the heart pupil collapses to a dot."
                    .to_string()
            }
            _ => "usage: detail <full|reduced>".to_string(),
        }
    }

    fn bake_now(&mut self) -> String {
        if !self.detail_full {
            self.feeder.failure();
            return "WREN REFUSES THE BAKE: the pupil detail pass is reduced — at GIF \
                    resolution the heart pupil is a handful of pixels and still required. \
                    Run: detail full"
                .to_string();
        }
        let a = bake(&self.track, self.interval_ms);
        let b = bake(&self.track, self.interval_ms);
        let twin_ok = a.hash == b.hash && a == b;
        let budget_ok = a.frames.len() <= FRAME_BUDGET;
        let authored_peak = 1.0f64;
        let peak_ok = a.peak >= authored_peak * PEAK_FLOOR;
        let mut verdicts = vec![
            format!(
                "closure across the bake: {}",
                if a.closed {
                    "CLOSED — the closing frame lands on-grid".to_string()
                } else {
                    format!(
                        "OPEN — {} ms does not divide {} ms; the final partial frame pops at the wrap",
                        a.interval_ms, CYCLE_MS
                    )
                }
            ),
            format!(
                "frames: {} (budget {}) {}",
                a.frames.len(),
                FRAME_BUDGET,
                if budget_ok { "✓" } else { "✗ OVER BUDGET" }
            ),
            format!(
                "baked peak {:.3} (authored {:.1}, floor {:.2}) {}",
                a.peak,
                authored_peak,
                authored_peak * PEAK_FLOOR,
                if peak_ok {
                    "✓"
                } else {
                    "✗ THE PEAK DID NOT SURVIVE SAMPLING"
                }
            ),
            format!(
                "twin-run hash {:016x} / {:016x} {}",
                a.hash,
                b.hash,
                if twin_ok {
                    "identical ✓"
                } else {
                    "DIVERGED ✗"
                }
            ),
        ];
        let pass = a.closed && budget_ok && peak_ok && twin_ok;
        self.last = Some(a);
        if pass {
            self.baked = true;
            if !self.fed_pass {
                self.fed_pass = true;
                self.feeder.success();
                self.feeder.success();
            }
            verdicts.push(
                "BAKED: the loop closes across the bake, inside budget, peak intact, \
                 twin-identical — and the heart pupil is still a heart at GIF size."
                    .to_string(),
            );
        } else {
            self.feeder.failure();
            verdicts.push("NOT SHIPPED: the artifact is the judge — fix the bake.".to_string());
        }
        verdicts.join("\n")
    }
}

impl Default for SpriteBake {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "rate",
        label: "Frame interval",
        args: "<ms>",
    },
    ExerciseCommand {
        verb: "detail",
        label: "Pupil detail",
        args: "<full|reduced>",
    },
    ExerciseCommand {
        verb: "bake",
        label: "Bake the GIF",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for SpriteBake {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P7 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "the authored loop: {} ms, EaseInOut, keyforms at 0/300/600/900/{} ms, \
             closure in the authoring model: {}\n",
            CYCLE_MS,
            CYCLE_MS,
            if self.track.check_closure().is_ok() {
                "CLOSED"
            } else {
                "OPEN"
            }
        ));
        out.push_str(&format!(
            "bake settings: interval {} ms (offers {}) · pupil detail {} · frames at this \
             rate: {}\n",
            self.interval_ms,
            INTERVALS
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("/"),
            if self.detail_full { "FULL" } else { "reduced" },
            CYCLE_MS.div_ceil(self.interval_ms)
        ));
        if let Some(b) = &self.last {
            out.push_str(&format!(
                "last bake: {} frames · closed {} · peak {:.3} · hash {:016x}\n",
                b.frames.len(),
                b.closed,
                b.peak,
                b.hash
            ));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "rate" => self.rate(args),
            "detail" => self.detail(args),
            "bake" => self.bake_now(),
            "reset" => {
                *self = Self::new();
                "the bakehouse is reset: Wren's loop back on the light table.".to_string()
            }
            _ => format!("unknown verb '{verb}' — rate, detail, bake, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.baked
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        out.push_str(&self.detail(&["full"]));
        out.push('\n');
        out.push_str(&self.rate(&["50"]));
        out.push('\n');
        out.push_str(&self.bake_now());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authored_loop_closes_in_the_model() {
        assert!(authored_loop().check_closure().is_ok());
    }

    #[test]
    fn a_dividing_interval_bakes_closed_and_twin_identical() {
        let t = authored_loop();
        let a = bake(&t, 50);
        let b = bake(&t, 50);
        assert!(a.closed);
        assert_eq!(a.frames.len(), 24);
        assert_eq!(a, b, "the bake is deterministic");
        assert_eq!(a.peak, 1.0, "50 ms sampling lands on the 300 ms peak");
    }

    #[test]
    fn a_ragged_interval_bakes_open() {
        let t = authored_loop();
        let a = bake(&t, 90);
        assert!(!a.closed, "90 does not divide 1200 — the wrap pops");
    }

    #[test]
    fn a_coarse_interval_loses_the_peak() {
        let t = authored_loop();
        let a = bake(&t, 200);
        assert!(a.closed);
        assert!(
            a.peak < PEAK_FLOOR,
            "200 ms sampling steps over the peak: {:.3}",
            a.peak
        );
    }

    #[test]
    fn solve_bakes_a_lawful_gif() {
        let mut ex = SpriteBake::new();
        let _ = ex.solve();
        assert!(ex.passed());
    }

    #[test]
    fn the_baker_refuses_a_reduced_pupil() {
        let mut ex = SpriteBake::new();
        let out = ex.bake_now();
        assert!(out.contains("REFUSES"), "{out}");
        assert!(!ex.passed());
    }

    #[test]
    fn an_over_budget_bake_does_not_ship() {
        let mut ex = SpriteBake::new();
        let _ = ex.detail(&["full"]);
        let _ = ex.rate(&["40"]); // 30 frames > 24 budget
        let out = ex.bake_now();
        assert!(out.contains("OVER BUDGET"), "{out}");
        assert!(!ex.passed());
    }
}
