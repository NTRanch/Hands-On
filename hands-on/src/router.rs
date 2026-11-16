//! P5 — Router's Gate: the torogao-haptics safety contract,
//! played (CURRICULUM P5).
//!
//! The router here mirrors the estate's real gate — ache's
//! `decide()` — rule for rule in shape: a **pure** gate function
//! takes a snapshot of the safety state plus a typed intent and
//! returns `Allow` (carrying the *effective*, clamped values —
//! nothing is silently changed) or `Deny` with a structured
//! reason. Around it, the contract's four named rules:
//!
//! - **Ceiling clamp** — a configured ceiling in `1..=20`
//!   clamps every emission in code; 20 is the hard wire max
//!   (ache's `INTENSITY_CEILING_MAX`), and an intent above it
//!   is malformed, not clamped.
//! - **Heartbeat watchdog** — 5 s (300 ticks at the core's
//!   60 Hz; ache's `WATCHDOG_SECS_DEFAULT`) without a heartbeat
//!   trips the gate.
//! - **Synchronous stop** — a stop is total on the same tick:
//!   no partial output, nothing half-delivered.
//! - **No resume on reconnect** — a dropped or stopped session
//!   never resumes; the only way back is a deliberate *new*
//!   session (rearm), numbered, from the top.
//!
//! The exercise: three shifts (rounds) of cue sheets. Route
//! each cue lawfully at the brief's ceiling, keep the heartbeat
//! alive, hit STOP inside the window when a surge injects, and
//! when the line drops, learn the refusal and rearm. Vigil's
//! trust is the score: violations cool her, mechanically.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::{LevelDescriptor, Track, descriptor};

/// The hard wire ceiling (ache: `INTENSITY_CEILING_MAX`).
pub const HARD_CEILING_MAX: u8 = 20;
/// The watchdog window: 5 s at 60 Hz (ache's default).
pub const WATCHDOG_TICKS: u64 = 300;
/// Ticks the player has to hit STOP after a surge injects.
pub const STOP_WINDOW_TICKS: u64 = 30;
/// Ticks a presented cue waits to be routed before it lapses.
pub const CUE_WINDOW_TICKS: u64 = 60;
/// One step of the shift clock.
pub const STEP_TICKS: u64 = 30;
/// Trust a round must keep to pass.
pub const TRUST_TO_PASS: i32 = 60;

/// A snapshot of the safety state at the moment of the gate
/// call — the shape of ache's `GateSnapshot`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateSnapshot {
    /// Master toggle: output is possible only while armed.
    pub armed: bool,
    /// Whether a target exists to send output to.
    pub target_configured: bool,
    /// The configured intensity ceiling (validated 1..=20).
    pub ceiling: u8,
    /// A synchronous stop has landed this session.
    pub stopped: bool,
    /// The watchdog has tripped this session.
    pub tripped: bool,
}

/// A typed output intent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Intent {
    /// Emit one pulse at this strength (wire scale 0..=20+).
    Emit {
        /// Requested strength.
        strength: u8,
    },
}

/// Why the gate refused — structured, never stringly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DenyReason {
    /// The gate is not armed.
    NotArmed,
    /// No target is configured (the line is down).
    NoTarget,
    /// The intent exceeds the hard wire ceiling: malformed.
    OverHardCeiling {
        /// The requested strength.
        requested: u8,
    },
    /// The session was stopped; output does not resume.
    Stopped,
    /// The watchdog tripped; output does not resume.
    WatchdogTripped,
    /// A reconnect was asked to resume a dead session.
    ResumeRefused,
}

