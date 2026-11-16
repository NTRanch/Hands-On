//! hands-on — the estate's game-system learning crate
//! (IDEA-0093). Levels codify real engine systems as minigames;
//! a shared feedback engine turns exercise success into live
//! stimulation feedback on each level's host girl.
//!
//! This binary is the TUI the Neovim routes launch. It runs in
//! any terminal, including a Neovim terminal buffer (Torogao
//! Addition V pattern). I/O is plain line-buffered stdin/stdout —
//! zero extra dependencies, scriptable, and smoke-testable:
//!
//! ```text
//! hands-on --demo        scripted session, prints state, exits
//! hands-on --menu-anim   Betsy's animated menu panel at two
//!                        pinned ticks (the DP-3 capture pair)
//! hands-on --menu-perf   menu animation cost read (eval,
//!                        compose, atlas residency)
//! printf '1\nf\nj\nq\n' | hands-on
//! ```
//!
//! Level 1 commands (one per line): f/j squeeze L/R, F/J hard
//! squeeze, b both hands, c caress, s spank, w wait one beat,
//! +/- gain dial, T/t threshold dial, d dial, studio … (loop
//! exercise), menu, q.

#![forbid(unsafe_code)]

use std::io::{BufRead, Write};
use std::time::Instant;

use milking_core::affordance::Action;
use milking_core::authoring::{Easing, Keyform, Track};
use milking_core::sim::{Config, Hand, InputEvent, SensitivityProfile};

use hands_on::exercise::{Exercise, open_exercise};
use hands_on::feedback::FeedbackEngine;
use hands_on::level::{
    Level, MilkingLevel, Track as LevelTrack, playroom_levels, registry, study_levels,
};
use hands_on::menuart::BetsyPanel;

/// The menu's animation tick at a wall-clock anchor: elapsed
/// time folded into codeanim ticks (240 Hz), the same rule
/// the level loops fold by. Her pose at a menu print is a
/// pure function of this tick.
fn menu_tick(anchor: Instant) -> u64 {
    (anchor.elapsed().as_millis() as u64).saturating_mul(hands_on::codeanim::TICK_HZ) / 1000
}

fn print_menu(tick: u64, panel: Option<&BetsyPanel>) {
    println!("=== hands-on — learn the systems by playing them ===");
    println!("-- The Playroom (game systems + deterministic animation, taught by playing) --");
    for l in playroom_levels() {
        println!(
            "  {}. {}  [{}]  host: {} — {}",
            l.id,
            l.title,
            if l.built { "playable" } else { "designed" },
            l.host.name,
            l.source_system
        );
        // DP-3 parity pilot: Betsy's animated presence rides
        // her menu entry — the same part set and idle table
        // the app stage evaluates, half-blocked for the
        // terminal. Other rows are unchanged in the pilot.
        if l.id == 1 {
            match panel {
                Some(panel) => {
                    println!("    — Betsy, live on the menu stage (codeanim pilot) —");
                    print!("{}", panel.render(tick));
                }
                None => println!("    (menu art unavailable — see --menu-anim)"),
            }
        }
    }
    println!("-- The Study (Rust mastery lessons) --");
    for l in study_levels() {
        println!(
            "  S{}. {}  [{}]  host: {} — {}",
            l.id,
            l.title,
            if l.built { "playable" } else { "designed" },
            l.host.name,
            l.source_system
        );
    }
    println!("Pick a Playroom number (1..9), a Study lesson (S1..S8), or q.");
}

fn show_dial(engine: &FeedbackEngine) {
    let p = engine.sim().profile();
    println!(
        "sensitivity dial ({}): gain {:.2}  threshold {:.0}  reservoir cap {:.0}  refractory {} ticks",
        engine.host().name,
        p.gain,
        p.threshold,
        p.reservoir_capacity,
        p.refractory_ticks
    );
}

