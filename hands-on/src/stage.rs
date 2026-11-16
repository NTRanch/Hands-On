//! P3 — Stage Systems: order the club scene (CURRICULUM P3).
//!
//! The source system is Strobe's Bevy stage: five systems run
//! the club scene every frame — **Input** writes the event
//! queue, **Rig** reads events and writes the pose, **Physics**
//! reads the pose and writes body state, **Haptics** reads body
//! state and writes the signal, **Render** reads pose + signal
//! and writes the frame. The lesson is the schedule board:
//! a system that runs *before its producer* reads last frame's
//! data (a stale read — the scene lags one frame behind
//! itself), a system that touches a component it never
//! *declared* works blind (the engine cannot schedule around a
//! query it cannot see), two systems declaring **mutable**
//! access to one component alias each other (the scene can
//! never be proven stable), and change detection is a thing
//! you *turn on*, not a thing you hope for.
//!
//! The run is 240 fixed steps under a rising event load
//! (2 → 4 → 6 → 8 events per frame across four blocks). The
//! board passes when all 240 frames run clean **and** change
//! detection is on. Every fault class is computed from the
//! board, mechanically — Vega does not grade on vibes.

use std::collections::BTreeSet;

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::{LevelDescriptor, Track, descriptor};

/// Frames in one judged run.
pub const TOTAL_FRAMES: usize = 240;
/// Frames per feedback block (the feeder hears blocks, not
/// frames — ten frames of scene per reaction).
pub const BLOCK_FRAMES: usize = 10;

/// One stage system.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SystemId {
    /// Writes the event queue.
    Input,
    /// Reads events, writes the pose.
    Rig,
    /// Reads the pose, writes body state.
    Physics,
    /// Reads body state, writes the signal.
    Haptics,
    /// Reads pose + signal, writes the frame.
    Render,
}

impl SystemId {
    /// All five systems, in canonical schedule order.
    pub const ALL: [SystemId; 5] = [
        SystemId::Input,
        SystemId::Rig,
        SystemId::Physics,
        SystemId::Haptics,
        SystemId::Render,
    ];

    /// The system's board name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            SystemId::Input => "input",
            SystemId::Rig => "rig",
            SystemId::Physics => "physics",
            SystemId::Haptics => "haptics",
            SystemId::Render => "render",
        }
    }

    /// Parse a board name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        SystemId::ALL.iter().copied().find(|sys| sys.name() == s)
    }
}

/// One component the systems pass between them.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Component {
    /// The event queue (Input's product).
    Events,
    /// The rig pose (Rig's product).
    Pose,
    /// Physics body state (Physics' product).
    Body,
    /// The haptics signal (Haptics' product).
    Signal,
    /// The rendered frame (Render's product).
    Frame,
}

impl Component {
    /// All five components.
    pub const ALL: [Component; 5] = [
        Component::Events,
        Component::Pose,
        Component::Body,
        Component::Signal,
        Component::Frame,
    ];

    /// The component's board name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Component::Events => "events",
            Component::Pose => "pose",
            Component::Body => "body",
            Component::Signal => "signal",
            Component::Frame => "frame",
        }
    }

    /// Parse a board name.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Component::ALL.iter().copied().find(|c| c.name() == s)
    }
}

/// A declared (or actual) access mode.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Access {
    /// Read-only.
    Ro,
    /// Read-write (mutable query).
    Rw,
}

impl Access {
    /// Does a declaration of `self` cover an actual access of
    /// `needed`? A mutable declaration covers a read; a
    /// read-only declaration never covers a write.
    #[must_use]
    pub fn covers(self, needed: Access) -> bool {
        self == Access::Rw || self == needed
    }

    /// Parse `ro` / `rw`.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ro" => Some(Access::Ro),
            "rw" => Some(Access::Rw),
            _ => None,
        }
    }

    /// The board spelling.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Access::Ro => "ro",
            Access::Rw => "rw",
        }
    }
}

