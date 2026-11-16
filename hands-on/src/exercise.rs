//! The exercise boundary (SPEC §6.3): every built level beyond
//! P1 is an [`Exercise`] — a deterministic state machine with a
//! typed core, a small verb surface for the shells, a text
//! panel, and a pass gate. The shells (the TUI in `main.rs`,
//! the egui app) render the panel and forward verbs; they hold
//! no game logic, exactly as they hold none for P1.
//!
//! Exercise outcomes become stimulation through the [`Feeder`]:
//! the one place a level's success/failure events enter the
//! shared feedback engine. SPEC §6.3 is the contract — the
//! engine does not know or care which exercise produced the
//! event; a success is an on-beat squeeze on the host's own
//! beat grid, a failure is a mashed one, and the core grades
//! both with the same windows it grades P1.

use milking_core::sim::{Config, Hand, InputEvent};

use crate::accumulator::Accumulator;
use crate::aftercare::Aftercare;
use crate::asyncborder::AsyncBorders;
use crate::bake::SpriteBake;
use crate::beat::BeatSync;
use crate::border::FormatBorder;
use crate::dimension::ThirdDimension;
use crate::failclosed::FailClosed;
use crate::feedback::FeedbackEngine;
use crate::frame::HoldTheFrame;
use crate::funscript::FunscriptTimeline;
use crate::level::{HostGirl, LevelDescriptor, Track};
use crate::puppet::OwnThePuppet;
use crate::queues::BoundedQueues;
use crate::router::RouterGate;
use crate::stage::StageSystems;
use crate::studio::LoopStudio;
use crate::tracking::TrackThePerformer;

/// One verb a shell may offer for an exercise: the TUI parses
/// it from a line, the app renders it as a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExerciseCommand {
    /// The verb the shell forwards to [`Exercise::apply`].
    pub verb: &'static str,
    /// Button/label text for the shells.
    pub label: &'static str,
    /// Argument hint shown after the label ("" when none).
    pub args: &'static str,
}

/// A built level's engine, behind the shell boundary.
pub trait Exercise {
    /// The level's static descriptor (from the registry).
    fn descriptor(&self) -> &LevelDescriptor;
    /// The verbs this exercise accepts, in shell order.
    fn commands(&self) -> &'static [ExerciseCommand];
    /// Apply one verb with its whitespace-split arguments.
    /// Returns the narration lines the shell prints. An unknown
    /// verb is refused in text, never a panic.
    fn apply(&mut self, verb: &str, args: &[&str]) -> String;
    /// The full text panel: exercise state, then the host's
    /// feedback panel.
    fn render(&self) -> String;
    /// The level's pass gate, mechanically.
    fn passed(&self) -> bool;
    /// Play the level as designed, start to pass, and return a
    /// transcript. Used by the TUI's `--demo`, the app's
    /// `smoke()`, and the tests: after `solve`, `passed` must
    /// hold. Solving twice from fresh instances must produce
    /// identical state — the determinism contract.
    fn solve(&mut self) -> String;
}

/// Open a built level's exercise by registry coordinates.
/// Returns `None` for a level whose engine has not landed —
/// the shells say so honestly instead of opening an empty room.
#[must_use]
pub fn open_exercise(track: Track, id: u8) -> Option<Box<dyn Exercise>> {
    match (track, id) {
        (Track::Playroom, 2) => Some(Box::new(BeatSync::new())),
        (Track::Playroom, 3) => Some(Box::new(StageSystems::new())),
        (Track::Playroom, 4) => Some(Box::new(LoopStudio::new())),
        (Track::Playroom, 5) => Some(Box::new(RouterGate::new())),
        (Track::Playroom, 6) => Some(Box::new(FormatBorder::new())),
        (Track::Playroom, 7) => Some(Box::new(SpriteBake::new())),
        (Track::Playroom, 8) => Some(Box::new(FunscriptTimeline::new())),
        (Track::Playroom, 9) => Some(Box::new(ThirdDimension::new())),
        (Track::Study, 1) => Some(Box::new(OwnThePuppet::new())),
        (Track::Study, 2) => Some(Box::new(FailClosed::new())),
        (Track::Study, 3) => Some(Box::new(Accumulator::new())),
        (Track::Study, 4) => Some(Box::new(HoldTheFrame::new())),
        (Track::Study, 5) => Some(Box::new(BoundedQueues::new())),
        (Track::Study, 6) => Some(Box::new(AsyncBorders::new())),
        (Track::Study, 7) => Some(Box::new(TrackThePerformer::new())),
        (Track::Study, 8) => Some(Box::new(Aftercare::new())),
        _ => None,
    }
}

