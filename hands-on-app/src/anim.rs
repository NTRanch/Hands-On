//! anim — the menu's animation driver (DESIGN §3.5, §5.1).
//!
//! Owns the menu tick: a `u64` counter in codeanim ticks
//! (1/240 s) that the app's frame loop folds wall-clock time
//! into, capped — the same rule `advance_clock` applies to
//! the sim, so a stalled frame cannot teleport a figure.
//! Everything the menu draws is a pure function of this tick
//! through [`hands_on::codeanim`]; nothing here reads a clock.
//!
//! The screenshot plan drives the tick directly
//! ([`MenuAnim::set_tick`]) so staged captures are two named
//! ticks, not two wall-clock accidents (DESIGN G4).

use hands_on::codeanim::{FrameSpec, TICK_HZ};
use hands_on::menuart;

/// Menu animation state: the tick, its fold remainder, and
/// the reaction beat's start tick when one is playing.
pub struct MenuAnim {
    tick: u64,
    /// Sub-tick remainder of the wall-clock fold, in
    /// millisecond·ticks — kept so the long-run rate is exact
    /// rather than truncating ~8% per frame.
    fold_rem: u64,
    beat_start: Option<u64>,
}

impl Default for MenuAnim {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuAnim {
    /// A fresh driver at tick 0, no beat playing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tick: 0,
            fold_rem: 0,
            beat_start: None,
        }
    }

    /// Pin the tick (the screenshot plan's staged driver).
    pub fn set_tick(&mut self, tick: u64) {
        self.tick = tick;
        self.beat_start = None;
    }

    /// Fold elapsed wall-clock milliseconds into menu ticks,
    /// capped at one second per frame — a stall advances the
    /// idle by at most a breath, never a teleport. Returns
    /// the new tick.
    pub fn advance(&mut self, elapsed_ms: u64) -> u64 {
        let total = self
            .fold_rem
            .saturating_add(elapsed_ms.saturating_mul(TICK_HZ));
        let ticks = (total / 1000).min(TICK_HZ);
        self.fold_rem = if total / 1000 > TICK_HZ {
            0
        } else {
            total % 1000
        };
        self.tick = self.tick.saturating_add(ticks);
        self.tick
    }

    /// Start the featured host's reaction beat at the current
    /// tick (DESIGN §3.3). A beat already playing restarts.
    pub fn fire_beat(&mut self) {
        self.beat_start = Some(self.tick);
    }

    /// Evaluate the featured host's frame at the current
    /// tick. `amp` is the reduced-motion amplitude (DESIGN
    /// §3.5): at 0 the beat is suppressed and the frame is
    /// her tick-invariant rest frame.
    pub fn spec(&mut self, amp: f64) -> FrameSpec {
        let phase = self.beat_start.and_then(|start| {
            let phase_s = self.tick.saturating_sub(start) as f64 / TICK_HZ as f64;
            if phase_s >= f64::from(hands_on::codeanim::BEAT_CYCLE_MS) / 1000.0 {
                None
            } else {
                Some(phase_s)
            }
        });
        if phase.is_none() {
            self.beat_start = None;
        }
        menuart::betsy_idle(self.tick, if amp > 0.0 { phase } else { None }, amp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_is_capped_and_rate_exact() {
        let mut anim = MenuAnim::new();
        // A 10 s stall advances at most one second of ticks.
        assert_eq!(anim.advance(10_000), TICK_HZ);
        // 125 frames of 33 ms ≈ 4.125 s ≈ 990 ticks (the
        // remainder keeps the rate honest, no truncation lag).
        let mut anim = MenuAnim::new();
        let mut tick = 0;
        for _ in 0..125 {
            tick = anim.advance(33);
        }
        assert!((989..=991).contains(&tick), "tick {tick}");
    }

    #[test]
    fn beat_rides_and_expires() {
        let mut anim = MenuAnim::new();
        anim.fire_beat();
        // 200 ms in (48 ticks): the beat's peak — blush up.
        anim.advance(200);
        let spec = anim.spec(1.0);
        assert!(
            spec.poses[11].opacity > 0.05,
            "blush {}",
            spec.poses[11].opacity
        );
        // Past 900 ms the beat is over and forgotten.
        anim.advance(1_000);
        let spec = anim.spec(1.0);
        assert_eq!(spec.poses[11].opacity, 0.0);
        // Reduced motion suppresses the beat outright.
        let mut anim = MenuAnim::new();
        anim.fire_beat();
        anim.advance(200);
        let spec = anim.spec(0.0);
        assert_eq!(spec.poses[11].opacity, 0.0);
    }
}
