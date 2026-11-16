//! P2 — Fixed-Step Rhythm: Strobe's beat-sync, played on a
//! deterministic tick grid (CURRICULUM P2).
//!
//! The chart is sixteen beats on the core's own grid — one beat
//! per ideal interval (30 ticks at 60 Hz). The exercise engine
//! counts a hit only if it lands inside the tick window the
//! *core* defines (Perfect ≤ 6 ticks, Good ≤ 12 — `milking-core`
//! Config), never against wall time: rendering frame rate is
//! provably irrelevant because there is no wall clock here, only
//! the level's tick. Two rounds make the frame/tick difference
//! felt: the **frame-perfect** round passes on in-window hits;
//! the **tick-perfect** round also demands Perfects.
//!
//! Every hit is a stimulation event shaped like a haptics
//! envelope — an instant attack and an exponential decay,
//! clamped at the router's 0.20 ceiling — and combo streaks of
//! four or more raise Sable's gain by half until the first
//! miss, exactly the curriculum's combo rule.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::{LevelDescriptor, Track, descriptor};

/// Beats per round.
pub const BEATS_PER_ROUND: u64 = 16;
/// In-window hits a round needs to pass.
pub const HITS_TO_PASS: u64 = 12;
/// Perfects the tick-perfect round demands.
pub const PERFECTS_TO_PASS: u64 = 8;
/// Combo streak that engages the temporary gain raise.
pub const COMBO_FOR_BOOST: u64 = 4;
/// The gain multiplier while a combo streak holds.
pub const BOOST_GAIN_FACTOR: f64 = 1.5;

/// The core's Perfect window, in ticks (Config mirrors it).
const PERFECT_WINDOW: u64 = 6;
/// The core's Good window, in ticks.
const GOOD_WINDOW: u64 = 12;
/// Envelope decay per tick after a hit's attack.
const ENVELOPE_DECAY: f64 = 0.92;
/// The router ceiling the envelope clamps at.
const CEILING: f64 = 0.20;

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "wait",
        label: "Wait",
        args: "[ticks]",
    },
    ExerciseCommand {
        verb: "hit",
        label: "Hit the beat",
        args: "",
    },
    ExerciseCommand {
        verb: "next",
        label: "Next round",
        args: "",
    },
    ExerciseCommand {
        verb: "restart",
        label: "Restart round",
        args: "",
    },
];

/// Which round the chart is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Round {
    /// In-window hits pass.
    FramePerfect,
    /// In-window hits plus Perfects pass.
    TickPerfect,
}

impl Round {
    fn name(self) -> &'static str {
        match self {
            Round::FramePerfect => "frame-perfect",
            Round::TickPerfect => "tick-perfect",
        }
    }
}

/// The P2 engine.
pub struct BeatSync {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    round: Round,
    now: u64,
    next_beat: u64,
    perfects: u64,
    goods: u64,
    misses: u64,
    strays: u64,
    combo: u64,
    best_combo: u64,
    boosted: bool,
    round_over: bool,
    round_passed: bool,
    passed: bool,
    envelope: Option<(f64, u64)>,
    log: Vec<String>,
}

