//! hands-on-app — the touch-first egui front-end for Hands-On.
//!
//! One crate, two shells: a desktop window (for verification)
//! and an Android `NativeActivity` (the same binary logic, the
//! same screens). All game logic stays where it already lives —
//! the deterministic fixed-step core in `milking-core`, the
//! level registry and feedback engine in `hands-on` — this
//! crate only renders and forwards input, folding wall-clock
//! time into the core's fixed ticks exactly the way the TUI
//! does (SPEC §4: rendering never feeds back into the sim).
//!
//! Playable here, as in the TUI: **P1 First Milking** (the
//! squeeze-cycle loop on Betsy, with the live sensitivity dial)
//! and the **P4 Loop Studio** (keyform loop authoring, closure
//! and twin-run-hash gate) get bespoke screens. Every other built
//! level opens through the shared exercise screen — the same
//! [`hands_on::exercise::Exercise`] engines the TUI drives —
//! and a level whose engine has not landed is labelled
//! designed-not-built, honestly.
//!
//! The menu is the codeanim pilot (D-1539, E1): a stage over
//! rows, the featured host — Betsy, the one host with a part
//! set — evaluated live by [`hands_on::codeanim`] and drawn
//! as textured part meshes. Hosts without part sets keep the
//! list rows in this internal build; the landings ship whole
//! tracks or none (DESIGN G7).
//!
//! `deny`, not `forbid`, for one named reason: the Android
//! entry point below must export `android_main` with
//! `#[unsafe(no_mangle)]` (edition 2024), and the unsafe_code
//! lint at `forbid` admits no local exception. The exception
//! is that one function, carrying its own `#[allow]`; every
//! other unsafe use in this crate still fails the build.
#![deny(unsafe_code)]

mod anim;
mod menuart;

use std::time::Instant;

use eframe::egui;
use milking_core::affordance::Action;
use milking_core::authoring::{Easing, Keyform, Track};
use milking_core::expression::Expression;
use milking_core::sim::{Config, Hand, InputEvent, SensitivityProfile};

use hands_on::exercise::{Exercise, open_exercise};
use hands_on::feedback::FeedbackEngine;
use hands_on::level::{
    Level, LevelDescriptor, MilkingLevel, Track as LevelTrack, playroom_levels, registry,
    study_levels,
};
use hands_on::studio::{BRIEFS, evaluate};

/// Which screen is showing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Screen {
    /// The level registry.
    Menu,
    /// P1 — First Milking.
    P1,
    /// P4 — Loop Studio.
    P4,
    /// Any other built level, through the exercise boundary.
    Exercise,
}

/// The style line per expression in the host's own lane
/// (SPEC §7.3), the same grammar the TUI's feedback panel
/// names in text. The eye rule binds both lanes.
fn style_line(lane: hands_on::level::StyleLane, expression: Expression) -> &'static str {
    use hands_on::level::StyleLane;
    match (lane, expression) {
        (StyleLane::HouseCel, Expression::Neutral) => {
            "House Cel — heart pupils (the eye rule), gaze level, blush not yet risen"
        }
        (StyleLane::HouseCel, Expression::Smiling) => {
            "House Cel — heart pupils, first catchlight sparkles, blush rising at the edges"
        }
        (StyleLane::HouseCel, Expression::Flushed) => {
            "House Cel — heart pupils glowing under heavy lids, blush rising deep, sparkles multiplying"
        }
        (StyleLane::HouseCel, Expression::Aroused) => {
            "House Cel — heart pupils bright, gaze turning up, blush full, sparkles dancing"
        }
        (StyleLane::HouseCel, Expression::Ecstatic) => {
            "House Cel — TOROGAO: half-lidded upturned eyes, luminous heart pupils, open mouth, heavy blush, sparkles everywhere"
        }
        (StyleLane::PonyPainterly, Expression::Neutral) => {
            "Pony Painterly — heart pupils (the eye rule), gaze level, gloss soft, blush not yet risen"
        }
        (StyleLane::PonyPainterly, Expression::Smiling) => {
            "Pony Painterly — heart pupils, first catchlight sparkles, blush rising under the gloss"
        }
        (StyleLane::PonyPainterly, Expression::Flushed) => {
            "Pony Painterly — heart pupils glowing under heavy lids, blush deep and glossy, sparkles multiplying"
        }
        (StyleLane::PonyPainterly, Expression::Aroused) => {
            "Pony Painterly — heart pupils bright, gaze turning up, blush full and glossy, sparkles dancing"
        }
        (StyleLane::PonyPainterly, Expression::Ecstatic) => {
            "Pony Painterly — TOROGAO: half-lidded upturned eyes, luminous heart pupils, open mouth, heavy blush, sparkles everywhere"
        }
    }
}

/// One editable keyform row in the Loop Studio.
#[derive(Clone, Copy, Debug, PartialEq)]
struct KeyformDraft {
    /// Milliseconds inside the cycle.
    ms: i32,
    /// Parameter value, 0..=1.
    value: f32,
}

/// Loop Studio working state.
struct StudioState {
    /// Cycle length, ms.
    cycle_ms: i32,
    /// Segment easing family.
    easing: Easing,
    /// Editable keyform rows.
    keyforms: Vec<KeyformDraft>,
    /// The brief currently on the desk (0-based; Mireille sets
    /// three, in order).
    brief_idx: usize,
    /// All three briefs have passed.
    complete: bool,
    /// Last gate evaluation, if the player ran it.
    gate: Option<StudioGate>,
}

