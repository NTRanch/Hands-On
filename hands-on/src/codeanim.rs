//! codeanim — the deterministic code-animation evaluator.
//!
//! A Rust port of the estate codeanim trial's evaluator
//! (`codeanim-trial/trial.py`, 2026-10-26), whose parameters
//! are this port's oracle: the same part set plus the same
//! parameter tables must produce the same motion. The trial
//! proved the route on Betsy — 204/204 artifacts byte-identical
//! across twin runs, every spring closing its loop with
//! residual 0.0 — and named attract/menu loops as codeanim's
//! default home (TRIAL.md §7). This module is the machinery:
//! closed-form easing segments, per-layer affines about named
//! pivots, fixed-substep spring-dampers warmed into their
//! periodic steady state, and the governed expression ladder
//! as continuous cross-fade weights.
//!
//! Determinism law (DESIGN §3.5): every value here is a pure
//! function of an anim tick — 1 tick = 1/240 s, the trial's
//! spring substep — folded in by the front-end. Nothing in
//! this module reads a clock, and there is no warp: menu
//! idles are affine + cross-fade only (DESIGN §5.2).
//!
//! The module lives in this crate, not in `milking-core`
//! (which stays render-free) and not in the app crate: since
//! DP-3 ruled full TUI parity, both front-ends evaluate the
//! same tables, and this library is the one both link — its
//! own charter is the framework shared by every front-end.

use milking_core::authoring::{Easing, Keyform, Track};

/// Anim ticks per second. The trial integrated its springs at
/// 240 Hz; making that substep the tick unit means a spring's
/// steady-state table is indexed directly by tick.
pub const TICK_HZ: u64 = 240;
/// Stage width in stage units (the trial's canvas).
pub const STAGE_W: f64 = 800.0;
/// Stage height in stage units.
pub const STAGE_H: f64 = 520.0;
/// Warmup periods before a spring's response is recorded —
/// the trial's seam method (springs are warmed into their
/// periodic steady state, so loops close with residual ~0).
pub const SPRING_WARMUP_PERIODS: u32 = 12;

/// The trial's smoothstep: `x²(3 − 2x)` on the clamped input.
#[must_use]
pub fn sstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The trial's segment ramp: smoothstep of `s` mapped from
/// `[a, b]` onto `[0, 1]`.
#[must_use]
pub fn seg(s: f64, a: f64, b: f64) -> f64 {
    sstep((s - a) / (b - a))
}

/// A 2D affine transform in stage units, the trial's `mat3`
/// in row form: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    /// Row 1: x scale / x-from-y shear.
    pub a: f64,
    /// Row 2: y-from-x shear.
    pub b: f64,
    /// Row 1: x-from-y shear.
    pub c: f64,
    /// Row 2: y scale.
    pub d: f64,
    /// Translation x.
    pub e: f64,
    /// Translation y.
    pub f: f64,
}

impl Affine {
    /// The identity transform.
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// The trial's `mat3`: scale + rotation about a named
    /// pivot, then translation —
    /// `F = T(t) · T(pivot) · R · S · T(−pivot)`.
    #[must_use]
    pub fn about_pivot(
        pivot: (f64, f64),
        sx: f64,
        sy: f64,
        rot_deg: f64,
        tx: f64,
        ty: f64,
    ) -> Affine {
        let th = rot_deg.to_radians();
        let (co, si) = (th.cos(), th.sin());
        let a = co * sx;
        let b = si * sx;
        let c = -si * sy;
        let d = co * sy;
        let (px, py) = pivot;
        Affine {
            a,
            b,
            c,
            d,
            e: px - (a * px + c * py) + tx,
            f: py - (b * px + d * py) + ty,
        }
    }

    /// A pure translation.
    #[must_use]
    pub fn translation(tx: f64, ty: f64) -> Affine {
        Affine {
            e: tx,
            f: ty,
            ..Affine::IDENTITY
        }
    }

    /// Compose: `self ∘ inner` — `inner` applies first, then
    /// `self` (the trial's `m_outer @ m_inner`).
    #[must_use]
    pub fn compose(self, inner: Affine) -> Affine {
        Affine {
            a: self.a * inner.a + self.c * inner.b,
            b: self.b * inner.a + self.d * inner.b,
            c: self.a * inner.c + self.c * inner.d,
            d: self.b * inner.c + self.d * inner.d,
            e: self.a * inner.e + self.c * inner.f + self.e,
            f: self.b * inner.e + self.d * inner.f + self.f,
        }
    }