impl BeatSync {
    /// A fresh chart on Sable, round one.
    #[must_use]
    pub fn new() -> Self {
        let descriptor = descriptor(Track::Playroom, 2);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            round: Round::FramePerfect,
            now: 0,
            next_beat: 0,
            perfects: 0,
            goods: 0,
            misses: 0,
            strays: 0,
            combo: 0,
            best_combo: 0,
            boosted: false,
            round_over: false,
            round_passed: false,
            passed: false,
            envelope: None,
            log: vec!["Sable cues the chart: sixteen beats, one per ideal interval.".to_string()],
        }
    }

    /// The tick beat `k` lands on (the first beat is one
    /// interval in, so the player hears the grid before it).
    fn beat_tick(k: u64) -> u64 {
        (k + 1) * 30
    }

    fn hits(&self) -> u64 {
        self.perfects + self.goods
    }

    fn judged(&self) -> u64 {
        self.hits() + self.misses
    }

    /// The current envelope value: the last hit's peak, decayed
    /// to `now`, clamped at the router ceiling.
    #[must_use]
    pub fn envelope_now(&self) -> f64 {
        match self.envelope {
            Some((peak, at)) if self.now >= at => {
                (peak * ENVELOPE_DECAY.powi((self.now - at) as i32)).min(CEILING)
            }
            _ => 0.0,
        }
    }

    fn unboost(&mut self) {
        if self.boosted {
            self.boosted = false;
            let profile = self.descriptor.host.profile;
            self.feeder.engine_mut().sim_mut().set_profile(profile);
        }
    }

    fn break_combo(&mut self) {
        self.combo = 0;
        self.unboost();
    }

    /// Process every beat whose window has closed unhit.
    fn process_misses(&mut self) {
        while self.next_beat < BEATS_PER_ROUND
            && self.now > Self::beat_tick(self.next_beat) + GOOD_WINDOW
        {
            self.next_beat += 1;
            self.misses += 1;
            self.break_combo();
            self.feeder.failure();
            self.log.push(format!(
                "beat {} slipped past unhit — Sable flinches at the gap.",
                self.next_beat
            ));
        }
        self.check_round_end();
    }

    fn check_round_end(&mut self) {
        if self.round_over || self.judged() < BEATS_PER_ROUND {
            return;
        }
        self.round_over = true;
        self.round_passed = match self.round {
            Round::FramePerfect => self.hits() >= HITS_TO_PASS,
            Round::TickPerfect => self.hits() >= HITS_TO_PASS && self.perfects >= PERFECTS_TO_PASS,
        };
        self.log.push(format!(
            "{} round: {} hits ({} perfect) of {} — {}",
            self.round.name(),
            self.hits(),
            self.perfects,
            BEATS_PER_ROUND,
            if self.round_passed {
                "PASS"
            } else {
                "FAIL — restart the round"
            }
        ));
        if self.round_passed && self.round == Round::TickPerfect {
            self.passed = true;
            self.log
                .push("Chart cleared on the tick grid. Sable is grinning.".to_string());
        }
    }

    /// Advance the level clock by `ticks`, judging misses as
    /// their windows close.
    pub fn wait_ticks(&mut self, ticks: u64) -> String {
        if self.round_over {
            return "the round is over — `next` or `restart`.".to_string();
        }
        self.now += ticks.min(BEATS_PER_ROUND * 30 + 60);
        self.process_misses();
        format!("tick {} — next beat {}", self.now, self.next_beat + 1)
    }

    /// Strike at the current tick.
    pub fn hit(&mut self) -> String {
        if self.round_over {
            return "the round is over — `next` or `restart`.".to_string();
        }
        if self.next_beat >= BEATS_PER_ROUND {
            return "no beats left in this round.".to_string();
        }
        let beat = Self::beat_tick(self.next_beat);
        let err = self.now.abs_diff(beat);
        if err > GOOD_WINDOW {
            self.strays += 1;
            self.break_combo();
            self.feeder.failure();
            return format!(
                "stray hit at tick {} — no beat within the window (next beat at {beat}). Sable winces.",
                self.now
            );
        }
        self.next_beat += 1;
        let perfect = err <= PERFECT_WINDOW;
        if perfect {
            self.perfects += 1;
        } else {
            self.goods += 1;
        }
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        self.envelope = Some((if perfect { CEILING } else { CEILING * 0.7 }, self.now));
        self.feeder.success();
        if self.combo >= COMBO_FOR_BOOST && !self.boosted {
            self.boosted = true;
            let mut profile = self.descriptor.host.profile;
            profile.gain *= BOOST_GAIN_FACTOR;
            self.feeder.engine_mut().sim_mut().set_profile(profile);
            self.log
                .push("combo streak — Sable's gain rides up by half.".to_string());
        }
        self.check_round_end();
        format!(
            "{} (error {err} ticks) — combo {}",
            if perfect {
                "PERFECT — dead on the tick"
            } else if self.round == Round::TickPerfect {
                "frame hit — in the window, off the tick"
            } else {
                "GOOD — inside the window"
            },
            self.combo
        )
    }

    fn start_round(&mut self, round: Round) {
        self.round = round;
        self.now = 0;
        self.next_beat = 0;
        self.perfects = 0;
        self.goods = 0;
        self.misses = 0;
        self.strays = 0;
        self.combo = 0;
        self.best_combo = 0;
        self.unboost();
        self.round_over = false;
        self.round_passed = false;
        self.envelope = None;
        self.log
            .push(format!("{} round — chart reset.", round.name()));
    }

    /// Move to the tick-perfect round after a passed first round.
    pub fn next_round(&mut self) -> String {
        if self.round == Round::FramePerfect && self.round_over && self.round_passed {
            self.start_round(Round::TickPerfect);
            "tick-perfect round: hits still count, but the pass needs Perfects.".to_string()
        } else {
            "no next round yet — pass this one first.".to_string()
        }
    }

    /// Restart the current round after a failure.
    pub fn restart_round(&mut self) -> String {
        if self.round_over && !self.round_passed {
            let round = self.round;
            self.start_round(round);
            "round restarted — the grid does not forgive, it repeats.".to_string()
        } else {
            "nothing to restart — the round is live or passed.".to_string()
        }
    }
}

impl Default for BeatSync {
    fn default() -> Self {
        Self::new()
    }
}