/// FNV-1a 64-bit over a byte slice — tiny, deterministic,
/// dependency-free. The bake gates (P4's twin-run here, P7's
/// baked artifact) compare these over frame tables: same
/// bytes in, same hash out, on every machine.
#[must_use]
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The feeder: exercise outcomes in, host stimulation out.
///
/// A success feeds a squeeze exactly on the ideal beat after
/// the previous feed, so the core grades it Perfect. A failure
/// feeds a squeeze five ticks after the previous one — inside
/// the core's mash floor, so the core grades it a spill. Before
/// any feed exists, a failure feeds the pair (beat-set, mash):
/// a fumbled start is a spill with a beat behind it, never a
/// free Good. The feeder owns no exercise logic; it only keeps
/// the beat grid the feedback runs on.
pub struct Feeder {
    engine: FeedbackEngine,
    last_feed: Option<u64>,
    hand: Hand,
}

impl Feeder {
    /// A feeder on `host`, on her default profile.
    #[must_use]
    pub fn new(host: HostGirl) -> Self {
        Self {
            engine: FeedbackEngine::new(host, Config::default()),
            last_feed: None,
            hand: Hand::Left,
        }
    }

    /// The wrapped feedback engine.
    #[must_use]
    pub fn engine(&self) -> &FeedbackEngine {
        &self.engine
    }

    /// Mutable engine access — a level's own rules may tune the
    /// dial (P2's combo gain does exactly this).
    pub fn engine_mut(&mut self) -> &mut FeedbackEngine {
        &mut self.engine
    }

    /// One exercise success: an on-beat squeeze.
    pub fn success(&mut self) {
        let tick = self
            .last_feed
            .map_or(0, |t| t + Config::default().ideal_interval_ticks);
        self.feed_at(tick);
    }

    /// One exercise failure: a mashed squeeze — the core spills.
    pub fn failure(&mut self) {
        match self.last_feed {
            None => {
                self.feed_at(0);
                self.feed_at(5);
            }
            Some(t) => self.feed_at(t + 5),
        }
    }

    fn feed_at(&mut self, tick: u64) {
        let hand = self.hand;
        self.hand = match hand {
            Hand::Left => Hand::Right,
            _ => Hand::Left,
        };
        let _ = self.engine.feed(InputEvent::Squeeze {
            tick,
            hand,
            pressure: 700,
        });
        self.last_feed = Some(tick);
    }

    /// The host's feedback panel, as the shells print it.
    #[must_use]
    pub fn render(&self) -> String {
        self.engine.render(&Config::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::{Track as LevelTrack, descriptor};

    #[test]
    fn feeder_success_is_on_beat_and_failure_spills() {
        let host = descriptor(LevelTrack::Playroom, 2).host;
        let mut feeder = Feeder::new(host);
        feeder.success();
        feeder.success();
        let before = feeder.engine().snapshot();
        assert_eq!(before.combo, 2, "two on-beat squeezes combo");
        assert_eq!(before.spills, 0);
        feeder.failure();
        let after = feeder.engine().snapshot();
        assert_eq!(after.spills, 1, "a mashed feed spills");
        assert_eq!(after.combo, 0, "a spill resets the combo");
    }

    #[test]
    fn feeder_first_failure_is_a_spill_not_a_free_good() {
        let host = descriptor(LevelTrack::Playroom, 2).host;
        let mut feeder = Feeder::new(host);
        feeder.failure();
        assert_eq!(feeder.engine().snapshot().spills, 1);
    }

    #[test]
    fn every_opened_exercise_solves_to_a_pass() {
        // The registry-wide gate: any level the shells can open
        // must be passable by playing it as designed.
        for (track, id) in [
            (LevelTrack::Playroom, 2),
            (LevelTrack::Playroom, 3),
            (LevelTrack::Playroom, 4),
            (LevelTrack::Playroom, 5),
            (LevelTrack::Playroom, 6),
            (LevelTrack::Playroom, 7),
            (LevelTrack::Playroom, 8),
            (LevelTrack::Playroom, 9),
            (LevelTrack::Study, 1),
            (LevelTrack::Study, 2),
            (LevelTrack::Study, 3),
            (LevelTrack::Study, 4),
            (LevelTrack::Study, 5),
            (LevelTrack::Study, 6),
            (LevelTrack::Study, 7),
            (LevelTrack::Study, 8),
        ] {
            let mut ex = open_exercise(track, id).expect("built level opens");
            assert!(!ex.passed(), "P{id} must not start passed");
            let transcript = ex.solve();
            assert!(ex.passed(), "P{id} solve must pass:\n{transcript}");
            assert!(ex.render().contains(ex.descriptor().host.name));
        }
    }

    #[test]
    fn every_registered_level_opens() {
        // The completion state: nothing in the registry is
        // designed-not-built any more. Every level opens
        // through the exercise boundary except P1, which is
        // the bespoke core loop both shells special-case.
        for l in crate::level::registry() {
            if l.track == crate::level::Track::Playroom && l.id == 1 {
                continue;
            }
            assert!(
                open_exercise(l.track, l.id).is_some(),
                "{:?} {} must open",
                l.track,
                l.id
            );
        }
    }
}
