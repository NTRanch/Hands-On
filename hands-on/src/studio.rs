//! P4 — Loop Studio, completed (CURRICULUM P4).
//!
//! The playable slice proved the studio's core gate on Betsy:
//! author a keyform loop, bake it at 10 ms, and pass only if
//! the loop **closes** and a **twin-run bake** comes out
//! byte-identical. The full level moves into Mireille's studio
//! and adds what a working animator is actually briefed on:
//! three briefs, in order —
//!
//! 1. **Close the loop.** Closure + twin-run only; tempo is
//!    reported, not gated. (The slice's gate, kept whole.)
//! 2. **The called tempo.** Smooth easing, an 800 ms cycle,
//!    tempo score ≥ 90 against the call.
//! 3. **The high peak.** EaseInOut, a 1200 ms cycle, and the
//!    loop must actually *reach* — baked peak ≥ 0.8.
//!
//! [`evaluate`] is the one judge, shared by this engine and
//! both shells (SPEC §6.3's boundary discipline): closure from
//! the core's own `check_closure`, the twin from two bakes
//! hashed with the same FNV-1a the slice used, tempo from the
//! core's `tempo_score`, the peak read off the baked table —
//! never off the keyforms, because the bake is the artifact an
//! engine plays.

use milking_core::authoring::{Easing, Keyform, Track};

use crate::exercise::{Exercise, ExerciseCommand, Feeder, fnv1a};
use crate::level::{LevelDescriptor, Track as LevelTrack, descriptor};

/// The studio's named bake seed (the slice's seed, kept: every
/// run in this studio starts from it).
pub const SEED: &str = "betsy-loop-a1";
/// The bake step the twin-run gate compares at.
pub const BAKE_STEP_MS: u32 = 10;

/// One of Mireille's briefs: what a submitted loop must prove.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brief {
    /// The brief's name, as she calls it.
    pub name: &'static str,
    /// Required easing, when the brief calls one.
    pub easing: Option<Easing>,
    /// The called cycle length, when the brief calls one.
    pub cycle_ms: Option<u32>,
    /// Minimum tempo score against the called cycle.
    pub min_tempo: Option<f64>,
    /// Minimum baked peak.
    pub min_peak: Option<f64>,
}

/// The three briefs, in the order she sets them.
pub const BRIEFS: [Brief; 3] = [
    Brief {
        name: "close the loop",
        easing: None,
        cycle_ms: None,
        min_tempo: None,
        min_peak: None,
    },
    Brief {
        name: "the called tempo",
        easing: Some(Easing::Smooth),
        cycle_ms: Some(800),
        min_tempo: Some(90.0),
        min_peak: None,
    },
    Brief {
        name: "the high peak",
        easing: Some(Easing::EaseInOut),
        cycle_ms: Some(1200),
        min_tempo: None,
        min_peak: Some(0.8),
    },
];

/// One judged evaluation of a track against a brief.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evaluation {
    /// Loop closure held (end value == start value).
    pub closed: bool,
    /// The twin bakes came out byte-identical.
    pub twin_ok: bool,
    /// FNV-1a of the first bake's frame bytes.
    pub hash_a: u64,
    /// FNV-1a of the second bake's frame bytes.
    pub hash_b: u64,
    /// Baked frame count at [`BAKE_STEP_MS`].
    pub frames: usize,
    /// Tempo score against the brief's called cycle (or 100
    /// against the track's own cycle when none is called).
    pub tempo: f64,
    /// The highest value in the baked table.
    pub peak: f64,
    /// The easing matched the brief's call.
    pub easing_ok: bool,
    /// The tempo met the brief's floor, when it sets one.
    pub tempo_ok: bool,
    /// The peak met the brief's floor, when it sets one.
    pub peak_ok: bool,
    /// Every check the brief sets passed.
    pub passed: bool,
}

/// Judge one track against one brief — the studio's only
/// gate, pure and shared.
#[must_use]
pub fn evaluate(track: &Track, brief: &Brief) -> Evaluation {
    let closed = track.check_closure().is_ok();
    let bake = |t: &Track| {
        t.bake(BAKE_STEP_MS).map(|table| {
            let bytes: Vec<u8> = table.iter().flat_map(|v| v.to_le_bytes()).collect();
            (table, bytes)
        })
    };
    let (twin_ok, hash_a, hash_b, frames, peak) = match (bake(track), bake(track)) {
        (Ok((table, a)), Ok((_, b))) => (
            a == b,
            fnv1a(&a),
            fnv1a(&b),
            table.len(),
            table.iter().copied().fold(0.0_f64, f64::max),
        ),
        _ => (false, 0, 0, 0, 0.0),
    };
    let tempo = track.tempo_score(brief.cycle_ms.unwrap_or_else(|| track.cycle_ms()));
    let easing_ok = brief.easing.is_none_or(|e| e == track.easing());
    let tempo_ok = brief.min_tempo.is_none_or(|m| tempo >= m);
    let peak_ok = brief.min_peak.is_none_or(|m| peak >= m);
    Evaluation {
        closed,
        twin_ok,
        hash_a,
        hash_b,
        frames,
        tempo,
        peak,
        easing_ok,
        tempo_ok,
        peak_ok,
        passed: closed && twin_ok && easing_ok && tempo_ok && peak_ok,
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "brief",
        label: "Show the brief",
        args: "",
    },
    ExerciseCommand {
        verb: "run",
        label: "Run a loop",
        args: "<cycle_ms> <easing> <ms=value,...>",
    },
];