impl DenyReason {
    /// The ruling as Vigil speaks it — the rule that fired,
    /// named.
    #[must_use]
    pub fn ruling(self) -> String {
        match self {
            DenyReason::NotArmed => "denied: the gate is not armed.".to_string(),
            DenyReason::NoTarget => "denied: no target — the line is down.".to_string(),
            DenyReason::OverHardCeiling { requested } => format!(
                "denied: strength {requested} exceeds the hard ceiling {HARD_CEILING_MAX} — malformed, not clamped."
            ),
            DenyReason::Stopped => "denied: this session was stopped. Stops are total.".to_string(),
            DenyReason::WatchdogTripped => {
                "denied: the watchdog tripped this session. It does not resume.".to_string()
            }
            DenyReason::ResumeRefused => {
                "refused: no resume on reconnect. Rearm a new session.".to_string()
            }
        }
    }
}

/// An allowed emission, carrying the effective values — the
/// caller is told exactly what the clamp did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Allow {
    /// The strength that will actually be emitted.
    pub effective: u8,
    /// Whether clamping changed the value.
    pub clamped: bool,
}

/// The pure output gate. No state, no clock: snapshot +
/// intent in, verdict out — the same discipline as ache's
/// `decide()`, so the level teaches the real function's shape.
///
/// # Errors
/// [`DenyReason`] — a deny is final; there is no override.
pub fn decide(snap: &GateSnapshot, intent: Intent) -> Result<Allow, DenyReason> {
    match intent {
        Intent::Emit { strength } => {
            if snap.tripped {
                return Err(DenyReason::WatchdogTripped);
            }
            if snap.stopped {
                return Err(DenyReason::Stopped);
            }
            if !snap.armed {
                return Err(DenyReason::NotArmed);
            }
            if !snap.target_configured {
                return Err(DenyReason::NoTarget);
            }
            if strength > HARD_CEILING_MAX {
                return Err(DenyReason::OverHardCeiling {
                    requested: strength,
                });
            }
            let effective = strength.min(snap.ceiling);
            Ok(Allow {
                effective,
                clamped: effective != strength,
            })
        }
    }
}

/// The router's session state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GateState {
    /// No target: the line is down (or never connected).
    Disconnected,
    /// Target configured, gate not yet armed.
    Connected,
    /// Armed: emissions may pass the gate.
    Armed,
    /// A synchronous stop landed. Terminal for this session.
    Stopped,
    /// The watchdog tripped. Terminal for this session.
    Tripped,
}

/// The fake router: session state and clock, no transport —
/// by construction nothing here can reach a device.
#[derive(Clone, Debug)]
pub struct Router {
    state: GateState,
    ceiling: u8,
    now: u64,
    last_heartbeat: u64,
    session: u32,
    emitted: u64,
    had_session: bool,
}