fn studio(args: &[&str]) {
    if args.len() < 3 {
        println!("usage: studio <cycle_ms> <linear|smooth|easeinout|hold> <ms=value,...>");
        return;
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
            match track.check_closure() {
                Ok(()) => println!("  loop closure: PASS (end value == start value)"),
                Err(e) => println!("  loop closure: FAIL ({e:?}) — this loop would pop"),
            }
            println!(
                "  tempo score vs the 1000 ms ideal cycle: {:.0}/100",
                track.tempo_score(1000)
            );
            if let Ok(table) = track.bake(50) {
                let glyphs = " .:-=+*#%@";
                let line: String = table
                    .iter()
                    .map(|v| {
                        let idx = (v.clamp(0.0, 1.0) * (glyphs.len() - 1) as f64).round() as usize;
                        glyphs.chars().nth(idx).unwrap_or(' ')
                    })
                    .collect();
                println!("  bake @50 ms: |{line}|");
            }
        }
        Err(e) => println!("  track rejected: {e:?}"),
    }
}

/// Play Level 1 interactively on stdin/stdout until `menu`/`q`.
fn play_level_1(lines: &mut impl Iterator<Item = std::io::Result<String>>) {
    let cfg = Config::default();
    let level = MilkingLevel::new();
    let host = level.descriptor().host;
    let mut engine = FeedbackEngine::new(host, cfg);
    let mut clock = Instant::now();
    println!(
        "Level 1: {} — hosted by {} ({})",
        level.descriptor().title,
        host.name,
        host.sketch
    );
    println!("Commands: f j F J b c s w + - T t d studio … menu q");
    show_dial(&engine);
    print!("{}", engine.render(&cfg));

    while let Some(Ok(line)) = lines.next() {
        // Fold elapsed real time into fixed ticks (capped), so
        // tempo is graded by the core — mashing Enter spills.
        let elapsed_ms = clock.elapsed().as_millis() as u64;
        clock = Instant::now();
        let elapsed_ticks = (elapsed_ms * u64::from(cfg.tick_hz) / 1000).min(60 * 30);
        let now_tick = engine.snapshot().tick;
        engine.sim_mut().advance_to(now_tick + elapsed_ticks);

        let cmd = line.trim();
        let tick = engine.snapshot().tick;
        match cmd {
            "q" | "menu" => return,
            "f" | "j" | "F" | "J" | "b" => {
                let (hand, pressure) = match cmd {
                    "f" => (Hand::Left, 700),
                    "j" => (Hand::Right, 700),
                    "F" => (Hand::Left, 950),
                    "J" => (Hand::Right, 950),
                    _ => (Hand::Both, 700),
                };
                let _ = engine.feed(InputEvent::Squeeze {
                    tick,
                    hand,
                    pressure,
                });
            }
            "c" | "s" => {
                let action = if cmd == "c" {
                    Action::Caress
                } else {
                    Action::Spank
                };
                let _ = engine.feed(InputEvent::Side { tick, action });
            }
            "w" => engine.sim_mut().advance_to(tick + cfg.ideal_interval_ticks),
            "+" | "-" => {
                let mut p = engine.sim().profile();
                p.gain = (p.gain + if cmd == "+" { 0.15 } else { -0.15 }).clamp(0.1, 4.0);
                engine.sim_mut().set_profile(p);
                show_dial(&engine);
            }
            "T" | "t" => {
                let mut p = engine.sim().profile();
                p.threshold =
                    (p.threshold + if cmd == "T" { -5.0 } else { 5.0 }).clamp(20.0, 100.0);
                engine.sim_mut().set_profile(p);
                show_dial(&engine);
            }
            "d" => show_dial(&engine),
            _ if cmd.starts_with("studio") => {
                let args: Vec<&str> = cmd.split_whitespace().skip(1).collect();
                studio(&args);
            }
            "" => {}
            _ => println!("  unknown command: {cmd}"),
        }
        print!("{}", engine.render(&cfg));
        print!("> ");
        let _ = std::io::stdout().flush();
    }
}

