//! S4 — Hold the Frame: renderer resource ownership.
//!
//! The Study's fourth lesson (Rust Book ch. 15, 16, and the
//! 2024 unsafe-extern material; CAST host Yara, the
//! frame-keeper). The exercise owns a GPU-ish resource
//! lifecycle **on paper**: five resources with a dependency
//! order — Device → Queue → Texture → Pipeline → Frame —
//! acquired in that order and dropped in exactly the reverse
//! order. A resource dropped while a dependent still lives
//! leaves an orphaned handle, and Yara's frame visibly
//! flickers: the fault is named, the attempt resets.
//!
//! And the lesson's one unsafe block: binding the raw frame
//! handle for presentation. It is lawful only **fenced** —
//! the fence (the frame is acquired, every resource alive,
//! the bind used exactly once) is placed first, the bind
//! inside it, the present after. Unsafe outside the fence is
//! refused by name; the block is bounded (one handle, one
//! present) and justified (the presentation API is a raw
//! handle by design). That is the whole doctrine: named,
//! bounded, justified — or absent. (The crate forbids real
//! unsafe code; the block here is modelled as data — the
//! *discipline* is the lesson, and it is taught honestly as
//! such.)

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// The resources, in acquisition order. Drops must be the
/// exact reverse.
pub const RESOURCES: [&str; 5] = ["device", "queue", "texture", "pipeline", "frame"];

/// S4 as an [`Exercise`]: acquire in order, fence, bind,
/// present, drop in reverse.
pub struct HoldTheFrame {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// Acquired resources, in acquisition order.
    held: Vec<&'static str>,
    /// The fence is placed (the bind may happen).
    fenced: bool,
    /// The raw bind has been used (exactly once is lawful).
    bound: bool,
    /// The frame has been presented.
    presented: bool,
    /// Orphan faults staged so far.
    faults: u32,
    /// The frame was held to the end: presented, then every
    /// resource dropped in reverse order.
    completed: bool,
    /// The passing run already fed its successes.
    fed_pass: bool,
}

impl HoldTheFrame {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 4);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            held: Vec::new(),
            fenced: false,
            bound: false,
            presented: false,
            faults: 0,
            completed: false,
            fed_pass: false,
        }
    }

    fn fault(&mut self, why: &str) -> String {
        self.faults += 1;
        self.held.clear();
        self.fenced = false;
        self.bound = false;
        self.presented = false;
        self.feeder.failure();
        format!(
            "FAULT: {why} Yara's frame flickers — an orphaned handle — and the \
             attempt resets. Nothing crashed; the lifecycle simply was not held."
        )
    }

    fn acquire(&mut self, args: &[&str]) -> String {
        let Some(name) = args.first().copied() else {
            return "usage: acquire <device|queue|texture|pipeline|frame>".to_string();
        };
        let Some(idx) = RESOURCES.iter().position(|r| *r == name) else {
            return format!("no resource '{name}' in the frame's set.");
        };
        if self.held.len() != idx {
            let next = RESOURCES[self.held.len()];
            return format!(
                "acquisition is ordered: {next} comes next ({} depends on what \
                 precedes it).",
                RESOURCES[idx]
            );
        }
        self.held.push(RESOURCES[idx]);
        self.feeder.success();
        format!(
            "acquired {} — held: {}",
            RESOURCES[idx],
            self.held.join(" → ")
        )
    }

    fn drop_resource(&mut self, args: &[&str]) -> String {
        let Some(name) = args.first().copied() else {
            return "usage: drop <resource>".to_string();
        };
        let Some(&top) = self.held.last() else {
            return "nothing is held — nothing to drop.".to_string();
        };
        if name != top {
            return self.fault(&format!(
                "dropped {name} while {top} still lives on it — {top} is orphaned."
            ));
        }
        self.held.pop();
        if top == "frame" {
            self.fenced = false;
            self.bound = false;
        }
        if self.held.is_empty() && self.presented {
            self.completed = true;
            if !self.fed_pass {
                self.fed_pass = true;
                self.feeder.success();
                self.feeder.success();
            }
            return "dropped frame's last owner: the table is empty, the frame was \
                    presented, every handle had an owner to the end. Yara sets the \
                    frame down, whole."
                .to_string();
        }
        format!(
            "dropped {top} — held: {}",
            if self.held.is_empty() {
                "nothing".to_string()
            } else {
                self.held.join(" → ")
            }
        )
    }

    fn fence(&mut self) -> String {
        if self.held.len() != RESOURCES.len() {
            return "the fence guards a complete frame: acquire every resource first.".to_string();
        }
        self.fenced = true;
        "fence placed: every resource alive, one handle, one present — the bounds \
         the unsafe block must live inside."
            .to_string()
    }

    fn bind(&mut self) -> String {
        if !self.fenced {
            return "REFUSED: the raw bind outside its fence is exactly the unsafe \
                    this lesson exists to prevent. Place the fence: fence."
                .to_string();
        }
        if self.bound {
            return "REFUSED: the bind is bounded to one use — a second bind is a \
                    second handle to the same frame."
                .to_string();
        }
        self.bound = true;
        self.feeder.success();
        "bound: the one unsafe block, inside its fence — the raw frame handle, \
         named, bounded, justified (the presentation API is a raw handle by \
         design)."
            .to_string()
    }

    fn present(&mut self) -> String {
        if !self.bound {
            return "nothing is bound — presentation presents the bound handle.".to_string();
        }
        self.presented = true;
        self.feeder.success();
        "presented: the frame reaches the glass with every resource owned.".to_string()
    }
}