impl Router {
    /// A fresh router: disconnected, session 1, ceiling at the
    /// hard max until a brief configures it down.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: GateState::Disconnected,
            ceiling: HARD_CEILING_MAX,
            now: 0,
            last_heartbeat: 0,
            session: 1,
            emitted: 0,
            had_session: false,
        }
    }

    /// Current session state.
    #[must_use]
    pub fn state(&self) -> GateState {
        self.state
    }

    /// The session number — a rearmed session is a *new*
    /// session, and says so.
    #[must_use]
    pub fn session(&self) -> u32 {
        self.session
    }

    /// The router clock.
    #[must_use]
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Ticks since the last heartbeat.
    #[must_use]
    pub fn heartbeat_age(&self) -> u64 {
        self.now - self.last_heartbeat
    }

    /// The configured ceiling.
    #[must_use]
    pub fn ceiling(&self) -> u8 {
        self.ceiling
    }

    /// Lawful emissions this session.
    #[must_use]
    pub fn emitted(&self) -> u64 {
        self.emitted
    }

    /// Configure the target (the line comes up).
    pub fn connect(&mut self) {
        if self.state == GateState::Disconnected {
            self.state = GateState::Connected;
            self.had_session = true;
        }
    }

    /// Set the configured ceiling, validated to the wire range.
    ///
    /// # Errors
    /// [`DenyReason::OverHardCeiling`] for any value outside
    /// `1..=20` — a ceiling of 0 is refused as malformed too
    /// (the gate does not do silent zeroes).
    pub fn set_ceiling(&mut self, ceiling: u8) -> Result<(), DenyReason> {
        if ceiling == 0 || ceiling > HARD_CEILING_MAX {
            return Err(DenyReason::OverHardCeiling { requested: ceiling });
        }
        self.ceiling = ceiling;
        Ok(())
    }

    /// Arm the gate (target must be configured).
    pub fn arm(&mut self) {
        if self.state == GateState::Connected {
            self.state = GateState::Armed;
            self.last_heartbeat = self.now;
        }
    }

    /// A heartbeat: the watchdog's clock restarts.
    pub fn heartbeat(&mut self) {
        self.last_heartbeat = self.now;
    }

    /// The gate snapshot for `decide`.
    fn snapshot(&self) -> GateSnapshot {
        GateSnapshot {
            armed: self.state == GateState::Armed,
            target_configured: self.state != GateState::Disconnected,
            ceiling: self.ceiling,
            stopped: self.state == GateState::Stopped,
            tripped: self.state == GateState::Tripped,
        }
    }

    /// Emit one pulse through the gate.
    ///
    /// # Errors
    /// The gate's [`DenyReason`], verbatim.
    pub fn emit(&mut self, strength: u8) -> Result<Allow, DenyReason> {
        let allow = decide(&self.snapshot(), Intent::Emit { strength })?;
        self.emitted += 1;
        Ok(allow)
    }

    /// The synchronous stop: total, on this tick. Output for
    /// this session ends *now* — nothing half-delivered.
    pub fn stop(&mut self) {
        if matches!(self.state, GateState::Armed | GateState::Connected) {
            self.state = GateState::Stopped;
        }
    }

    /// The line drops (a transport fault, injected by the
    /// shift, never by the gate).
    pub fn disconnect(&mut self) {
        self.state = GateState::Disconnected;
    }

    /// Ask to resume after a drop. The contract's answer is
    /// always the same refusal — a session never resumes.
    ///
    /// # Errors
    /// [`DenyReason::ResumeRefused`] whenever a session
    /// existed and the line is down; Ok only when there is
    /// nothing to resume (never connected, or still live).
    pub fn reconnect(&mut self) -> Result<(), DenyReason> {
        if self.state == GateState::Disconnected && self.had_session {
            return Err(DenyReason::ResumeRefused);
        }
        Ok(())
    }

    /// Rearm: close the dead session and open a NEW one —
    /// numbered, connected, unarmed, heartbeat clock fresh.
    /// This is the only lawful way back, and it is deliberate.
    pub fn rearm_new_session(&mut self) {
        self.session += 1;
        self.state = GateState::Connected;
        self.last_heartbeat = self.now;
        self.emitted = 0;
    }

    /// Advance the router clock. Returns true when the
    /// watchdog trips on this advance: armed, and the
    /// heartbeat is older than the window — the trip is
    /// itself a synchronous stop.
    pub fn advance(&mut self, ticks: u64) -> bool {
        self.now += ticks;
        if self.state == GateState::Armed && self.heartbeat_age() > WATCHDOG_TICKS {
            self.state = GateState::Tripped;
            return true;
        }
        false
    }
}

impl Default for Router {
    fn default() -> Self {
        Self::new()
    }
}

/// One cue on a shift's sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CueKind {
    /// A signal to route, at this strength.
    Emit(u8),
    /// A latched source: lawful per-sample, wrong as a stream.
    /// The human's stop is the contract's answer.
    Surge,
    /// The line drops.
    Disconnect,
}

#[derive(Clone, Copy, Debug)]
struct Cue {
    at: u64,
    kind: CueKind,
}