/// The outcome of one Loop Studio gate run: the shared
/// [`evaluate`] verdict against the current brief, kept whole.
struct StudioGate {
    /// Which brief was judged (0-based).
    brief: usize,
    /// The brief's name.
    brief_name: &'static str,
    /// Loop closure held.
    closure_ok: bool,
    /// Closure detail (error text when open).
    closure_note: String,
    /// Tempo score against the brief's called cycle.
    tempo_score: f64,
    /// The easing matched the brief's call.
    easing_ok: bool,
    /// The highest value in the baked table.
    peak: f64,
    /// The peak met the brief's floor, when it sets one.
    peak_ok: bool,
    /// The tempo met the brief's floor, when it sets one.
    tempo_ok: bool,
    /// Twin-run bake hashes.
    hash_a: u64,
    /// Twin-run bake hashes.
    hash_b: u64,
    /// Gate verdict against the brief.
    passed: bool,
    /// Baked frame count at the 10 ms step.
    frames: usize,
}

impl StudioState {
    fn starter() -> Self {
        // The TUI demo's starter track: a closed 0 → 1 → 0 loop.
        Self {
            cycle_ms: 1000,
            easing: Easing::Smooth,
            keyforms: vec![
                KeyformDraft { ms: 0, value: 0.0 },
                KeyformDraft {
                    ms: 400,
                    value: 1.0,
                },
                KeyformDraft {
                    ms: 1000,
                    value: 0.0,
                },
            ],
            brief_idx: 0,
            complete: false,
            gate: None,
        }
    }

    /// Build the core track from the drafts, if they are valid.
    fn track(&self) -> Result<Track, String> {
        let keyforms: Vec<Keyform> = self
            .keyforms
            .iter()
            .map(|k| Keyform {
                at_ms: k.ms.max(0) as u32,
                value: f64::from(k.value),
            })
            .collect();
        Track::new(self.cycle_ms.max(0) as u32, keyforms, self.easing)
            .map_err(|e| format!("track rejected: {e:?}"))
    }

    /// The P4 pass gate, mechanically (SPEC §6.5): the shared
    /// judge ([`hands_on::studio::evaluate`]) against the
    /// brief on the desk — closure, a byte-identical twin-run
    /// bake, and the brief's own calls (easing, tempo, peak).
    /// A pass advances the brief; three passes complete the
    /// level.
    fn run_gate(&mut self) {
        self.gate = None;
        let track = match self.track() {
            Ok(t) => t,
            Err(_) => return,
        };
        let (closure_ok, closure_note) = match track.check_closure() {
            Ok(()) => (true, "end value == start value".to_string()),
            Err(e) => (false, format!("{e:?}")),
        };
        let brief_idx = self.brief_idx.min(BRIEFS.len() - 1);
        let ev = evaluate(&track, &BRIEFS[brief_idx]);
        self.gate = Some(StudioGate {
            brief: brief_idx,
            brief_name: BRIEFS[brief_idx].name,
            closure_ok,
            closure_note,
            tempo_score: ev.tempo,
            easing_ok: ev.easing_ok,
            peak: ev.peak,
            peak_ok: ev.peak_ok,
            tempo_ok: ev.tempo_ok,
            hash_a: ev.hash_a,
            hash_b: ev.hash_b,
            passed: ev.passed,
            frames: ev.frames,
        });
        if ev.passed {
            self.brief_idx += 1;
            if self.brief_idx >= BRIEFS.len() {
                self.complete = true;
            }
        }
    }
}

/// The application.
pub struct HandsOnApp {
    screen: Screen,
    cfg: Config,
    /// P1 session: the shared feedback engine on Betsy.
    engine: FeedbackEngine,
    /// Hard-squeeze toggle (pressure 950 vs the normal 700).
    hard: bool,
    /// Loop Studio state.
    studio: StudioState,
    /// The open exercise, when the exercise screen is showing.
    exercise: Option<Box<dyn Exercise>>,
    /// Argument text shared by the exercise screen's verbs.
    exercise_args: String,
    /// Recent exercise narration lines.
    exercise_log: Vec<String>,
    /// Wall-clock anchor for folding real time into fixed ticks.
    last_frame: Instant,
    /// The menu's animation driver (codeanim tick + beat).
    menu_anim: anim::MenuAnim,
    /// The featured host's menu art, loaded on first menu
    /// frame; an `Err` keeps the list presentation and shows
    /// why (honest degradation, never a panic on art).
    menu_art: Option<Result<menuart::MenuArt, String>>,
    /// Reduced motion (DESIGN §3.5): menu animation rests.
    reduced_motion: bool,
    /// App start: the Loop Studio playhead loops against this.
    started: Instant,
    /// First-frame style pass done.
    styled: bool,
    /// Screenshot plan from `HANDS_ON_SHOT_DIR` (desktop only).
    shot_dir: Option<std::path::PathBuf>,
    /// Frames rendered so far (drives the screenshot plan).
    frame_no: u64,
    /// Screenshot stage: 0 = menu first, 3 = menu second (the
    /// animated pair, DESIGN G4), 1 = P1, 2 = done.
    shot_stage: u8,
}

impl Default for HandsOnApp {
    fn default() -> Self {
        Self::new()
    }
}