/// What a system *actually* does — the ground truth the board
/// is judged against. Declarations are the player's claims;
/// this table is the scene's reality.
#[must_use]
pub fn true_access(sys: SystemId) -> &'static [(Component, Access)] {
    match sys {
        SystemId::Input => &[(Component::Events, Access::Rw)],
        SystemId::Rig => &[
            (Component::Events, Access::Ro),
            (Component::Pose, Access::Rw),
        ],
        SystemId::Physics => &[(Component::Pose, Access::Ro), (Component::Body, Access::Rw)],
        SystemId::Haptics => &[
            (Component::Body, Access::Ro),
            (Component::Signal, Access::Rw),
        ],
        SystemId::Render => &[
            (Component::Pose, Access::Ro),
            (Component::Signal, Access::Ro),
            (Component::Frame, Access::Rw),
        ],
    }
}

/// The unique producer of a component (its mutable writer in
/// the true table).
#[must_use]
pub fn producer(comp: Component) -> SystemId {
    match comp {
        Component::Events => SystemId::Input,
        Component::Pose => SystemId::Rig,
        Component::Body => SystemId::Physics,
        Component::Signal => SystemId::Haptics,
        Component::Frame => SystemId::Render,
    }
}

/// The event load at a frame: 2, 4, 6, 8 across the run's four
/// blocks — the scene gets busier; the schedule must hold.
#[must_use]
pub fn event_load(frame: usize) -> usize {
    2 + (frame / 60).min(3) * 2
}

/// A class of schedule instability.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FaultKind {
    /// A system read a component whose producer had not run
    /// yet this frame: it read last frame's data.
    StaleRead,
    /// A system touched a component its declaration does not
    /// cover: the engine scheduled blind.
    UndeclaredTouch,
}

/// One frame's fault (only the first few are kept — the
/// classes are the lesson, not the flood).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FrameFault {
    /// The frame it first showed on.
    pub frame: usize,
    /// The system at fault.
    pub system: SystemId,
    /// The component involved.
    pub component: Component,
    /// The instability class.
    pub kind: FaultKind,
}

/// The judged outcome of one 240-frame run.
#[derive(Clone, Debug, PartialEq)]
pub struct RunReport {
    /// Frames with no fault of any class.
    pub clean_frames: usize,
    /// Frames judged (always [`TOTAL_FRAMES`]).
    pub total_frames: usize,
    /// The first faults, by class.
    pub faults: Vec<FrameFault>,
    /// The aliased component and the two mutable declarers,
    /// when two systems declare `rw` on one component.
    pub alias: Option<(Component, SystemId, SystemId)>,
    /// Change detection was on for the run.
    pub watch_on: bool,
    /// The board passed: every frame clean, no alias, watch on.
    pub passed: bool,
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "move",
        label: "Move system",
        args: "<system> <1..5>",
    },
    ExerciseCommand {
        verb: "swap",
        label: "Swap systems",
        args: "<a> <b>",
    },
    ExerciseCommand {
        verb: "declare",
        label: "Declare access",
        args: "<system> <component> <ro|rw>",
    },
    ExerciseCommand {
        verb: "undeclare",
        label: "Undeclare",
        args: "<system> <component>",
    },
    ExerciseCommand {
        verb: "watch",
        label: "Change detection",
        args: "<on|off>",
    },
    ExerciseCommand {
        verb: "run",
        label: "Run 240 frames",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset the board",
        args: "",
    },
];

/// The P3 engine: Vega's schedule board.
pub struct StageSystems {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    order: Vec<SystemId>,
    declared: BTreeSet<(SystemId, Component, Access)>,
    watch: bool,
    last_run: Option<RunReport>,
}

