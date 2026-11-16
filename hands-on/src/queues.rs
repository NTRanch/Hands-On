//! S5 — Bounded Queues: the haptics router, configured.
//!
//! The Study's fifth lesson (Rust Book ch. 10, 16, 19; CAST
//! host Mina, queue mistress of the router annex). The
//! exercise configures the haptics router the way P5's gate
//! demands and the Study's framing insists: **every bound
//! named before anything runs.** Three queues — input, gate,
//! emit — each take a bound, and the configuration is lawful
//! only when every bound covers its queue's burst (a bound
//! under the burst is an overflow scheduled in advance),
//! every bound is inside its cap, and the bounds do not grow
//! along the chain (emit ≤ gate ≤ input: a downstream queue
//! larger than its feeder is capacity that can only fill
//! with what cannot drain).
//!
//! Then the stream runs — 100 events with the bursts riding
//! it — and mid-stream the player rehearses the synchronous
//! stop: at the rehearsed event the stop lands *now*, the
//! emitted count freezes, and the queues report their
//! bounded state. The stop is total and the stream does not
//! resume; a second stream is a new session. Mina receives
//! only what the router lawfully emits — the fake readout is
//! her state, clamped, exactly as in P5.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// The queues, in chain order.
pub const QUEUES: [&str; 3] = ["input", "gate", "emit"];
/// Each queue's burst: the most it must hold at once.
pub const BURSTS: [usize; 3] = [48, 24, 12];
/// Each queue's cap: the largest lawful bound.
pub const CAPS: [usize; 3] = [128, 64, 32];
/// Events in the rehearsed stream.
pub const STREAM_EVENTS: usize = 100;
/// The event at which the stop is rehearsed.
pub const STOP_AT: usize = 50;

/// Why a configuration is unlawful — named, one per rule.
#[must_use]
pub fn config_breaches(bounds: &[Option<usize>; 3]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, q) in QUEUES.iter().enumerate() {
        match bounds[i] {
            None => out.push(format!(
                "{q}: bound unnamed — bounded work is negotiated in advance"
            )),
            Some(b) if b < BURSTS[i] => out.push(format!(
                "{q}: bound {b} under its burst {} — an overflow scheduled in advance",
                BURSTS[i]
            )),
            Some(b) if b > CAPS[i] => out.push(format!(
                "{q}: bound {b} over its cap {} — capacity without a contract",
                CAPS[i]
            )),
            _ => {}
        }
    }
    if let [Some(a), Some(b), Some(c)] = bounds
        && !(c <= b && b <= a)
    {
        out.push(
            "the bounds grow along the chain — emit ≤ gate ≤ input, or the downstream \
             fills with what cannot drain"
                .to_string(),
        );
    }
    out
}

/// S5 as an [`Exercise`]: name the bounds, run the stream,
/// rehearse the stop.
pub struct BoundedQueues {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    bounds: [Option<usize>; 3],
    /// Events emitted in the current stream (frozen at stop).
    emitted: usize,
    /// The synchronous stop has been rehearsed.
    stopped: bool,
    /// A stream has run under a lawful configuration.
    streamed: bool,
}

impl BoundedQueues {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 5);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            bounds: [None; 3],
            emitted: 0,
            stopped: false,
            streamed: false,
        }
    }

    fn bound(&mut self, args: &[&str]) -> String {
        let (Some(q), Some(n)) = (
            args.first().copied(),
            args.get(1).and_then(|a| a.parse::<usize>().ok()),
        ) else {
            return "usage: bound <input|gate|emit> <n>".to_string();
        };
        let Some(idx) = QUEUES.iter().position(|x| *x == q) else {
            return format!("no queue '{q}' in the chain (input, gate, emit).");
        };
        self.bounds[idx] = Some(n);
        self.streamed = false;
        format!("{q} bound: {n} (burst {}, cap {})", BURSTS[idx], CAPS[idx])
    }

    fn stream(&mut self) -> String {
        let breaches = config_breaches(&self.bounds);
        if !breaches.is_empty() {
            self.feeder.failure();
            return format!(
                "THE STREAM DOES NOT RUN — the configuration is unlawful: {}",
                breaches.join("; ")
            );
        }
        self.emitted = STREAM_EVENTS;
        self.streamed = true;
        format!(
            "stream: {STREAM_EVENTS} events through input → gate → emit; peaks ride \
             at the bursts (48/24/12) and every queue holds inside its named bound. \
             Mina's readout climbs, clamped and lawful."
        )
    }

    fn stop(&mut self) -> String {
        if !self.streamed || self.stopped {
            return "the stop rehearses mid-stream: run the stream first.".to_string();
        }
        self.stopped = true;
        self.emitted = STOP_AT;
        self.feeder.success();
        self.feeder.success();
        format!(
            "STOP at event {STOP_AT}: synchronous and total — emitted freezes at \
             {STOP_AT}, the queues report their bounded state (input 0 / gate 0 / \
             emit 0 held), and the stream does not resume. A new stream is a new \
             session."
        )
    }
}