    /// Apply to a point.
    #[must_use]
    pub fn apply(self, x: f64, y: f64) -> (f64, f64) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }

    /// The inverse transform, for sampling (a renderer maps a
    /// destination pixel back into layer space through this).
    /// Returns `None` for a degenerate (zero-determinant)
    /// transform, which no authored pose may produce.
    #[must_use]
    pub fn inverse(self) -> Option<Affine> {
        let det = self.a * self.d - self.c * self.b;
        if det.abs() < 1e-12 {
            return None;
        }
        let s = 1.0 / det;
        Some(Affine {
            a: self.d * s,
            b: -self.b * s,
            c: -self.c * s,
            d: self.a * s,
            e: (self.c * self.f - self.d * self.e) * s,
            f: (self.b * self.e - self.a * self.f) * s,
        })
    }
}

/// One layer's evaluated pose: its affine about its pivot and
/// its cross-fade opacity (0 = absent this frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerPose {
    /// Transform from the layer's rest position.
    pub affine: Affine,
    /// Cross-fade weight, `0.0..=1.0`.
    pub opacity: f64,
}

impl LayerPose {
    /// A layer at rest, fully present.
    pub const REST: LayerPose = LayerPose {
        affine: Affine::IDENTITY,
        opacity: 1.0,
    };
    /// A layer absent this frame (the trial's zero-weight skip).
    pub const HIDDEN: LayerPose = LayerPose {
        affine: Affine::IDENTITY,
        opacity: 0.0,
    };
}

/// One evaluated frame: a pose per part, parallel to the
/// host's part table in draw order. Pure data — renderers
/// (GPU mesh, CPU compositor) consume it; it is also the
/// determinism gate's hash input.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSpec {
    /// Poses in the part table's draw order.
    pub poses: Vec<LayerPose>,
}

/// A spring-damper's periodic steady-state response, sampled
/// at every tick of one drive period — the trial's `spring1d`
/// made into a pure function of tick. Integration is the
/// trial's own: semi-implicit Euler at 240 Hz, warmed for
/// [`SPRING_WARMUP_PERIODS`] periods before recording, so the
/// recorded period *is* the loop and the seam residual is ~0.
#[derive(Clone, Debug)]
pub struct SpringTable {
    values: Vec<f64>,
    seam_residual: f64,
}

impl SpringTable {
    /// Build the steady-state table for a spring (`k`, `c`)
    /// chasing a periodic `drive(t)` (t in seconds) whose
    /// period is `period_s`. Work is bounded: the warmup plus
    /// one recorded period at 240 Hz.
    pub fn new(k: f64, c: f64, period_s: f64, drive: impl Fn(f64) -> f64) -> SpringTable {
        assert!(period_s > 0.0, "spring period must be positive");
        let dt = 1.0 / TICK_HZ as f64;
        let steps_per_period = (period_s * TICK_HZ as f64).round() as usize;
        assert!(steps_per_period > 0, "spring period below one tick");
        let (mut x, mut v, mut t) = (0.0_f64, 0.0_f64, 0.0_f64);
        let step = |x: &mut f64, v: &mut f64, t: &mut f64| {
            let accel = -k * (*x - drive(*t)) - c * *v;
            *v += accel * dt;
            *x += *v * dt;
            *t += dt;
        };
        for _ in 0..SPRING_WARMUP_PERIODS as usize * steps_per_period {
            step(&mut x, &mut v, &mut t);
        }
        let x_start = x;
        let mut values = Vec::with_capacity(steps_per_period);
        for _ in 0..steps_per_period {
            values.push(x);
            step(&mut x, &mut v, &mut t);
        }
        SpringTable {
            values,
            seam_residual: (x - x_start).abs(),
        }
    }

    /// The spring's value at an anim tick (wraps by period —
    /// the response is periodic by construction).
    #[must_use]
    pub fn at_tick(&self, tick: u64) -> f64 {
        self.values[(tick % self.values.len() as u64) as usize]
    }

    /// How far the recorded period's end sits from its start —
    /// the loop seam. The trial's springs record 0.0.
    #[must_use]
    pub fn seam_residual(&self) -> f64 {
        self.seam_residual
    }

    /// Ticks in one drive period.
    #[must_use]
    pub fn period_ticks(&self) -> usize {
        self.values.len()
    }
}