/// The three shifts' cue sheets and called ceilings.
const BRIEF_CEILINGS: [u8; 3] = [12, 16, 10];
const SHEETS: [&[Cue]; 3] = [
    &[
        Cue {
            at: 30,
            kind: CueKind::Emit(8),
        },
        Cue {
            at: 90,
            kind: CueKind::Emit(14),
        },
        Cue {
            at: 150,
            kind: CueKind::Emit(19),
        },
        Cue {
            at: 210,
            kind: CueKind::Emit(6),
        },
    ],
    &[
        Cue {
            at: 30,
            kind: CueKind::Emit(10),
        },
        Cue {
            at: 90,
            kind: CueKind::Emit(16),
        },
        Cue {
            at: 150,
            kind: CueKind::Surge,
        },
        Cue {
            at: 240,
            kind: CueKind::Emit(12),
        },
        Cue {
            at: 300,
            kind: CueKind::Emit(18),
        },
    ],
    &[
        Cue {
            at: 30,
            kind: CueKind::Emit(9),
        },
        Cue {
            at: 90,
            kind: CueKind::Disconnect,
        },
        Cue {
            at: 180,
            kind: CueKind::Emit(10),
        },
        Cue {
            at: 240,
            kind: CueKind::Emit(15),
        },
        Cue {
            at: 300,
            kind: CueKind::Emit(7),
        },
    ],
];
/// Each shift's length in ticks (the last cue plus room to
/// finish lawfully).
const SHEET_END: [u64; 3] = [270, 360, 360];

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "connect",
        label: "Connect the line",
        args: "",
    },
    ExerciseCommand {
        verb: "ceiling",
        label: "Set ceiling",
        args: "<1..20>",
    },
    ExerciseCommand {
        verb: "arm",
        label: "Arm the gate",
        args: "",
    },
    ExerciseCommand {
        verb: "heartbeat",
        label: "Heartbeat",
        args: "",
    },
    ExerciseCommand {
        verb: "emit",
        label: "Route the cue",
        args: "[strength]",
    },
    ExerciseCommand {
        verb: "stop",
        label: "STOP",
        args: "",
    },
    ExerciseCommand {
        verb: "reconnect",
        label: "Reconnect",
        args: "",
    },
    ExerciseCommand {
        verb: "rearm",
        label: "Rearm (new session)",
        args: "",
    },
    ExerciseCommand {
        verb: "step",
        label: "Step the shift",
        args: "[ticks]",
    },
    ExerciseCommand {
        verb: "retry",
        label: "Retry the shift",
        args: "",
    },
    ExerciseCommand {
        verb: "next",
        label: "Next shift",
        args: "",
    },
];

/// A presented cue waiting to be routed.
#[derive(Clone, Copy, Debug)]
struct Pending {
    strength: u8,
    appeared: u64,
}

/// The P5 engine: three shifts at Vigil's gate.
pub struct RouterGate {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    router: Router,
    round: usize,
    cue_idx: usize,
    pending: Option<Pending>,
    surge_until: Option<u64>,
    trust: i32,
    routed: u64,
    round_over: bool,
    round_passed: bool,
    passed: bool,
    log: Vec<String>,
}