impl Default for BoundedQueues {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "bound",
        label: "Name a bound",
        args: "<queue> <n>",
    },
    ExerciseCommand {
        verb: "stream",
        label: "Run the stream",
        args: "",
    },
    ExerciseCommand {
        verb: "stop",
        label: "Rehearse the stop",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for BoundedQueues {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S5 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        for (i, q) in QUEUES.iter().enumerate() {
            out.push_str(&format!(
                "  queue {q:<6} bound {} · burst {} · cap {}\n",
                self.bounds[i].map_or("unnamed".to_string(), |b| b.to_string()),
                BURSTS[i],
                CAPS[i]
            ));
        }
        out.push_str(&format!(
            "stream: {} events · emitted {} · stopped {}\n",
            STREAM_EVENTS, self.emitted, self.stopped
        ));
        let breaches = config_breaches(&self.bounds);
        if breaches.is_empty() {
            out.push_str("configuration: lawful ✓\n");
        } else {
            out.push_str(&format!(
                "configuration breaches: {}\n",
                breaches.join("; ")
            ));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "bound" => self.bound(args),
            "stream" => self.stream(),
            "stop" => self.stop(),
            "reset" => {
                *self = Self::new();
                "the annex resets: bounds unnamed, stream unrun.".to_string()
            }
            _ => format!("unknown verb '{verb}' — bound, stream, stop, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.streamed && self.stopped
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (q, n) in [("input", "64"), ("gate", "32"), ("emit", "16")] {
            out.push_str(&self.bound(&[q, n]));
            out.push('\n');
        }
        out.push_str(&self.stream());
        out.push('\n');
        out.push_str(&self.stop());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lawful_configuration_has_no_breaches() {
        assert!(config_breaches(&[Some(64), Some(32), Some(16)]).is_empty());
        assert!(config_breaches(&[Some(128), Some(64), Some(32)]).is_empty());
        assert!(config_breaches(&[Some(48), Some(24), Some(12)]).is_empty());
    }

    #[test]
    fn every_rule_names_its_breach() {
        assert_eq!(
            config_breaches(&[None, None, None]).len(),
            3,
            "unnamed bounds"
        );
        let under = config_breaches(&[Some(10), Some(32), Some(16)]);
        assert!(
            under.iter().any(|b| b.contains("under its burst")),
            "{under:?}"
        );
        let over = config_breaches(&[Some(64), Some(32), Some(99)]);
        assert!(over.iter().any(|b| b.contains("over its cap")), "{over:?}");
        let growing = config_breaches(&[Some(48), Some(24), Some(30)]);
        assert!(
            growing.iter().any(|b| b.contains("grow along the chain")),
            "{growing:?}"
        );
    }

    #[test]
    fn solve_configures_streams_and_stops() {
        let mut ex = BoundedQueues::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.emitted, STOP_AT, "the stop froze the count");
    }

    #[test]
    fn an_unlawful_configuration_never_streams() {
        let mut ex = BoundedQueues::new();
        let _ = ex.bound(&["input", "64"]);
        let out = ex.stream();
        assert!(out.contains("DOES NOT RUN"), "{out}");
        assert!(!ex.passed());
    }
}