impl StageSystems {
    /// The board as the shift starts: Physics scheduled ahead
    /// of Rig (stale pose reads), Haptics' read of Body never
    /// declared (blind), change detection off. Three lessons
    /// on one board.
    #[must_use]
    pub fn new() -> Self {
        let descriptor = descriptor(Track::Playroom, 3);
        let mut stage = Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            order: Vec::new(),
            declared: BTreeSet::new(),
            watch: false,
            last_run: None,
        };
        stage.reset_board();
        stage
    }

    fn reset_board(&mut self) {
        self.order = vec![
            SystemId::Input,
            SystemId::Physics,
            SystemId::Rig,
            SystemId::Haptics,
            SystemId::Render,
        ];
        self.declared.clear();
        for sys in SystemId::ALL {
            for &(comp, acc) in true_access(sys) {
                // The one missing declaration: Haptics reads
                // Body and never said so.
                if (sys, comp) != (SystemId::Haptics, Component::Body) {
                    self.declared.insert((sys, comp, acc));
                }
            }
        }
        self.watch = false;
        self.last_run = None;
    }

    fn declared_access(&self, sys: SystemId, comp: Component) -> Option<Access> {
        self.declared
            .iter()
            .filter(|(s, c, _)| *s == sys && *c == comp)
            .map(|(_, _, a)| *a)
            .max()
    }

    fn find_alias(&self) -> Option<(Component, SystemId, SystemId)> {
        for comp in Component::ALL {
            let writers: Vec<SystemId> = SystemId::ALL
                .iter()
                .copied()
                .filter(|sys| self.declared_access(*sys, comp) == Some(Access::Rw))
                .collect();
            if writers.len() >= 2 {
                return Some((comp, writers[0], writers[1]));
            }
        }
        None
    }

    /// Run the scene: 240 fixed steps on the current board.
    /// Deterministic — the same board always judges the same.
    pub fn run(&mut self) -> RunReport {
        let alias = self.find_alias();
        let mut faults: Vec<FrameFault> = Vec::new();
        let mut clean_frames = 0usize;
        let mut block_dirty = false;
        for frame in 0..TOTAL_FRAMES {
            let mut ran = [false; 5];
            let mut dirty = alias.is_some();
            for &sys in &self.order {
                for &(comp, acc) in true_access(sys) {
                    let covered = self
                        .declared_access(sys, comp)
                        .is_some_and(|d| d.covers(acc));
                    if !covered {
                        dirty = true;
                        if faults.len() < 12 {
                            faults.push(FrameFault {
                                frame,
                                system: sys,
                                component: comp,
                                kind: FaultKind::UndeclaredTouch,
                            });
                        }
                    }
                    if acc == Access::Ro {
                        let prod = producer(comp);
                        if prod != sys && !ran[prod as usize] {
                            dirty = true;
                            if faults.len() < 12 {
                                faults.push(FrameFault {
                                    frame,
                                    system: sys,
                                    component: comp,
                                    kind: FaultKind::StaleRead,
                                });
                            }
                        }
                    }
                }
                ran[sys as usize] = true;
            }
            if !dirty {
                clean_frames += 1;
            }
            block_dirty |= dirty;
            if (frame + 1) % BLOCK_FRAMES == 0 {
                if block_dirty {
                    self.feeder.failure();
                } else {
                    self.feeder.success();
                }
                block_dirty = false;
            }
        }
        let report = RunReport {
            clean_frames,
            total_frames: TOTAL_FRAMES,
            faults,
            alias,
            watch_on: self.watch,
            passed: clean_frames == TOTAL_FRAMES && alias.is_none() && self.watch,
        };
        self.last_run = Some(report.clone());
        report
    }

    /// Move a system to a 1-based position in the schedule.
    pub fn move_system(&mut self, sys: SystemId, pos: usize) -> String {
        if !(1..=5).contains(&pos) {
            return "position must be 1..5.".to_string();
        }
        self.order.retain(|s| *s != sys);
        self.order.insert(pos - 1, sys);
        format!("{} now runs at position {pos}.", sys.name())
    }

    /// Swap two systems' schedule positions.
    pub fn swap(&mut self, a: SystemId, b: SystemId) -> String {
        let (Some(ia), Some(ib)) = (
            self.order.iter().position(|s| *s == a),
            self.order.iter().position(|s| *s == b),
        ) else {
            return "both systems must be on the board.".to_string();
        };
        self.order.swap(ia, ib);
        format!("{} and {} swapped.", a.name(), b.name())
    }

    /// Declare (or re-declare) one access.
    pub fn declare(&mut self, sys: SystemId, comp: Component, acc: Access) -> String {
        self.declared.retain(|(s, c, _)| !(*s == sys && *c == comp));
        self.declared.insert((sys, comp, acc));
        format!("{} declares {} {}.", sys.name(), comp.name(), acc.name())
    }

    /// Remove one declaration.
    pub fn undeclare(&mut self, sys: SystemId, comp: Component) -> String {
        let before = self.declared.len();
        self.declared.retain(|(s, c, _)| !(*s == sys && *c == comp));
        if self.declared.len() < before {
            format!("{} no longer declares {}.", sys.name(), comp.name())
        } else {
            format!(
                "{} had no declaration on {} to remove.",
                sys.name(),
                comp.name()
            )
        }
    }
}