/// The governed expression ladder as continuous cross-fade
/// weights — the trial's `expr_weights`, verbatim. Ladder:
/// 0 Neutral, 1 Smiling, 2 Flushed, 3 Aroused, 4 Ecstatic
/// (the game's Torogao peak).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceWeights {
    /// Eyes open layer weight.
    pub eyes_open: f64,
    /// Eyes half (lid) layer weight.
    pub eyes_half: f64,
    /// Eyes up (gaze rolled) layer weight.
    pub eyes_up: f64,
    /// Eyes melt layer weight.
    pub eyes_melt: f64,
    /// Blush layer weight.
    pub blush: f64,
    /// Sparkles layer weight.
    pub sparkles: f64,
    /// Mouth open layer weight.
    pub mouth_open: f64,
    /// Mouth smile layer weight.
    pub mouth_smile: f64,
    /// Hearts overlay weight.
    pub hearts: f64,
}

/// Cross-fade weights at ladder position `s ∈ [0, 4]`.
#[must_use]
pub fn expr_weights(s: f64) -> FaceWeights {
    FaceWeights {
        eyes_open: 1.0 - seg(s, 1.0, 2.0),
        eyes_half: seg(s, 1.0, 2.0) * (1.0 - seg(s, 2.0, 3.0)),
        eyes_up: seg(s, 2.0, 3.0) * (1.0 - seg(s, 3.15, 4.0)),
        eyes_melt: seg(s, 3.0, 4.0),
        blush: seg(s, 0.8, 2.0),
        sparkles: seg(s, 2.2, 3.2),
        mouth_open: seg(s, 2.4, 3.2),
        mouth_smile: 1.0 - seg(s, 2.4, 3.2),
        hearts: seg(s, 3.4, 4.0),
    }
}

/// The reaction beat's length: 0.9 s (DESIGN §3.3's 0.6–1.0 s
/// window), as a `milking-core` track — the menu evaluator
/// consumes the core's authoring shapes, per DESIGN §5.1.
pub const BEAT_CYCLE_MS: u32 = 900;
/// The beat's peak: one ladder step up from neutral.
pub const BEAT_PEAK_S: f64 = 1.0;

/// The beat envelope track: rise over 200 ms, settle back to
/// zero by 900 ms, smooth-eased, closed by construction.
/// Built once; the track is plain data.
fn beat_track() -> &'static Track {
    static TRACK: std::sync::OnceLock<Track> = std::sync::OnceLock::new();
    TRACK.get_or_init(|| {
        Track::new(
            BEAT_CYCLE_MS,
            vec![
                Keyform {
                    at_ms: 0,
                    value: 0.0,
                },
                Keyform {
                    at_ms: 200,
                    value: 1.0,
                },
                Keyform {
                    at_ms: BEAT_CYCLE_MS,
                    value: 0.0,
                },
            ],
            Easing::Smooth,
        )
        .expect("beat track is well-formed by construction")
    })
}