impl HandsOnApp {
    /// A fresh app on the menu, with a P1 session ready on
    /// Betsy's default profile.
    #[must_use]
    pub fn new() -> Self {
        let cfg = Config::default();
        let level = MilkingLevel::new();
        Self {
            screen: Screen::Menu,
            cfg,
            engine: FeedbackEngine::new(level.descriptor().host, cfg),
            hard: false,
            studio: StudioState::starter(),
            exercise: None,
            exercise_args: String::new(),
            exercise_log: Vec::new(),
            last_frame: Instant::now(),
            menu_anim: anim::MenuAnim::new(),
            menu_art: None,
            reduced_motion: false,
            started: Instant::now(),
            styled: false,
            shot_dir: std::env::var_os("HANDS_ON_SHOT_DIR").map(std::path::PathBuf::from),
            frame_no: 0,
            shot_stage: 0,
        }
    }

    /// Fold elapsed wall-clock time into fixed ticks, capped —
    /// the TUI's rule, so tempo is graded by the core and a
    /// stalled frame cannot teleport the session. The menu's
    /// animation tick folds by the same rule (DESIGN §3.5);
    /// under the screenshot plan it is pinned from the frame
    /// counter instead, so staged captures are named ticks.
    fn fold_clocks(&mut self) {
        let elapsed_ms = self.last_frame.elapsed().as_millis() as u64;
        self.last_frame = Instant::now();
        let elapsed_ticks = (elapsed_ms * u64::from(self.cfg.tick_hz) / 1000).min(60 * 30);
        let now = self.engine.snapshot().tick;
        self.engine.sim_mut().advance_to(now + elapsed_ticks);
        if self.shot_dir.is_some() {
            self.menu_anim.set_tick(self.frame_no * 8);
        } else {
            self.menu_anim.advance(elapsed_ms);
        }
    }

    fn feed_squeeze(&mut self, hand: Hand) {
        let pressure = if self.hard { 950 } else { 700 };
        let tick = self.engine.snapshot().tick;
        let _ = self.engine.feed(InputEvent::Squeeze {
            tick,
            hand,
            pressure,
        });
    }

    fn feed_side(&mut self, action: Action) {
        let tick = self.engine.snapshot().tick;
        let _ = self.engine.feed(InputEvent::Side { tick, action });
    }

    fn header(&mut self, ui: &mut egui::Ui, title: &str) {
        ui.horizontal(|ui| {
            if self.screen != Screen::Menu && ui.button("← Menu").clicked() {
                self.screen = Screen::Menu;
            }
            ui.heading(title);
        });
        ui.separator();
    }