/// The P4 engine: three briefs in Mireille's studio.
pub struct LoopStudio {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    brief_idx: usize,
    last: Option<Evaluation>,
    passed: bool,
    log: Vec<String>,
}

impl LoopStudio {
    /// A fresh studio, on the first brief.
    #[must_use]
    pub fn new() -> Self {
        let descriptor = descriptor(LevelTrack::Playroom, 4);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            brief_idx: 0,
            last: None,
            passed: false,
            log: vec![format!(
                "Mireille's studio (seed {SEED}). Brief 1 of 3: {}.",
                BRIEFS[0].name
            )],
        }
    }

    /// The brief currently on the desk (the last one, once all
    /// three are done).
    #[must_use]
    pub fn current_brief(&self) -> &'static Brief {
        &BRIEFS[self.brief_idx.min(2)]
    }

    /// Briefs passed so far.
    #[must_use]
    pub fn briefs_done(&self) -> usize {
        self.brief_idx
    }

    /// Judge one authored track against the current brief.
    pub fn run_track(&mut self, track: &Track) -> Evaluation {
        let ev = evaluate(track, self.current_brief());
        self.last = Some(ev);
        if ev.passed {
            self.feeder.success();
            self.brief_idx += 1;
            if self.brief_idx >= BRIEFS.len() {
                self.passed = true;
                self.log.push(
                    "all three briefs pass — the studio is yours. Mireille signs the loop card."
                        .to_string(),
                );
            } else {
                self.log.push(format!(
                    "brief {} passes. Next: {}.",
                    self.brief_idx, BRIEFS[self.brief_idx].name
                ));
            }
        } else {
            self.feeder.failure();
            let mut failed = Vec::new();
            if !ev.closed {
                failed.push("the loop does not close");
            }
            if !ev.twin_ok {
                failed.push("twin runs diverged");
            }
            if !ev.easing_ok {
                failed.push("wrong easing for the brief");
            }
            if !ev.tempo_ok {
                failed.push("tempo under the call");
            }
            if !ev.peak_ok {
                failed.push("the peak never arrives");
            }
            self.log.push(format!(
                "brief {} refused: {}.",
                self.brief_idx + 1,
                failed.join("; ")
            ));
        }
        ev
    }

    fn parse_and_run(&mut self, args: &[&str]) -> String {
        if args.len() < 3 {
            return "usage: run <cycle_ms> <linear|smooth|easeinout|hold> <ms=value,...>"
                .to_string();
        }
        let cycle_ms: u32 = args[0].parse().unwrap_or(0);
        let easing = match args[1] {
            "smooth" => Easing::Smooth,
            "easeinout" => Easing::EaseInOut,
            "hold" => Easing::Hold,
            _ => Easing::Linear,
        };
        let mut keyforms = Vec::new();
        for pair in args[2].split(',') {
            let mut it = pair.split('=');
            if let (Some(ms), Some(v)) = (it.next(), it.next())
                && let (Ok(ms), Ok(v)) = (ms.parse::<u32>(), v.parse::<f64>())
            {
                keyforms.push(Keyform {
                    at_ms: ms,
                    value: v,
                });
            }
        }
        match Track::new(cycle_ms, keyforms, easing) {
            Ok(track) => {
                let ev = self.run_track(&track);
                format!(
                    "closure {} · twin {:016x}/{:016x} {} · tempo {:.0} · peak {:.2} → brief {}",
                    if ev.closed { "PASS" } else { "FAIL" },
                    ev.hash_a,
                    ev.hash_b,
                    if ev.twin_ok { "identical" } else { "DIVERGED" },
                    ev.tempo,
                    ev.peak,
                    if ev.passed { "PASSES" } else { "refused" }
                )
            }
            Err(e) => format!("track rejected: {e:?}"),
        }
    }
}

impl Default for LoopStudio {
    fn default() -> Self {
        Self::new()
    }
}