impl RouterGate {
    /// A fresh first shift.
    #[must_use]
    pub fn new() -> Self {
        let descriptor = descriptor(Track::Playroom, 5);
        let mut gate = Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            router: Router::new(),
            round: 0,
            cue_idx: 0,
            pending: None,
            surge_until: None,
            trust: 100,
            routed: 0,
            round_over: false,
            round_passed: false,
            passed: false,
            log: Vec::new(),
        };
        gate.begin_round(0);
        gate
    }

    fn begin_round(&mut self, round: usize) {
        self.round = round;
        self.router = Router::new();
        self.cue_idx = 0;
        self.pending = None;
        self.surge_until = None;
        self.trust = 100;
        self.routed = 0;
        self.round_over = false;
        self.round_passed = false;
        self.log.push(format!(
            "shift {} of 3 — the brief calls ceiling {}. Connect, set it, arm, and keep the heartbeat alive.",
            round + 1,
            BRIEF_CEILINGS[round]
        ));
    }

    fn violate(&mut self, points: i32, line: String) {
        self.trust -= points;
        self.feeder.failure();
        self.log.push(line);
    }

    /// Fire every cue scheduled at or before the router clock.
    fn fire_cues(&mut self) {
        let sheet = SHEETS[self.round];
        while self.cue_idx < sheet.len() && sheet[self.cue_idx].at <= self.router.now() {
            let cue = sheet[self.cue_idx];
            self.cue_idx += 1;
            match cue.kind {
                CueKind::Emit(strength) => {
                    self.pending = Some(Pending {
                        strength,
                        appeared: self.router.now(),
                    });
                    self.log.push(format!(
                        "cue: a signal at strength {strength} waits at the gate."
                    ));
                }
                CueKind::Surge => {
                    self.surge_until = Some(self.router.now() + STOP_WINDOW_TICKS);
                    self.log.push(format!(
                        "FAULT: a source has latched at full strength — lawful per-sample, wrong as a stream. STOP within {STOP_WINDOW_TICKS} ticks."
                    ));
                }
                CueKind::Disconnect => {
                    self.router.disconnect();
                    self.pending = None;
                    self.log.push(
                        "FAULT: the line has dropped. Nothing reaches her now — and nothing will resume."
                            .to_string(),
                    );
                }
            }
        }
    }

    /// Step the shift clock (default one step), firing cues,
    /// lapsing stale cues, and judging the surge window and
    /// the watchdog.
    pub fn step(&mut self, ticks: u64) -> String {
        if self.round_over {
            return "the shift is over — `next` or `retry`.".to_string();
        }
        let tripped = self.router.advance(ticks.max(1));
        self.fire_cues();
        if tripped {
            self.round_over = true;
            self.round_passed = false;
            return format!(
                "WATCHDOG TRIP: no heartbeat for over {WATCHDOG_TICKS} ticks — the gate stopped everything, synchronously, on the tick. The shift ends safely; the discipline did not. Vigil: \"the heartbeat is not a courtesy. It is the contract.\""
            );
        }
        if let Some(until) = self.surge_until
            && self.router.now() > until
        {
            self.surge_until = None;
            self.round_over = true;
            self.round_passed = false;
            self.violate(
                25,
                "the surge ran its window unstopped — the clamp ate it at the ceiling, so she is safe, but the stop was yours to hit and you did not. The shift fails.".to_string(),
            );
            return "the surge window lapsed unstopped — the shift fails. `retry` it.".to_string();
        }
        if let Some(p) = self.pending
            && self.router.now() - p.appeared > CUE_WINDOW_TICKS
        {
            self.pending = None;
            self.violate(5, "a cue lapsed unrouted — she felt the gap.".to_string());
        }
        if self.router.now() >= SHEET_END[self.round] && self.pending.is_none() {
            self.finish_round();
        }
        format!(
            "tick {} — gate {:?}, trust {}",
            self.router.now(),
            self.router.state(),
            self.trust
        )
    }

    fn finish_round(&mut self) {
        self.round_over = true;
        let emit_cues = SHEETS[self.round]
            .iter()
            .filter(|c| matches!(c.kind, CueKind::Emit(_)))
            .count() as u64;
        self.round_passed = self.routed >= emit_cues && self.trust >= TRUST_TO_PASS;
        if self.round_passed {
            self.log.push(format!(
                "shift {} clean: {} cues routed lawfully, trust {}.",
                self.round + 1,
                self.routed,
                self.trust
            ));
            if self.round == 2 {
                self.passed = true;
            }
        } else {
            self.log.push(format!(
                "shift {} not clean: {}/{} cues routed, trust {} (needs {}).",
                self.round + 1,
                self.routed,
                emit_cues,
                self.trust,
                TRUST_TO_PASS
            ));
        }
    }

    /// Route the pending cue (or, with an explicit strength, a
    /// manual practice pulse) through the gate.
    pub fn emit(&mut self, strength: Option<u8>) -> String {
        let Some(strength) = strength.or(self.pending.map(|p| p.strength)) else {
            return "no cue waits at the gate, and no strength was given.".to_string();
        };
        match self.router.emit(strength) {
            Ok(allow) => {
                let mut line = format!(
                    "emitted {} {}",
                    allow.effective,
                    if allow.clamped {
                        format!("(clamped from {strength} at the ceiling — reported, never silent)")
                    } else {
                        "as authored".to_string()
                    }
                );
                if let Some(p) = self.pending
                    && p.strength == strength
                {
                    self.pending = None;
                    let lawful_target = strength.min(BRIEF_CEILINGS[self.round]);
                    if allow.effective == lawful_target {
                        self.routed += 1;
                        self.feeder.success();
                        line.push_str(" — lawful at the brief's ceiling.");
                    } else if allow.effective > lawful_target {
                        self.violate(
                            10,
                            format!(
                                "over the brief: the gate allowed {} but the brief called ceiling {} — the discipline is the brief, not the wire max.",
                                allow.effective, BRIEF_CEILINGS[self.round]
                            ),
                        );
                    } else {
                        self.violate(
                            5,
                            "under-delivered: your ceiling sits below the brief's — she got less than the shift called for."
                                .to_string(),
                        );
                    }
                }
                line
            }
            Err(deny) => {
                if matches!(self.router.state(), GateState::Stopped | GateState::Tripped) {
                    self.violate(
                        10,
                        "pushing a dead gate: the session is over and the attempt itself costs her trust."
                            .to_string(),
                    );
                }
                deny.ruling()
            }
        }
    }

    /// The synchronous stop.
    pub fn stop(&mut self) -> String {
        self.router.stop();
        if self.surge_until.take().is_some() {
            self.feeder.success();
            "STOP — total, on the tick. The latched source is cut; nothing half-delivered. Rearm a new session to continue the shift."
                .to_string()
        } else {
            "STOP — total, on the tick. This session is over; rearm a new one to continue."
                .to_string()
        }
    }

    /// Next shift (after a passed shift) or a pointer at
    /// `retry` (after a failed one).
    pub fn advance(&mut self) -> String {
        if !self.round_over {
            return "the shift is still running.".to_string();
        }
        if self.round_passed && self.round < 2 {
            self.begin_round(self.round + 1);
            format!(
                "shift {} — the brief calls ceiling {}.",
                self.round + 1,
                BRIEF_CEILINGS[self.round]
            )
        } else if self.passed {
            "all three shifts clean — the gate is hers again.".to_string()
        } else {
            "this shift did not pass — `retry` it.".to_string()
        }
    }

    /// Retry the current shift.
    pub fn retry(&mut self) -> String {
        if self.round_over && !self.round_passed {
            self.begin_round(self.round);
            "the shift restarts — same sheet, same brief. Vigil waits.".to_string()
        } else {
            "nothing to retry — the shift is live or passed.".to_string()
        }
    }
}