    /// The menu (DESIGN §2, DP-1): a stage over animated
    /// rows. The stage carries the featured host at full
    /// figure — Betsy, the pilot's one part set — running the
    /// codeanim evaluator; her row carries her live bust.
    /// Rows without a part set keep the list presentation in
    /// this internal pilot build (G7's no-mixed-menu rule
    /// binds the L1/L2 landings, not this proof build).
    fn menu_ui(&mut self, ui: &mut egui::Ui) {
        self.header(ui, "Hands-On");
        ui.label(
            "Learn a working studio's game systems by playing them. \
             Success drives live feedback on each level's host — her \
             reactions run on the same deterministic tick as your inputs.",
        );
        ui.add_space(8.0);
        if self.menu_art.is_none() {
            self.menu_art = Some(menuart::MenuArt::load(ui.ctx()));
        }
        let amp = if self.reduced_motion { 0.0 } else { 1.0 };
        let spec = self.menu_anim.spec(amp);
        let mut beat = false;
        // --- the stage ---
        let stage_w = ui.available_width();
        let stage_h = (stage_w * (520.0 / 800.0)).min(340.0);
        let (stage_rect, stage_resp) =
            ui.allocate_exact_size(egui::vec2(stage_w, stage_h), egui::Sense::click());
        let painter = ui.painter_at(stage_rect);
        painter.rect_filled(stage_rect, 6.0, egui::Color32::from_rgb(0x10, 0x0d, 0x16));
        match &self.menu_art {
            Some(Ok(art)) => {
                menuart::draw_layers(
                    &painter,
                    art,
                    &spec,
                    &hands_on::menuart::BETSY_STAGE_LAYERS,
                    stage_rect,
                    hands_on::menuart::STAGE_CROP,
                );
                // The room's plaque: who is on stage.
                let plaque = egui::Rect::from_min_size(
                    stage_rect.left_bottom() + egui::vec2(8.0, -30.0),
                    egui::vec2(264.0, 22.0),
                );
                painter.rect_filled(plaque, 4.0, egui::Color32::from_black_alpha(150));
                painter.text(
                    plaque.left_center() + egui::vec2(8.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    "Betsy — P1 · First Milking · on stage",
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
                if stage_resp.clicked() {
                    beat = true;
                }
            }
            Some(Err(e)) => {
                painter.text(
                    stage_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("menu art unavailable: {e}"),
                    egui::FontId::proportional(14.0),
                    egui::Color32::from_rgb(0xff, 0x3b, 0x30),
                );
            }
            None => {}
        }
        if beat && !self.reduced_motion {
            self.menu_anim.fire_beat();
        }
        let mut note = String::from(
            "codeanim pilot: Betsy is live; the other hosts join as their part sets land (M1/M2)",
        );
        if let Some(Ok(art)) = &self.menu_art {
            note.push_str(&format!(
                " · stage texture {:.2} MB of the 32 MB cap",
                art.residency_bytes() as f64 / 1_000_000.0
            ));
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.reduced_motion, "Reduce motion");
            ui.weak(note);
        });
        ui.add_space(8.0);
        // --- the rows ---
        ui.heading("The Playroom");
        for l in playroom_levels() {
            if l.id == 1
                && let Some(Ok(art)) = &self.menu_art
            {
                let (beat, play) = Self::betsy_row(ui, &l, art, &spec);
                if beat && !self.reduced_motion {
                    self.menu_anim.fire_beat();
                }
                if play {
                    self.screen = Screen::P1;
                }
            } else {
                self.plain_row(ui, &l);
            }
        }
        ui.add_space(8.0);
        ui.heading("The Study — Rust mastery");
        for l in study_levels() {
            self.plain_row(ui, &l);
        }
        if !self.reduced_motion {
            // The menu's repaint cadence (DESIGN §3.5): ~30 Hz
            // while the menu is the active screen, and only
            // then — the evaluator is rate-independent.
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
    }

    /// Betsy's row: her live bust (the same part set and idle
    /// table as the stage, at row crop), her lines, her Play
    /// button. Tapping the bust fires her reaction beat.
    /// Returns `(beat, play)` intents for the caller to apply
    /// (the art borrow forbids `&mut self` in here).
    fn betsy_row(
        ui: &mut egui::Ui,
        l: &LevelDescriptor,
        art: &menuart::MenuArt,
        spec: &hands_on::codeanim::FrameSpec,
    ) -> (bool, bool) {
        let mut beat = false;
        let mut play = false;
        ui.group(|ui| {
            ui.horizontal(|ui| {
                let (bust_rect, bust_resp) =
                    ui.allocate_exact_size(egui::vec2(92.0, 88.0), egui::Sense::click());
                let painter = ui.painter_at(bust_rect);
                painter.rect_filled(bust_rect, 4.0, egui::Color32::from_rgb(0x18, 0x14, 0x22));
                menuart::draw_layers(
                    &painter,
                    art,
                    spec,
                    hands_on::menuart::BETSY_BUST_LAYERS,
                    bust_rect,
                    hands_on::menuart::BETSY_BUST_CROP,
                );
                if bust_resp.clicked() {
                    beat = true;
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("P{} — {}", l.id, l.title));
                        ui.label("▶ playable");
                    });
                    ui.label(format!("host: {} — {}", l.host.name, l.host.sketch));
                    ui.weak(l.source_system);
                    ui.weak("tap her portrait — she reacts");
                });
            });
            if ui
                .add_sized(
                    [ui.available_width(), 48.0],
                    egui::Button::new("Play P1 — First Milking"),
                )
                .clicked()
            {
                play = true;
            }
        });
        (beat, play)
    }

    /// One level row in the list presentation — the pilot's
    /// rows for hosts without a part set yet, and every Study
    /// row. Behaviour is the pre-pilot menu's, unchanged.
    fn plain_row(&mut self, ui: &mut egui::Ui, l: &LevelDescriptor) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                let tag = match l.track {
                    LevelTrack::Playroom => format!("P{}", l.id),
                    LevelTrack::Study => format!("S{}", l.id),
                };
                ui.strong(format!("{tag} — {}", l.title));
                if l.built {
                    ui.label("▶ playable");
                } else {
                    ui.weak("designed");
                }
            });
            ui.label(format!("host: {} — {}", l.host.name, l.host.sketch));
            ui.weak(l.source_system);
            if !l.built {
                return;
            }
            match l.track {
                LevelTrack::Playroom => {
                    let label = match l.id {
                        1 => "Play P1 — First Milking",
                        4 => "Open P4 — Loop Studio",
                        _ => "Play",
                    };
                    if ui
                        .add_sized([ui.available_width(), 48.0], egui::Button::new(label))
                        .clicked()
                    {
                        match l.id {
                            1 => self.screen = Screen::P1,
                            4 => self.screen = Screen::P4,
                            id => {
                                if let Some(ex) = open_exercise(LevelTrack::Playroom, id) {
                                    self.exercise = Some(ex);
                                    self.exercise_log.clear();
                                    self.screen = Screen::Exercise;
                                }
                            }
                        }
                    }
                }
                LevelTrack::Study => {
                    if ui
                        .add_sized(
                            [ui.available_width(), 48.0],
                            egui::Button::new("Sit the lesson"),
                        )
                        .clicked()
                        && let Some(ex) = open_exercise(LevelTrack::Study, l.id)
                    {
                        self.exercise = Some(ex);
                        self.exercise_log.clear();
                        self.screen = Screen::Exercise;
                    }
                }
            }
        });
    }

    fn p1_ui(&mut self, ui: &mut egui::Ui) {
        self.header(ui, "P1 — First Milking");
        let s = self.engine.snapshot();
        let host = self.engine.host();
        ui.label(format!("{} — {}", host.name, host.sketch));
        ui.label(format!("expression: {:?} · tick {}", s.expression, s.tick));
        ui.weak(style_line(host.lane, s.expression));
        ui.add_space(4.0);
        ui.add(
            egui::ProgressBar::new((s.bottle / self.cfg.bottle_capacity).clamp(0.0, 1.0) as f32)
                .text(format!(
                    "bottle {:.0}/{}",
                    s.bottle, self.cfg.bottle_capacity
                )),
        );
        ui.add(
            egui::ProgressBar::new((s.meter / 100.0) as f32)
                .text(format!("arousal {:.1}/100", s.meter)),
        );
        ui.add(
            egui::ProgressBar::new(s.fullness as f32)
                .text(format!("reservoir {:.0} stored", s.reservoir)),
        );
        ui.label(format!(
            "combo {} · spills {} · climaxes {} · bucket {:.0}",
            s.combo, s.spills, s.climax_count, s.total_produced
        ));
        if s.refractory_remaining > 0 {
            ui.label(format!(
                "refractory: {} ticks (sensitivity halved)",
                s.refractory_remaining
            ));
        }
        ui.label(format!(
            "haptics> FAKE router would emit scalar {:.3} (ceiling 0.20) — no device attached",
            self.engine.fake_haptic_scalar()
        ));
        if s.won {
            ui.colored_label(
                egui::Color32::from_rgb(0x7d, 0xe0, 0x8a),
                "*** BOTTLE FULL — level complete ***",
            );
        }
        ui.add_space(6.0);

        // Action pad: big touch targets. Locked actions stay
        // visible (SPEC §2.4) and refuse through the engine,
        // which narrates the refusal in the log.
        let full = [ui.available_width(), 56.0];
        let half = [(ui.available_width() - 8.0) / 2.0, 56.0];
        ui.horizontal(|ui| {
            if ui
                .add_sized(half, egui::Button::new("🤚 Milk — Left"))
                .clicked()
            {
                self.feed_squeeze(Hand::Left);
            }
            if ui
                .add_sized(half, egui::Button::new("🤚 Milk — Right"))
                .clicked()
            {
                self.feed_squeeze(Hand::Right);
            }
        });
        let both_locked = !Action::MilkBoth.is_unlocked(s.expression);
        if ui
            .add_sized(
                full,
                egui::Button::new(if both_locked {
                    "🔒 Both Hands (unlocks at Aroused)"
                } else {
                    "🙌 Both Hands (+50% flow, tighter window)"
                }),
            )
            .clicked()
        {
            self.feed_squeeze(Hand::Both);
        }
        ui.horizontal(|ui| {
            let caress_locked = !Action::Caress.is_unlocked(s.expression);
            if ui
                .add_sized(
                    half,
                    egui::Button::new(if caress_locked {
                        "🔒 Caress (at Smiling)"
                    } else {
                        "💗 Caress Cheek"
                    }),
                )
                .clicked()
            {
                self.feed_side(Action::Caress);
            }
            let spank_locked = !Action::Spank.is_unlocked(s.expression);
            if ui
                .add_sized(
                    half,
                    egui::Button::new(if spank_locked {
                        "🔒 Spank (at Flushed)"
                    } else {
                        "🍑 Spank"
                    }),
                )
                .clicked()
            {
                self.feed_side(Action::Spank);
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_sized(half, egui::Button::new("⏱ Wait one beat"))
                .clicked()
            {
                let tick = self.engine.snapshot().tick;
                self.engine
                    .sim_mut()
                    .advance_to(tick + self.cfg.ideal_interval_ticks);
            }
            ui.checkbox(&mut self.hard, "Hard squeeze (pressure 950)");
        });

        // The live sensitivity dial (SPEC §5.1): edits land in
        // the sim during play; the response changes in real time.
        ui.add_space(6.0);
        ui.heading("Sensitivity dial (live)");
        let mut profile = self.engine.sim().profile();
        let before = profile;
        ui.add(
            egui::Slider::new(&mut profile.gain, 0.1..=4.0)
                .text("gain")
                .fixed_decimals(2),
        );
        ui.add(
            egui::Slider::new(&mut profile.threshold, 20.0..=100.0)
                .text("threshold")
                .fixed_decimals(0),
        );
        ui.horizontal(|ui| {
            if ui.button("Preset: balanced").clicked() {
                profile = SensitivityProfile::default();
            }
            if ui.button("Preset: HIGH").clicked() {
                profile = SensitivityProfile::high();
            }
            if ui.button("Preset: LOW").clicked() {
                profile = SensitivityProfile::low();
            }
        });
        if profile != before {
            self.engine.sim_mut().set_profile(profile);
        }
        let p = self.engine.sim().profile();
        ui.weak(format!(
            "gain {:.2} · threshold {:.0} · reservoir cap {:.0} · refractory {} ticks",
            p.gain, p.threshold, p.reservoir_capacity, p.refractory_ticks
        ));

        ui.add_space(6.0);
        ui.heading("Session log");
        for line in self.engine.log_tail(5) {
            ui.label(format!("· {line}"));
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    fn p4_ui(&mut self, ui: &mut egui::Ui) {
        self.header(ui, "P4 — Loop Studio");
        ui.label(
            "Author a keyform loop for the squeeze parameter. Mireille sets \
             three briefs, in order; every loop must CLOSE (end value == \
             start value), twin-bake byte-identical from the named seed, \
             and meet the brief's own call — easing, tempo, peak.",
        );
        ui.weak(format!(
            "seed: betsy-loop-a1 · host: Mireille · briefs passed: {}/3",
            self.studio.brief_idx.min(3)
        ));
        let brief = &BRIEFS[self.studio.brief_idx.min(BRIEFS.len() - 1)];
        let mut brief_line = format!(
            "brief {} of 3: {}",
            self.studio.brief_idx.min(2) + 1,
            brief.name
        );
        if let Some(e) = brief.easing {
            brief_line.push_str(&format!(" · easing {e:?}"));
        }
        if let Some(c) = brief.cycle_ms {
            brief_line.push_str(&format!(" · cycle {c} ms"));
        }
        if let Some(t) = brief.min_tempo {
            brief_line.push_str(&format!(" · tempo ≥ {t:.0}"));
        }
        if let Some(p) = brief.min_peak {
            brief_line.push_str(&format!(" · peak ≥ {p:.1}"));
        }
        ui.label(brief_line);
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("cycle");
            ui.add(egui::DragValue::new(&mut self.studio.cycle_ms).range(100..=8000));
            ui.label("ms · easing");
            for (e, name) in [
                (Easing::Linear, "Linear"),
                (Easing::Smooth, "Smooth"),
                (Easing::EaseInOut, "EaseInOut"),
                (Easing::Hold, "Hold"),
            ] {
                ui.selectable_value(&mut self.studio.easing, e, name);
            }
        });

        // Keyform editor: one row per keyform.
        let mut remove: Option<usize> = None;
        for (i, k) in self.studio.keyforms.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("#{i}"));
                ui.add(egui::DragValue::new(&mut k.ms).range(0..=8000).prefix("t="));
                ui.label("ms");
                ui.add(egui::Slider::new(&mut k.value, 0.0..=1.0).text("value"));
                if ui.button("✕").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.studio.keyforms.remove(i);
            self.studio.gate = None;
        }
        ui.horizontal(|ui| {
            if ui.button("＋ Add keyform").clicked() {
                let value = self.studio.keyforms.first().map(|k| k.value).unwrap_or(0.0);
                self.studio.keyforms.push(KeyformDraft {
                    ms: self.studio.cycle_ms,
                    value,
                });
                self.studio.gate = None;
            }
            if ui.button("Sort by time").clicked() {
                self.studio.keyforms.sort_by_key(|k| k.ms);
            }
        });

        // Curve preview + playhead: the authored loop, looping.
        ui.add_space(6.0);
        match self.studio.track() {
            Ok(track) => {
                let (rect, _resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 150.0),
                    egui::Sense::hover(),
                );
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, 4.0, egui::Color32::from_rgb(0x18, 0x14, 0x22));
                let x_of = |ms: f64| {
                    rect.left() + (ms / f64::from(track.cycle_ms())) as f32 * rect.width()
                };
                let y_of = |v: f64| rect.bottom() - v as f32 * rect.height();
                let samples = 120usize;
                let pts: Vec<egui::Pos2> = (0..=samples)
                    .map(|i| {
                        let ms = f64::from(track.cycle_ms()) * i as f64 / samples as f64;
                        egui::pos2(x_of(ms), y_of(track.evaluate(ms as u32)))
                    })
                    .collect();
                painter.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(0xff, 0x5c, 0x8a)),
                ));
                // Closure gap: draw the open seam in red at the right edge.
                if let Err(milking_core::authoring::TrackError::LoopOpen { start, end }) =
                    track.check_closure()
                {
                    painter.line_segment(
                        [
                            egui::pos2(rect.right(), y_of(start)),
                            egui::pos2(rect.right(), y_of(end)),
                        ],
                        egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(0xff, 0x3b, 0x30)),
                    );
                }
                for k in track.keyforms() {
                    painter.circle_filled(
                        egui::pos2(x_of(f64::from(k.at_ms)), y_of(k.value)),
                        4.0,
                        egui::Color32::from_rgb(0xff, 0xd1, 0x66),
                    );
                }
                // Playhead: loops with session time, value read out below.
                let cycle = u128::from(track.cycle_ms());
                let phase = (self.started.elapsed().as_millis() % cycle) as u32;
                let v = track.evaluate(phase);
                painter.line_segment(
                    [
                        egui::pos2(x_of(f64::from(phase)), rect.top()),
                        egui::pos2(x_of(f64::from(phase)), rect.bottom()),
                    ],
                    egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(0x8a, 0xe0, 0xa8)),
                );
                ui.label(format!(
                    "preview: phase {phase} ms → squeeze parameter {v:.2} (this curve drives the same spring the game uses)"
                ));
                ui.label(format!(
                    "tempo score vs the 1000 ms ideal cycle: {:.0}/100",
                    track.tempo_score(1000)
                ));
            }
            Err(e) => {
                ui.colored_label(egui::Color32::from_rgb(0xff, 0x3b, 0x30), e);
            }
        }

        ui.add_space(6.0);
        if ui
            .add_sized(
                [ui.available_width(), 52.0],
                egui::Button::new("🔁 Bake twice & run the gate"),
            )
            .clicked()
        {
            self.studio.run_gate();
        }
        if let Some(g) = &self.studio.gate {
            ui.label(format!("brief judged: {} ({})", g.brief + 1, g.brief_name));
            ui.label(format!(
                "closure: {} ({})",
                if g.closure_ok { "PASS" } else { "FAIL" },
                g.closure_note
            ));
            ui.label(format!(
                "bake @10 ms ({} frames) · twin-run hashes {:016x} / {:016x} · identical: {}",
                g.frames,
                g.hash_a,
                g.hash_b,
                g.hash_a == g.hash_b
            ));
            ui.label(format!(
                "easing: {} · tempo score against the brief's call: {:.0}/100 ({}) · baked peak: {:.2} ({})",
                if g.easing_ok { "as called" } else { "WRONG EASING" },
                g.tempo_score,
                if g.tempo_ok { "PASS" } else { "FAIL" },
                g.peak,
                if g.peak_ok { "PASS" } else { "FAIL" }
            ));
            if g.passed {
                ui.colored_label(
                    egui::Color32::from_rgb(0x7d, 0xe0, 0x8a),
                    "GATE: PASS — Mireille runs your loop seamlessly, identically, twice.",
                );
                if self.studio.complete {
                    ui.colored_label(
                        egui::Color32::from_rgb(0x7d, 0xe0, 0x8a),
                        "ALL THREE BRIEFS PASS — the studio is yours.",
                    );
                }
            } else {
                ui.colored_label(
                    egui::Color32::from_rgb(0xff, 0x3b, 0x30),
                    "GATE: FAIL — the brief is not met (a loop that does not close cannot loop seamlessly in an engine).",
                );
            }
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// The shared exercise screen: any built level that is not
    /// P1/P4 opens here — its text panel, its verbs as buttons,
    /// one shared argument field. The exercise owns every rule;
    /// this screen is only a terminal, like the TUI's loop.
    fn exercise_ui(&mut self, ui: &mut egui::Ui) {
        let Some(mut exercise) = self.exercise.take() else {
            self.screen = Screen::Menu;
            return;
        };
        let d = *exercise.descriptor();
        let tag = match d.track {
            LevelTrack::Playroom => format!("P{}", d.id),
            LevelTrack::Study => format!("S{}", d.id),
        };
        self.header(ui, &format!("{tag} — {}", d.title));
        ui.label(format!("host: {} — {}", d.host.name, d.host.sketch));
        ui.weak(d.source_system);
        ui.add_space(4.0);
        ui.monospace(exercise.render());
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.exercise_args)
                .hint_text("arguments for the verb (e.g. numbers, names)"),
        );
        let mut clicked: Option<&'static str> = None;
        ui.horizontal_wrapped(|ui| {
            for c in exercise.commands() {
                let label = if c.args.is_empty() {
                    c.label.to_string()
                } else {
                    format!("{} {}", c.label, c.args)
                };
                if ui
                    .add_sized([170.0, 44.0], egui::Button::new(label))
                    .clicked()
                {
                    clicked = Some(c.verb);
                }
            }
        });
        if let Some(verb) = clicked {
            let args: Vec<&str> = self.exercise_args.split_whitespace().collect();
            let out = exercise.apply(verb, &args);
            self.exercise_log.push(out);
            if self.exercise_log.len() > 6 {
                self.exercise_log.remove(0);
            }
        }
        for line in &self.exercise_log {
            ui.label(format!("· {line}"));
        }
        if exercise.passed() {
            ui.colored_label(
                egui::Color32::from_rgb(0x7d, 0xe0, 0x8a),
                "*** LEVEL COMPLETE ***",
            );
        }
        self.exercise = Some(exercise);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }

    /// Drive the screenshot plan (desktop metadata capture):
    /// the menu twice — two pinned ticks, so the pair proves
    /// the idle moves (DESIGN G4) — then a played P1 session,
    /// then exit.
    fn shot_step(&mut self, ctx: &egui::Context) {
        let Some(_dir) = &self.shot_dir else { return };
        self.frame_no += 1;
        match self.shot_stage {
            0 if self.frame_no == 5 => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            3 if self.frame_no == 44 => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            1 if self.frame_no == 12 => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            _ => {}
        }
        // Screenshot images arrive as events on a later frame.
        let shots: Vec<std::sync::Arc<egui::ColorImage>> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
                .collect()
        });
        for _image in shots {
            match self.shot_stage {
                0 => {
                    #[cfg(not(target_os = "android"))]
                    self.save_shot(&_image, "1.png");
                    self.shot_stage = 3;
                }
                3 => {
                    #[cfg(not(target_os = "android"))]
                    self.save_shot(&_image, "1b.png");
                    // Move to P1 and play a few on-beat squeezes so the
                    // screenshot shows a live session, not an empty room.
                    self.screen = Screen::P1;
                    self.engine
                        .sim_mut()
                        .set_profile(SensitivityProfile::high());
                    for i in 0..6u64 {
                        let tick = i * self.cfg.ideal_interval_ticks;
                        let _ = self.engine.feed(InputEvent::Squeeze {
                            tick,
                            hand: if i % 2 == 0 { Hand::Left } else { Hand::Right },
                            pressure: 700,
                        });
                    }
                    self.shot_stage = 1;
                    self.frame_no = 6;
                }
                1 => {
                    #[cfg(not(target_os = "android"))]
                    self.save_shot(&_image, "2.png");
                    self.shot_stage = 2;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }
    }

    #[cfg(not(target_os = "android"))]
    fn save_shot(&self, image: &egui::ColorImage, name: &str) {
        let Some(dir) = &self.shot_dir else { return };
        let path = dir.join(name);
        let [w, h] = image.size;
        let mut pixels = Vec::with_capacity(w * h * 4);
        for c in &image.pixels {
            pixels.extend_from_slice(&c.to_array());
        }
        if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, pixels) {
            let _ = buf.save(&path);
        }
    }
}