impl Exercise for LoopStudio {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "brief" => {
                let b = self.current_brief();
                let mut line = format!("brief {} of 3: {}", self.brief_idx + 1, b.name);
                if let Some(e) = b.easing {
                    line.push_str(&format!(" · easing {e:?}"));
                }
                if let Some(c) = b.cycle_ms {
                    line.push_str(&format!(" · cycle {c} ms"));
                }
                if let Some(t) = b.min_tempo {
                    line.push_str(&format!(" · tempo ≥ {t:.0}"));
                }
                if let Some(p) = b.min_peak {
                    line.push_str(&format!(" · peak ≥ {p:.1}"));
                }
                line
            }
            "run" => self.parse_and_run(args),
            _ => format!("unknown command: {verb}"),
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P4 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "seed {SEED} · briefs passed {}/3 · current brief: {}\n",
            self.brief_idx.min(3),
            self.current_brief().name
        ));
        if let Some(ev) = &self.last {
            out.push_str(&format!(
                "last run: closure {} · twin {} ({} frames @{} ms) · tempo {:.0} · peak {:.2}\n",
                if ev.closed { "PASS" } else { "FAIL" },
                if ev.twin_ok { "identical" } else { "DIVERGED" },
                ev.frames,
                BAKE_STEP_MS,
                ev.tempo,
                ev.peak
            ));
        }
        if self.passed {
            out.push_str("*** LEVEL COMPLETE — three briefs, three clean loops ***\n");
        }
        for line in self.log.iter().rev().take(3).rev() {
            out.push_str(&format!("  · {line}\n"));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn passed(&self) -> bool {
        self.passed
    }

    fn solve(&mut self) -> String {
        let lawful = [
            (
                1000,
                Easing::Smooth,
                vec![(0, 0.0), (400, 1.0), (1000, 0.0)],
            ),
            (800, Easing::Smooth, vec![(0, 0.0), (300, 1.0), (800, 0.0)]),
            (
                1200,
                Easing::EaseInOut,
                vec![(0, 0.0), (500, 0.9), (1200, 0.0)],
            ),
        ];
        let mut out = String::new();
        for (cycle, easing, keys) in lawful {
            let keyforms: Vec<Keyform> = keys
                .iter()
                .map(|(at_ms, value)| Keyform {
                    at_ms: *at_ms,
                    value: *value,
                })
                .collect();
            let track = Track::new(cycle, keyforms, easing).expect("lawful track is valid");
            let ev = self.run_track(&track);
            out.push_str(&format!(
                "brief run: closure {} · tempo {:.0} · peak {:.2} · passed {}\n",
                ev.closed, ev.tempo, ev.peak, ev.passed
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(cycle: u32, easing: Easing, keys: &[(u32, f64)]) -> Track {
        Track::new(
            cycle,
            keys.iter()
                .map(|(at_ms, value)| Keyform {
                    at_ms: *at_ms,
                    value: *value,
                })
                .collect(),
            easing,
        )
        .unwrap()
    }

    #[test]
    fn the_three_briefs_pass_in_order() {
        let mut level = LoopStudio::new();
        let out = level.solve();
        assert!(level.passed(), "{out}");
        assert_eq!(level.briefs_done(), 3);
    }

    #[test]
    fn an_open_loop_fails_closure_and_spills() {
        let mut level = LoopStudio::new();
        let open = track(1000, Easing::Smooth, &[(0, 0.0), (400, 1.0), (1000, 0.4)]);
        let ev = level.run_track(&open);
        assert!(!ev.closed);
        assert!(!ev.passed);
        assert_eq!(
            level.briefs_done(),
            0,
            "a refused loop does not advance the brief"
        );
        assert_eq!(level.feeder.engine().snapshot().spills, 1);
    }

    #[test]
    fn brief_two_calls_the_tempo_and_the_easing() {
        let mut level = LoopStudio::new();
        let b1 = track(1000, Easing::Smooth, &[(0, 0.0), (400, 1.0), (1000, 0.0)]);
        assert!(level.run_track(&b1).passed);
        // Right cycle, wrong easing: refused.
        let wrong_easing = track(800, Easing::Linear, &[(0, 0.0), (300, 1.0), (800, 0.0)]);
        let ev = level.run_track(&wrong_easing);
        assert!(!ev.easing_ok);
        assert!(!ev.passed);
        // Right easing, lazy cycle: tempo under the call.
        let lazy = track(1000, Easing::Smooth, &[(0, 0.0), (400, 1.0), (1000, 0.0)]);
        let ev = level.run_track(&lazy);
        assert!(ev.easing_ok);
        assert!(!ev.tempo_ok, "tempo {:.0} must miss the 90 floor", ev.tempo);
        assert!(!ev.passed);
        assert_eq!(level.briefs_done(), 1);
    }

    #[test]
    fn brief_three_demands_the_peak() {
        let mut level = LoopStudio::new();
        let b1 = track(1000, Easing::Smooth, &[(0, 0.0), (400, 1.0), (1000, 0.0)]);
        assert!(level.run_track(&b1).passed);
        let b2 = track(800, Easing::Smooth, &[(0, 0.0), (300, 1.0), (800, 0.0)]);
        assert!(level.run_track(&b2).passed);
        let low_peak = track(
            1200,
            Easing::EaseInOut,
            &[(0, 0.0), (500, 0.5), (1200, 0.0)],
        );
        let ev = level.run_track(&low_peak);
        assert!(!ev.peak_ok);
        assert!(!ev.passed);
        assert!(!level.passed());
    }

    #[test]
    fn evaluate_is_deterministic() {
        let t = track(1000, Easing::Smooth, &[(0, 0.0), (400, 1.0), (1000, 0.0)]);
        assert_eq!(evaluate(&t, &BRIEFS[0]), evaluate(&t, &BRIEFS[0]));
    }
}