/// Play one built exercise behind the exercise boundary
/// (SPEC §6.3): render the panel, forward verbs, repeat. The
/// exercise owns every rule; this loop is only a terminal.
fn play_exercise(
    lines: &mut impl Iterator<Item = std::io::Result<String>>,
    mut exercise: Box<dyn Exercise>,
) {
    let d = *exercise.descriptor();
    println!(
        "{} — hosted by {} ({})",
        d.title, d.host.name, d.host.sketch
    );
    let verbs: Vec<String> = exercise
        .commands()
        .iter()
        .map(|c| {
            if c.args.is_empty() {
                c.verb.to_string()
            } else {
                format!("{} {}", c.verb, c.args)
            }
        })
        .collect();
    println!("Commands: {} · menu/q to leave", verbs.join(" · "));
    print!("{}", exercise.render());
    while let Some(Ok(line)) = lines.next() {
        let cmd = line.trim();
        match cmd {
            "q" | "menu" => return,
            "" => {}
            _ => {
                let mut parts = cmd.split_whitespace();
                let verb = parts.next().unwrap_or("");
                let args: Vec<&str> = parts.collect();
                println!("{}", exercise.apply(verb, &args));
            }
        }
        print!("{}", exercise.render());
        print!("> ");
        let _ = std::io::stdout().flush();
    }
}

/// Scripted headless session: proves the framework end-to-end
/// with no terminal — menu, Level 1 on the ideal beat, the dial,
/// a studio closure check, and a final state print.
fn demo() {
    let cfg = Config::default();
    let panel = BetsyPanel::load().ok();
    print_menu(0, panel.as_ref());
    let level = MilkingLevel::new();
    let mut engine = FeedbackEngine::new(level.descriptor().host, cfg);
    // Betsy on a livelier dial for a compact demo.
    engine.sim_mut().set_profile(SensitivityProfile::high());
    for i in 0..14u64 {
        let hand = if i.is_multiple_of(2) {
            Hand::Left
        } else {
            Hand::Right
        };
        let _ = engine.feed(InputEvent::Squeeze {
            tick: i * cfg.ideal_interval_ticks,
            hand,
            pressure: 700,
        });
    }
    engine.sim_mut().advance_to(14 * cfg.ideal_interval_ticks);
    print!("{}", engine.render(&cfg));
    studio(&["1000", "smooth", "0=0,400=1,1000=0"]);
    let s = engine.snapshot();
    println!(
        "demo ok: tick {} expression {:?} bottle {:.1} climaxes {} spills {}",
        s.tick, s.expression, s.bottle, s.climax_count, s.spills
    );
    // Every exercise the boundary opens must solve to a pass —
    // the headless proof that each built level is playable as
    // designed, not just listed.
    for l in registry() {
        if l.built
            && let Some(mut ex) = open_exercise(l.track, l.id)
        {
            let _ = ex.solve();
            let tag = match l.track {
                LevelTrack::Playroom => format!("P{}", l.id),
                LevelTrack::Study => format!("S{}", l.id),
            };
            println!("{tag} demo: exercise solve → passed: {}", ex.passed());
        }
    }
}

/// The DP-3 capture pair: Betsy's menu panel at two pinned
/// ticks — 40 (eyes open, breath rising) and 352 (mid-blink,
/// tail swung) — so the idle's movement is provable from
/// scriptable output, in this shell's line-buffered idiom.
fn menu_anim() {
    let panel = match BetsyPanel::load() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("menu art failed to load: {e}");
            std::process::exit(1);
        }
    };
    for tick in [40_u64, 352] {
        println!("--- Betsy menu panel @ tick {tick} ---");
        print!("{}", panel.render(tick));
    }
}