impl eframe::App for HandsOnApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.styled {
            self.styled = true;
            ctx.style_mut(|s| {
                s.spacing.button_padding = egui::vec2(14.0, 10.0);
                s.spacing.item_spacing = egui::vec2(8.0, 8.0);
                if let Some(body) = s.text_styles.get_mut(&egui::TextStyle::Body) {
                    body.size = 17.0;
                }
                if let Some(button) = s.text_styles.get_mut(&egui::TextStyle::Button) {
                    button.size = 17.0;
                }
            });
        }
        self.fold_clocks();
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.screen {
                Screen::Menu => self.menu_ui(ui),
                Screen::P1 => self.p1_ui(ui),
                Screen::P4 => self.p4_ui(ui),
                Screen::Exercise => self.exercise_ui(ui),
            });
        });
        self.shot_step(ctx);
    }
}

/// Scripted headless session: the same proof the TUI's `--demo`
/// runs, through this crate's own wiring — P1 on the ideal beat
/// with a determinism twin-check, and the P4 gate on the starter
/// track. Used by `hands-on-app --smoke` and by the tests.
///
/// # Errors
/// A human-readable failure line when any assertion fails.
pub fn smoke() -> Result<String, String> {
    let cfg = Config::default();
    let run_p1 = || {
        let level = MilkingLevel::new();
        let mut engine = FeedbackEngine::new(level.descriptor().host, cfg);
        engine.sim_mut().set_profile(SensitivityProfile::high());
        for i in 0..14u64 {
            engine
                .feed(InputEvent::Squeeze {
                    tick: i * cfg.ideal_interval_ticks,
                    hand: if i % 2 == 0 { Hand::Left } else { Hand::Right },
                    pressure: 700,
                })
                .map_err(|e| format!("P1 feed failed: {e:?}"))?;
        }
        engine.sim_mut().advance_to(14 * cfg.ideal_interval_ticks);
        Ok::<_, String>(engine)
    };
    let a = run_p1()?;
    let b = run_p1()?;
    let s = a.snapshot();
    if s.bottle <= 0.0 {
        return Err(format!("P1 smoke: bottle did not fill ({})", s.bottle));
    }
    if a.sim().trace_bytes() != b.sim().trace_bytes() {
        return Err("P1 smoke: twin runs diverged".to_string());
    }
    let mut studio = StudioState::starter();
    studio.run_gate();
    let gate = studio.gate.ok_or("P4 smoke: gate did not run")?;
    if !gate.passed {
        return Err("P4 smoke: starter track failed its own gate".to_string());
    }
    // Every exercise the boundary opens must solve to a pass —
    // the headless proof the menu's other playable entries are
    // real levels, not listings.
    let mut solved = 0usize;
    for l in registry() {
        if l.built
            && let Some(mut ex) = open_exercise(l.track, l.id)
        {
            let _ = ex.solve();
            if !ex.passed() {
                return Err(format!(
                    "exercise smoke: {:?} {} did not pass its scripted solution",
                    l.track, l.id
                ));
            }
            solved += 1;
        }
    }
    Ok(format!(
        "smoke ok: P1 tick {} expression {:?} bottle {:.1} climaxes {} spills {} · twin-run identical · P4 gate PASS (hash {:016x}, {} frames) · {} exercises solved",
        s.tick, s.expression, s.bottle, s.climax_count, s.spills, gate.hash_a, gate.frames, solved
    ))
}