/// The ladder position `phase_s` seconds into a reaction
/// beat: [`BEAT_PEAK_S`] at the envelope's peak, 0 outside
/// the beat. Pure function of the beat's own phase.
#[must_use]
pub fn beat_s(phase_s: f64) -> f64 {
    if !(0.0..f64::from(BEAT_CYCLE_MS) / 1000.0).contains(&phase_s) {
        return 0.0;
    }
    let phase_ms = (phase_s * 1000.0) as u32;
    BEAT_PEAK_S * beat_track().evaluate(phase_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const TOL: f64 = 1e-9;

    fn close(actual: f64, expected: f64, what: &str) {
        assert!(
            (actual - expected).abs() <= TOL,
            "{what}: got {actual}, oracle {expected}"
        );
    }

    #[test]
    fn sstep_and_seg_hit_their_endpoints() {
        assert_eq!(sstep(-1.0), 0.0);
        assert_eq!(sstep(0.5), 0.5);
        assert_eq!(sstep(2.0), 1.0);
        assert_eq!(seg(1.0, 1.0, 2.0), 0.0);
        assert_eq!(seg(2.0, 1.0, 2.0), 1.0);
    }

    #[test]
    fn affine_about_pivot_fixes_the_pivot() {
        // The trial's mat3 contract: the pivot maps to itself
        // plus translation, whatever the scale/rotation.
        let m = Affine::about_pivot((600.0, 345.0), 1.1, 0.9, 25.0, 3.0, -2.0);
        let (x, y) = m.apply(600.0, 345.0);
        close(x, 603.0, "pivot x");
        close(y, 343.0, "pivot y");
        // Inverse round-trips a general point.
        let inv = m.inverse().expect("pose transforms are invertible");
        let (x2, y2) = inv.apply(x, y);
        close(x2, 600.0, "round-trip x");
        close(y2, 345.0, "round-trip y");
        // Composition order: outer ∘ inner applies inner first.
        let both = Affine::translation(10.0, 0.0).compose(Affine::about_pivot(
            (0.0, 0.0),
            2.0,
            2.0,
            0.0,
            0.0,
            0.0,
        ));
        assert_eq!(both.apply(1.0, 1.0), (12.0, 2.0));
    }

    #[test]
    fn expr_weights_match_the_trial_oracle() {
        // Values computed from trial.py's expr_weights
        // (codeanim-trial, 2026-10-26) — the port's oracle.
        let w = expr_weights(0.0);
        assert_eq!(w.eyes_open, 1.0);
        assert_eq!(w.mouth_smile, 1.0);
        assert_eq!(w.blush, 0.0);
        let w = expr_weights(1.0);
        close(w.blush, 0.074_074_074_074_074_06, "blush @s=1");
        let w = expr_weights(1.5);
        close(w.eyes_open, 0.5, "open @s=1.5");
        close(w.eyes_half, 0.5, "half @s=1.5");
        close(w.blush, 0.623_842_592_592_592_7, "blush @s=1.5");
        let w = expr_weights(2.5);
        close(w.eyes_half, 0.5, "half @s=2.5");
        close(w.eyes_up, 0.5, "up @s=2.5");
        close(w.sparkles, 0.215_999_999_999_999_8, "sparkles @s=2.5");
        close(w.mouth_open, 0.042_968_75, "mouth open @s=2.5");
        let w = expr_weights(4.0);
        assert_eq!(w.eyes_melt, 1.0);
        assert_eq!(w.hearts, 1.0);
        assert_eq!(w.mouth_smile, 0.0);
    }

    /// Betsy's tail spring, the trial idle's own constants:
    /// k 55, c 6.5, drive 6°·sin(2πt/2 + 0.9), period 2 s.
    fn tail_table() -> SpringTable {
        SpringTable::new(55.0, 6.5, 2.0, |t| 6.0 * (2.0 * PI * t / 2.0 + 0.9).sin())
    }

    #[test]
    fn tail_spring_matches_the_trial_oracle() {
        // Frame values from trial.py's spring1d run on the
        // idle's tail (frame f = tick 15f). Tolerance covers
        // libm last-ulp differences only; the seam residual
        // the trial recorded is 0.0 (ours: ~4e-12).
        let table = tail_table();
        assert_eq!(table.period_ticks(), 480);
        assert!(
            table.seam_residual() < 1e-9,
            "seam residual {}",
            table.seam_residual()
        );
        let oracle: [(u64, f64); 10] = [
            (0, 3.046_443_925_964_493_5),
            (1, 4.140_148_262_351_525),
            (8, 5.906_192_015_494_119),
            (10, 4.290_786_300_101_042),
            (16, -3.046_443_925_963_440_6),
            (21, -6.603_332_747_136_124),
            (32, 3.046_443_925_962_387),
            (42, 4.290_786_300_102_856),
            (53, -6.603_332_747_135_859),
            (63, 1.835_666_457_963_531_8),
        ];
        for (frame, expected) in oracle {
            close(table.at_tick(frame * 15), expected, "tail frame");
        }
        // The table wraps by period: tick + 480 == tick.
        assert_eq!(table.at_tick(7), table.at_tick(7 + 480));
        // A second, independent construction is bit-identical
        // (the twin-run property at the machinery level).
        let twin = tail_table();
        for tick in [0_u64, 90, 180, 270, 479] {
            assert_eq!(table.at_tick(tick), twin.at_tick(tick));
        }
    }

    #[test]
    fn beat_envelope_rises_peaks_and_closes() {
        assert_eq!(beat_s(-0.1), 0.0);
        assert_eq!(beat_s(0.0), 0.0);
        assert_eq!(beat_s(0.2), BEAT_PEAK_S);
        assert!(beat_s(0.1) > 0.0 && beat_s(0.1) < BEAT_PEAK_S);
        assert!(beat_s(0.55) > 0.0 && beat_s(0.55) < BEAT_PEAK_S);
        assert_eq!(beat_s(0.9), 0.0);
        assert_eq!(beat_s(1.5), 0.0);
        // The envelope track closes (it is a loop-shaped track).
        assert!(beat_track().check_closure().is_ok());
    }
}