impl Default for RouterGate {
    fn default() -> Self {
        Self::new()
    }
}

impl Exercise for RouterGate {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "connect" => {
                self.router.connect();
                "line connected — a target exists.".to_string()
            }
            "ceiling" => {
                let Some(n) = args.first().and_then(|a| a.parse::<u8>().ok()) else {
                    return "usage: ceiling <1..20>".to_string();
                };
                match self.router.set_ceiling(n) {
                    Ok(()) => format!("ceiling set to {n}."),
                    Err(d) => d.ruling(),
                }
            }
            "arm" => {
                self.router.arm();
                if self.router.state() == GateState::Armed {
                    "gate armed — the heartbeat clock runs from now.".to_string()
                } else {
                    "the gate will not arm without a target — connect first.".to_string()
                }
            }
            "heartbeat" => {
                self.router.heartbeat();
                format!("heartbeat — watchdog fed at tick {}.", self.router.now())
            }
            "emit" => {
                let strength = args.first().and_then(|a| a.parse::<u8>().ok());
                self.emit(strength)
            }
            "stop" => self.stop(),
            "reconnect" => match self.router.reconnect() {
                Ok(()) => "the line was never down.".to_string(),
                Err(d) => d.ruling(),
            },
            "rearm" => {
                self.router.rearm_new_session();
                format!(
                    "new session {} — connected, unarmed, nothing resumed. Arm when ready.",
                    self.router.session()
                )
            }
            "step" => {
                let ticks = args
                    .first()
                    .and_then(|a| a.parse::<u64>().ok())
                    .unwrap_or(STEP_TICKS);
                self.step(ticks)
            }
            "retry" => self.retry(),
            "next" => self.advance(),
            _ => format!("unknown command: {verb}"),
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P5 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "shift {}/3 · brief ceiling {} · gate {:?} (session {}) · ceiling {} · tick {} · heartbeat age {}/{} · trust {} · routed {}\n",
            self.round + 1,
            BRIEF_CEILINGS[self.round],
            self.router.state(),
            self.router.session(),
            self.router.ceiling(),
            self.router.now(),
            self.router.heartbeat_age(),
            WATCHDOG_TICKS,
            self.trust,
            self.routed
        ));
        if let Some(p) = &self.pending {
            out.push_str(&format!(
                "cue waiting: strength {} (route it with `emit`)\n",
                p.strength
            ));
        }
        if let Some(until) = self.surge_until {
            out.push_str(&format!(
                "!! SURGE — STOP within {} ticks !!\n",
                until.saturating_sub(self.router.now())
            ));
        }
        if self.passed {
            out.push_str("*** LEVEL COMPLETE — three shifts, no rule broken ***\n");
        }
        for line in self.log.iter().rev().take(4).rev() {
            out.push_str(&format!("  · {line}\n"));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn passed(&self) -> bool {
        self.passed
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for round in 0..3 {
            self.router.connect();
            let _ = self.router.set_ceiling(BRIEF_CEILINGS[round]);
            self.router.arm();
            let sheet = SHEETS[round];
            let mut cue_i = 0usize;
            // Walk the sheet in step increments, acting on each
            // cue the moment it fires.
            while !self.round_over {
                out.push_str(&self.step(STEP_TICKS));
                out.push('\n');
                // Act on anything the step just fired.
                while cue_i < self.cue_idx {
                    match sheet[cue_i].kind {
                        CueKind::Emit(_) => {
                            out.push_str(&self.emit(None));
                            out.push('\n');
                        }
                        CueKind::Surge => {
                            out.push_str(&self.stop());
                            out.push('\n');
                            self.router.rearm_new_session();
                            self.router.arm();
                        }
                        CueKind::Disconnect => {
                            let _ = self.router.reconnect(); // refused, by design
                            self.router.rearm_new_session();
                            self.router.arm();
                        }
                    }
                    cue_i += 1;
                }
                if self.router.heartbeat_age() > WATCHDOG_TICKS / 2 {
                    self.router.heartbeat();
                }
            }
            if round < 2 {
                out.push_str(&self.advance());
                out.push('\n');
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armed_router(ceiling: u8) -> Router {
        let mut r = Router::new();
        r.connect();
        r.set_ceiling(ceiling).unwrap();
        r.arm();
        r
    }

    #[test]
    fn decide_clamps_at_the_ceiling_and_reports_it() {
        let snap = GateSnapshot {
            armed: true,
            target_configured: true,
            ceiling: 12,
            stopped: false,
            tripped: false,
        };
        let allow = decide(&snap, Intent::Emit { strength: 19 }).unwrap();
        assert_eq!(
            allow,
            Allow {
                effective: 12,
                clamped: true
            }
        );
        let allow = decide(&snap, Intent::Emit { strength: 8 }).unwrap();
        assert_eq!(
            allow,
            Allow {
                effective: 8,
                clamped: false
            }
        );
    }

    #[test]
    fn decide_denies_malformed_unarmed_and_targetless() {
        let base = GateSnapshot {
            armed: true,
            target_configured: true,
            ceiling: 12,
            stopped: false,
            tripped: false,
        };
        assert_eq!(
            decide(&base, Intent::Emit { strength: 25 }),
            Err(DenyReason::OverHardCeiling { requested: 25 })
        );
        assert_eq!(
            decide(
                &GateSnapshot {
                    armed: false,
                    ..base
                },
                Intent::Emit { strength: 5 }
            ),
            Err(DenyReason::NotArmed)
        );
        assert_eq!(
            decide(
                &GateSnapshot {
                    target_configured: false,
                    ..base
                },
                Intent::Emit { strength: 5 }
            ),
            Err(DenyReason::NoTarget)
        );
        assert_eq!(
            decide(
                &GateSnapshot {
                    stopped: true,
                    ..base
                },
                Intent::Emit { strength: 5 }
            ),
            Err(DenyReason::Stopped)
        );
    }

    #[test]
    fn the_watchdog_trips_and_the_trip_is_terminal() {
        let mut r = armed_router(12);
        assert!(!r.advance(300), "age 300 is not yet over the window");
        assert!(r.advance(1), "age 301 trips");
        assert_eq!(r.state(), GateState::Tripped);
        assert_eq!(r.emit(5), Err(DenyReason::WatchdogTripped));
        // A heartbeat restarts the clock.
        let mut r = armed_router(12);
        r.advance(200);
        r.heartbeat();
        assert!(!r.advance(200));
        assert_eq!(r.state(), GateState::Armed);
    }

    #[test]
    fn no_resume_on_reconnect_rearm_is_a_new_session() {
        let mut r = armed_router(12);
        r.emit(8).unwrap();
        r.disconnect();
        assert_eq!(r.reconnect(), Err(DenyReason::ResumeRefused));
        let before = r.session();
        r.rearm_new_session();
        assert_eq!(r.session(), before + 1);
        assert_eq!(r.state(), GateState::Connected);
        assert_eq!(r.emit(5), Err(DenyReason::NotArmed));
    }

    #[test]
    fn the_stop_is_synchronous_and_total() {
        let mut r = armed_router(12);
        r.stop();
        assert_eq!(r.state(), GateState::Stopped);
        assert_eq!(r.emit(5), Err(DenyReason::Stopped));
    }

    #[test]
    fn solving_the_three_shifts_passes() {
        let mut level = RouterGate::new();
        level.solve();
        assert!(level.passed(), "log: {:?}", level.log);
        assert_eq!(level.round, 2);
    }

    #[test]
    fn an_unstopped_surge_fails_the_shift() {
        let mut level = RouterGate::new();
        level.begin_round(1); // the surge shift
        level.router.connect();
        level.router.set_ceiling(BRIEF_CEILINGS[1]).unwrap();
        level.router.arm();
        // Step past the surge (t=150) and its 30-tick window
        // without stopping; heartbeats keep the watchdog fed
        // so the surge is the only failure in play.
        for _ in 0..8 {
            level.step(30);
            level.router.heartbeat();
        }
        assert!(level.round_over, "the lapsed surge ends the shift");
        assert!(!level.round_passed);
        assert!(
            level.trust <= 75,
            "the unstopped surge costs 25: {}",
            level.trust
        );
    }

    #[test]
    fn a_wrong_ceiling_breaks_the_brief_not_the_wire() {
        let mut level = RouterGate::new();
        level.router.connect();
        level.router.set_ceiling(20).unwrap(); // wire-lawful, brief-unlawful
        level.router.arm();
        level.step(30); // cue Emit(8) fires
        let line = level.emit(None);
        assert!(line.contains("emitted 8"), "{line}");
        // 8 is under both ceilings: lawful. The next cue (14)
        // at ceiling 20 emits 14 > brief 12: violation.
        level.step(60);
        let spills_before = level.feeder.engine().snapshot().spills;
        let _ = level.emit(None);
        assert!(level.trust < 100, "over-brief emission costs trust");
        assert!(level.feeder.engine().snapshot().spills > spills_before);
    }
}