impl Default for HoldTheFrame {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "acquire",
        label: "Acquire",
        args: "<resource>",
    },
    ExerciseCommand {
        verb: "fence",
        label: "Place the fence",
        args: "",
    },
    ExerciseCommand {
        verb: "bind",
        label: "Bind (the unsafe block)",
        args: "",
    },
    ExerciseCommand {
        verb: "present",
        label: "Present",
        args: "",
    },
    ExerciseCommand {
        verb: "drop",
        label: "Drop",
        args: "<resource>",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for HoldTheFrame {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S4 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "resources: {} · held: {} · fenced {} · bound {} · presented {} · faults {}\n",
            RESOURCES.join(" → "),
            if self.held.is_empty() {
                "nothing".to_string()
            } else {
                self.held.join(" → ")
            },
            self.fenced,
            self.bound,
            self.presented,
            self.faults
        ));
        out.push_str(
            "acquire in order; fence the one unsafe bind; present; drop in exact \
             reverse.\n",
        );
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "acquire" => self.acquire(args),
            "fence" => self.fence(),
            "bind" => self.bind(),
            "present" => self.present(),
            "drop" => self.drop_resource(args),
            "reset" => {
                *self = Self::new();
                "the table resets: no resources held.".to_string()
            }
            _ => format!("unknown verb '{verb}' — acquire, fence, bind, present, drop, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.completed
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for r in RESOURCES {
            out.push_str(&self.acquire(&[r]));
            out.push('\n');
        }
        out.push_str(&self.fence());
        out.push('\n');
        out.push_str(&self.bind());
        out.push('\n');
        out.push_str(&self.present());
        out.push('\n');
        for r in RESOURCES.iter().rev() {
            out.push_str(&self.drop_resource(&[r]));
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_holds_the_frame_to_the_end() {
        let mut ex = HoldTheFrame::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.faults, 0);
    }

    #[test]
    fn an_out_of_order_drop_orphans_and_resets() {
        let mut ex = HoldTheFrame::new();
        let _ = ex.acquire(&["device"]);
        let _ = ex.acquire(&["queue"]);
        let out = ex.drop_resource(&["device"]); // queue still lives on it
        assert!(out.contains("orphaned"), "{out}");
        assert!(ex.held.is_empty(), "the attempt reset");
        assert_eq!(ex.faults, 1);
    }

    #[test]
    fn the_bind_outside_the_fence_is_refused() {
        let mut ex = HoldTheFrame::new();
        for r in RESOURCES {
            let _ = ex.acquire(&[r]);
        }
        let out = ex.bind();
        assert!(out.contains("REFUSED"), "{out}");
        let _ = ex.fence();
        let out = ex.bind();
        assert!(out.contains("bound:"), "{out}");
        let out = ex.bind();
        assert!(out.contains("second bind"), "{out}");
    }

    #[test]
    fn dropping_everything_unpresented_does_not_complete() {
        let mut ex = HoldTheFrame::new();
        for r in RESOURCES {
            let _ = ex.acquire(&[r]);
        }
        for r in RESOURCES.iter().rev() {
            let _ = ex.drop_resource(&[r]);
        }
        assert!(!ex.passed(), "an unpresented frame was never held");
    }
}