/// The menu animation cost read (E1 performance gate):
/// evaluator cost, full-frame compose cost, panel render
/// cost, and the atlas's texture residency against the
/// 32 MB Android cap.
fn menu_perf() {
    use hands_on::menuart;
    let t0 = Instant::now();
    let atlas = match menuart::betsy_atlas() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("menu art failed to load: {e}");
            std::process::exit(1);
        }
    };
    let atlas_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "atlas: {}x{} built in {atlas_ms:.1} ms · residency {} bytes (cap {})",
        atlas.image.width(),
        atlas.image.height(),
        atlas.residency_bytes(),
        menuart::RESIDENCY_CAP_BYTES
    );
    let t0 = Instant::now();
    let mut acc = 0.0;
    for i in 0..10_000_u64 {
        acc += std::hint::black_box(menuart::betsy_idle(i, None, 1.0)).poses[3]
            .affine
            .b;
    }
    let eval_us = t0.elapsed().as_secs_f64() * 1e6 / 10_000.0;
    println!("evaluate betsy_idle: {eval_us:.2} us/eval (checksum {acc:.4})");
    let spec = menuart::betsy_idle(90, None, 1.0);
    let t0 = Instant::now();
    let mut bytes = 0_usize;
    for _ in 0..20 {
        bytes += std::hint::black_box(menuart::compose(&atlas, &spec))
            .as_raw()
            .len();
    }
    let compose_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
    println!("compose full stage frame: {compose_ms:.2} ms/frame ({bytes} bytes out)");
    let panel = BetsyPanel::load().expect("panel loads after atlas");
    let t0 = Instant::now();
    for i in 0..20_u64 {
        std::hint::black_box(panel.render(i * 15));
    }
    let panel_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
    println!("tui panel render: {panel_ms:.2} ms/frame");
}

fn main() {
    if std::env::args().any(|a| a == "--demo") {
        demo();
        return;
    }
    if std::env::args().any(|a| a == "--menu-anim") {
        menu_anim();
        return;
    }
    if std::env::args().any(|a| a == "--menu-perf") {
        menu_perf();
        return;
    }
    let panel = BetsyPanel::load().ok();
    let menu_anchor = Instant::now();
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    print_menu(menu_tick(menu_anchor), panel.as_ref());
    while let Some(Ok(line)) = lines.next() {
        match line.trim() {
            "q" => break,
            "1" => play_level_1(&mut lines),
            "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                let id: u8 = line.trim().parse().unwrap_or(0);
                match open_exercise(LevelTrack::Playroom, id) {
                    Some(ex) => play_exercise(&mut lines, ex),
                    None => {
                        if let Some(l) = playroom_levels().iter().find(|l| l.id == id) {
                            println!(
                                "Playroom P{} ({}) is designed, not built yet — see CURRICULUM.md. Host: {} ({}).",
                                l.id, l.title, l.host.name, l.host.sketch
                            );
                        }
                    }
                }
                print_menu(menu_tick(menu_anchor), panel.as_ref());
            }
            lesson if lesson.starts_with(['S', 's']) => {
                let id: u8 = lesson[1..].parse().unwrap_or(0);
                match open_exercise(LevelTrack::Study, id) {
                    Some(ex) => play_exercise(&mut lines, ex),
                    None => {
                        if let Some(l) = registry()
                            .iter()
                            .find(|l| l.track == LevelTrack::Study && l.id == id)
                        {
                            println!(
                                "Lesson S{} ({}) is codified but not built yet — designed only. See CURRICULUM.md's Study section. Host: {} ({}).",
                                l.id, l.title, l.host.name, l.host.sketch
                            );
                        } else {
                            println!("unknown Lesson: {lesson}");
                        }
                    }
                }
                print_menu(menu_tick(menu_anchor), panel.as_ref());
            }
            "" => {}
            other => println!("unknown selection: {other}"),
        }
        if line.trim() == "1" {
            print_menu(menu_tick(menu_anchor), panel.as_ref());
        }
    }
}