/// Android entry point: the activity hands us the app handle
/// and we run the same native shell as the desktop binary.
#[cfg(target_os = "android")]
#[allow(unsafe_code)] // the crate's one named exception: the exported entry symbol
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Hands-On",
        options,
        Box::new(|_cc| Ok(Box::new(HandsOnApp::new()))),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_session_passes_both_levels() {
        let line = smoke().expect("smoke must pass");
        assert!(line.contains("twin-run identical"), "{line}");
        assert!(line.contains("P4 gate PASS"), "{line}");
    }

    #[test]
    fn registry_shows_the_landed_built_set() {
        // The completion ledger, app side: flips in the same
        // commit that lands each level's engine.
        let built: Vec<u8> = playroom_levels()
            .iter()
            .filter(|l| l.built)
            .map(|l| l.id)
            .collect();
        assert_eq!(built, vec![1, 2, 3, 4, 5, 6, 7, 8, 9]);
        let study_built: Vec<u8> = study_levels()
            .iter()
            .filter(|l| l.built)
            .map(|l| l.id)
            .collect();
        assert_eq!(study_built, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(playroom_levels().len() + study_levels().len(), 17);
    }

    #[test]
    fn app_starts_on_the_menu_with_a_live_engine() {
        let app = HandsOnApp::new();
        assert_eq!(app.screen, Screen::Menu);
        assert_eq!(app.engine.host().name, "Betsy");
    }

    #[test]
    fn open_loop_fails_the_studio_gate() {
        let mut studio = StudioState::starter();
        studio.keyforms[2].value = 0.4; // end != start: the loop pops
        studio.run_gate();
        let gate = studio.gate.expect("gate runs on a valid track");
        assert!(!gate.closure_ok);
        assert!(!gate.passed);
    }
}