impl Default for StageSystems {
    fn default() -> Self {
        Self::new()
    }
}

impl Exercise for StageSystems {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "move" => {
                let (Some(sys), Some(pos)) = (
                    args.first().and_then(|a| SystemId::parse(a)),
                    args.get(1).and_then(|a| a.parse::<usize>().ok()),
                ) else {
                    return "usage: move <system> <1..5>".to_string();
                };
                self.move_system(sys, pos)
            }
            "swap" => {
                let (Some(a), Some(b)) = (
                    args.first().and_then(|s| SystemId::parse(s)),
                    args.get(1).and_then(|s| SystemId::parse(s)),
                ) else {
                    return "usage: swap <system> <system>".to_string();
                };
                self.swap(a, b)
            }
            "declare" => {
                let (Some(sys), Some(comp), Some(acc)) = (
                    args.first().and_then(|s| SystemId::parse(s)),
                    args.get(1).and_then(|s| Component::parse(s)),
                    args.get(2).and_then(|s| Access::parse(s)),
                ) else {
                    return "usage: declare <system> <component> <ro|rw>".to_string();
                };
                self.declare(sys, comp, acc)
            }
            "undeclare" => {
                let (Some(sys), Some(comp)) = (
                    args.first().and_then(|s| SystemId::parse(s)),
                    args.get(1).and_then(|s| Component::parse(s)),
                ) else {
                    return "usage: undeclare <system> <component>".to_string();
                };
                self.undeclare(sys, comp)
            }
            "watch" => match args.first().copied() {
                Some("on") => {
                    self.watch = true;
                    "change detection ON — the engine will see what moved.".to_string()
                }
                Some("off") => {
                    self.watch = false;
                    "change detection off.".to_string()
                }
                _ => "usage: watch <on|off>".to_string(),
            },
            "run" => {
                let r = self.run();
                let mut line = format!(
                    "ran {} frames under load 2→8: {} clean",
                    r.total_frames, r.clean_frames
                );
                if let Some((comp, a, b)) = r.alias {
                    line.push_str(&format!(
                        " · ALIASED: {} and {} both declare rw on {} — the scene cannot be proven stable",
                        a.name(),
                        b.name(),
                        comp.name()
                    ));
                }
                if !r.watch_on {
                    line.push_str(" · change detection was OFF");
                }
                line.push_str(if r.passed {
                    " · the scene HOLDS"
                } else {
                    " · the scene does not hold"
                });
                line
            }
            "reset" => {
                self.reset_board();
                "the board is back as the shift started it.".to_string()
            }
            _ => format!("unknown command: {verb}"),
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P3 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str("schedule board (in run order):\n");
        for (i, sys) in self.order.iter().enumerate() {
            let decls: Vec<String> = true_access(*sys)
                .iter()
                .map(|(comp, _)| match self.declared_access(*sys, *comp) {
                    Some(a) => format!("{} {}", comp.name(), a.name()),
                    None => format!("{} ??", comp.name()),
                })
                .collect();
            out.push_str(&format!(
                "  {}. {:8} declares: {}\n",
                i + 1,
                sys.name(),
                decls.join(", ")
            ));
        }
        out.push_str(&format!(
            "change detection: {} · event load over the run: 2 → 4 → 6 → 8 per frame\n",
            if self.watch { "ON" } else { "off" }
        ));
        if let Some(r) = &self.last_run {
            out.push_str(&format!(
                "last run: {}/{} frames clean",
                r.clean_frames, r.total_frames
            ));
            if let Some((comp, a, b)) = r.alias {
                out.push_str(&format!(
                    " · aliased {} ({} + {})",
                    comp.name(),
                    a.name(),
                    b.name()
                ));
            }
            for f in r.faults.iter().take(3) {
                out.push_str(&format!(
                    "\n  frame {}: {} {} {}",
                    f.frame,
                    f.system.name(),
                    match f.kind {
                        FaultKind::StaleRead => "stale-read",
                        FaultKind::UndeclaredTouch => "undeclared",
                    },
                    f.component.name()
                ));
            }
            out.push_str(if r.passed {
                "\n*** SCENE HOLDS — LEVEL COMPLETE ***\n"
            } else {
                "\n"
            });
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn passed(&self) -> bool {
        self.last_run.as_ref().is_some_and(|r| r.passed)
    }

    fn solve(&mut self) -> String {
        self.order = SystemId::ALL.to_vec();
        self.declared.clear();
        for sys in SystemId::ALL {
            for &(comp, acc) in true_access(sys) {
                self.declared.insert((sys, comp, acc));
            }
        }
        self.watch = true;
        let r = self.run();
        format!(
            "canonical order, true declarations, change detection on: {}/{} frames clean, passed {}",
            r.clean_frames, r.total_frames, r.passed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solving_the_board_passes() {
        let mut stage = StageSystems::new();
        stage.solve();
        assert!(stage.passed());
        let r = stage.last_run.as_ref().unwrap();
        assert_eq!(r.clean_frames, TOTAL_FRAMES);
        assert!(r.faults.is_empty());
        assert!(r.watch_on);
    }

    #[test]
    fn the_starting_board_fails_three_ways() {
        let mut stage = StageSystems::new();
        let r = stage.run();
        assert!(!r.passed);
        assert!(
            r.faults.iter().any(|f| f.kind == FaultKind::StaleRead
                && f.system == SystemId::Physics
                && f.component == Component::Pose),
            "Physics must stale-read Pose: {:?}",
            r.faults
        );
        assert!(
            r.faults.iter().any(|f| f.kind == FaultKind::UndeclaredTouch
                && f.system == SystemId::Haptics
                && f.component == Component::Body),
            "Haptics must touch Body undeclared: {:?}",
            r.faults
        );
        assert!(!r.watch_on, "the starting board has watch off");
    }

    #[test]
    fn an_aliased_mutable_query_fails_with_the_pair_named() {
        let mut stage = StageSystems::new();
        stage.solve();
        // Rig also declares mutable access to Events: two
        // writers, one component.
        stage.declare(SystemId::Rig, Component::Events, Access::Rw);
        let r = stage.run();
        assert_eq!(
            r.alias,
            Some((Component::Events, SystemId::Input, SystemId::Rig))
        );
        assert_eq!(r.clean_frames, 0, "an aliased scene never stabilizes");
        assert!(!r.passed);
    }

    #[test]
    fn watch_off_fails_despite_a_clean_scene() {
        let mut stage = StageSystems::new();
        stage.solve();
        stage.watch = false;
        let r = stage.run();
        assert_eq!(r.clean_frames, TOTAL_FRAMES);
        assert!(!r.passed, "240 clean frames are not enough with watch off");
    }

    #[test]
    fn removing_a_declaration_blinds_the_system() {
        let mut stage = StageSystems::new();
        stage.solve();
        stage.undeclare(SystemId::Render, Component::Signal);
        let r = stage.run();
        assert!(
            r.faults
                .iter()
                .any(|f| f.kind == FaultKind::UndeclaredTouch && f.system == SystemId::Render)
        );
        assert!(!r.passed);
    }

    #[test]
    fn twin_runs_judge_identically() {
        let mut a = StageSystems::new();
        let mut b = StageSystems::new();
        assert_eq!(a.run(), b.run());
        a.solve();
        b.solve();
        assert_eq!(a.last_run, b.last_run);
    }

    #[test]
    fn the_load_ramps_across_the_run() {
        assert_eq!(event_load(0), 2);
        assert_eq!(event_load(59), 2);
        assert_eq!(event_load(60), 4);
        assert_eq!(event_load(120), 6);
        assert_eq!(event_load(180), 8);
        assert_eq!(event_load(239), 8);
    }
}