impl Exercise for BeatSync {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "wait" => {
                let ticks = args.first().and_then(|a| a.parse::<u64>().ok());
                match ticks {
                    Some(n) => self.wait_ticks(n),
                    None => {
                        // Bare `wait`: advance to the next beat.
                        if self.next_beat < BEATS_PER_ROUND {
                            let target = Self::beat_tick(self.next_beat);
                            let delta = target.saturating_sub(self.now);
                            self.wait_ticks(delta)
                        } else {
                            self.wait_ticks(30)
                        }
                    }
                }
            }
            "hit" => self.hit(),
            "next" => self.next_round(),
            "restart" => self.restart_round(),
            _ => format!("unknown command: {verb}"),
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P2 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "round: {} · tick {} · beat {}/{} · hits {} (perfect {}, good {}) · misses {} · strays {} · combo {} (best {})\n",
            self.round.name(),
            self.now,
            (self.next_beat + 1).min(BEATS_PER_ROUND),
            BEATS_PER_ROUND,
            self.hits(),
            self.perfects,
            self.goods,
            self.misses,
            self.strays,
            self.combo,
            self.best_combo
        ));
        if self.next_beat < BEATS_PER_ROUND && !self.round_over {
            let beat = Self::beat_tick(self.next_beat);
            out.push_str(&format!(
                "next beat at tick {beat} ({} ticks away; window ±{GOOD_WINDOW}, perfect ±{PERFECT_WINDOW})\n",
                beat.saturating_sub(self.now)
            ));
        }
        out.push_str(&format!(
            "haptics envelope: {:.3} (attack/decay of the last hit, clamped at {CEILING:.2})\n",
            self.envelope_now()
        ));
        if self.boosted {
            out.push_str("combo boost: her gain rides ×1.5 until a miss.\n");
        }
        if self.passed {
            out.push_str("*** LEVEL COMPLETE — both rounds passed on the grid ***\n");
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
        let mut transcript = String::new();
        for round in 0..2 {
            for k in 0..BEATS_PER_ROUND {
                let beat = Self::beat_tick(k);
                if self.now < beat {
                    transcript.push_str(&self.wait_ticks(beat - self.now));
                    transcript.push('\n');
                }
                transcript.push_str(&self.hit());
                transcript.push('\n');
            }
            if round == 0 {
                transcript.push_str(&self.next_round());
                transcript.push('\n');
            }
        }
        transcript
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_play_passes_both_rounds() {
        let mut level = BeatSync::new();
        level.solve();
        assert!(level.passed());
        assert_eq!(level.perfects, BEATS_PER_ROUND);
    }

    #[test]
    fn silence_fails_the_round_and_spills() {
        let mut level = BeatSync::new();
        level.wait_ticks(BEATS_PER_ROUND * 30 + 60);
        assert!(!level.passed());
        assert_eq!(level.misses, BEATS_PER_ROUND);
        assert!(level.feeder.engine().snapshot().spills > 0);
    }

    #[test]
    fn a_stray_hit_is_a_failure_not_a_beat() {
        let mut level = BeatSync::new();
        let line = level.hit(); // tick 0: first beat is at 30
        assert!(line.contains("stray"), "{line}");
        assert_eq!(level.strays, 1);
        assert_eq!(level.judged(), 0);
    }

    #[test]
    fn combo_boost_engages_at_four_and_restores_on_a_miss() {
        let mut level = BeatSync::new();
        let base_gain = level.descriptor.host.profile.gain;
        for k in 0..4 {
            let beat = BeatSync::beat_tick(k);
            level.wait_ticks(beat - level.now);
            level.hit();
        }
        let boosted = level.feeder.engine().sim().profile().gain;
        assert!((boosted - base_gain * BOOST_GAIN_FACTOR).abs() < f64::EPSILON);
        // Let the next beat slip: the boost must restore.
        level.wait_ticks(30 + GOOD_WINDOW + 1);
        let restored = level.feeder.engine().sim().profile().gain;
        assert!((restored - base_gain).abs() < f64::EPSILON);
        assert_eq!(level.combo, 0);
    }

    #[test]
    fn envelope_attacks_at_the_ceiling_and_decays() {
        let mut level = BeatSync::new();
        level.wait_ticks(30);
        level.hit();
        assert!((level.envelope_now() - CEILING).abs() < f64::EPSILON);
        level.wait_ticks(10);
        let decayed = level.envelope_now();
        assert!(decayed < CEILING && decayed > 0.0, "{decayed}");
    }

    #[test]
    fn frame_hits_alone_fail_the_tick_perfect_round() {
        let mut level = BeatSync::new();
        // Round A: perfect play.
        for k in 0..BEATS_PER_ROUND {
            let beat = BeatSync::beat_tick(k);
            if level.now < beat {
                level.wait_ticks(beat - level.now);
            }
            level.hit();
        }
        assert!(level.next_round().contains("tick-perfect"));
        // Round B: hit every beat 10 ticks late — in-window, never Perfect.
        for k in 0..BEATS_PER_ROUND {
            let beat = BeatSync::beat_tick(k) + 10;
            if level.now < beat {
                level.wait_ticks(beat - level.now);
            }
            level.hit();
        }
        assert!(!level.passed(), "frame hits must not pass round B");
        assert_eq!(level.hits(), BEATS_PER_ROUND);
        assert_eq!(level.perfects, 0);
    }
}
