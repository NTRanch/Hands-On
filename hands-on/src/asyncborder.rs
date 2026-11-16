//! S6 — Async Borders: MCP tool surfaces, schemas first.
//!
//! The Study's sixth lesson (Rust Book ch. 17, 14; CAST host
//! Sana, the correspondence keeper). The exercise is an MCP
//! tool surface under review: four tool definitions cross
//! Sana's desk, and the house rules are the lesson —
//!
//! - **Schemas first.** A tool's input schema is its
//!   contract; a tool whose schema omits a field its handler
//!   requires is a *schema lie*, and the surface refuses it
//!   until the schema tells the truth.
//! - **Async only at the border.** Handlers at the network
//!   edge may be async; the deterministic core they call
//!   into stays synchronous. An async fn inside the core is
//!   a border violation — the core's determinism is not
//!   negotiable, and neither is the border's shape.
//!
//! The player judges each tool (`lawful`, `schema-lie`,
//! `border-violation`), then applies the named repair to the
//! broken ones: write the missing schema field, or move the
//! async to the border where it belongs. Sana answers tool
//! calls in order; a schema lie makes her skip — visibly.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// What is wrong with a tool definition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Defect {
    /// Nothing: the tool is lawful as defined.
    Lawful,
    /// The schema omits a field the handler requires.
    SchemaLie,
    /// Async inside the deterministic core.
    BorderViolation,
}

impl Defect {
    fn parse(text: &str) -> Option<Defect> {
        match text {
            "lawful" | "ok" => Some(Defect::Lawful),
            "schema" | "schema-lie" => Some(Defect::SchemaLie),
            "border" | "border-violation" => Some(Defect::BorderViolation),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Defect::Lawful => "lawful",
            Defect::SchemaLie => "schema lie",
            Defect::BorderViolation => "border violation",
        }
    }
}

/// One tool definition on the desk.
#[derive(Clone, Copy, Debug)]
pub struct ToolCase {
    /// The tool's name.
    pub tool: &'static str,
    /// What the definition shows.
    pub definition: &'static str,
    /// The truth of it.
    pub truth: Defect,
    /// The named repair, for a broken tool.
    pub repair: &'static str,
}

/// The four tools under review.
pub const TOOLS: [ToolCase; 4] = [
    ToolCase {
        tool: "track.sample",
        definition: "async handler at the border; input schema names every field the \
                     handler reads; calls the synchronous sampler",
        truth: Defect::Lawful,
        repair: "—",
    },
    ToolCase {
        tool: "gate.emit",
        definition: "handler requires `strength` and `session`; the input schema \
                     declares only `strength`",
        truth: Defect::SchemaLie,
        repair: "write `session` into the input schema — the schema is the contract",
    },
    ToolCase {
        tool: "core.evaluate",
        definition: "an `async fn` inside the deterministic evaluation core, \
                     awaiting a timer between fixed steps",
        truth: Defect::BorderViolation,
        repair: "move the async to the border: the core stays synchronous; the \
                 caller awaits, the core computes",
    },
    ToolCase {
        tool: "registry.list",
        definition: "synchronous handler; complete schema; read-only",
        truth: Defect::Lawful,
        repair: "—",
    },
];

/// S6 as an [`Exercise`]: judge the surface, repair it,
/// open it.
pub struct AsyncBorders {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    /// The player's judgment per tool.
    judgments: [Option<Defect>; 4],
    /// Broken tools repaired.
    repaired: [bool; 4],
    /// The surface opened: every tool lawful or repaired.
    opened: bool,
    /// Tools whose true judgment already fed its event.
    fed_correct: [bool; 4],
}

impl AsyncBorders {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 6);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            judgments: [None; 4],
            repaired: [false; 4],
            opened: false,
            fed_correct: [false; 4],
        }
    }

    fn judge(&mut self, args: &[&str]) -> String {
        let (Some(n), Some(d)) = (
            args.first().and_then(|a| a.parse::<usize>().ok()),
            args.get(1).and_then(|a| Defect::parse(a)),
        ) else {
            return "usage: judge <tool 1-4> <lawful|schema|border>".to_string();
        };
        if !(1..=4).contains(&n) {
            return "no such tool on the desk.".to_string();
        }
        let idx = n - 1;
        let case = &TOOLS[idx];
        self.judgments[idx] = Some(d);
        if d == case.truth {
            if !self.fed_correct[idx] {
                self.fed_correct[idx] = true;
                self.feeder.success();
            }
            format!("{}. {} — {} ✓ Sana marks it.", n, case.tool, d.name())
        } else {
            self.feeder.failure();
            format!(
                "{}. {} — not {}. Read the definition again; Sana skips a call \
                 she cannot trust.",
                n,
                case.tool,
                d.name()
            )
        }
    }

    fn fix(&mut self, args: &[&str]) -> String {
        let Some(n) = args.first().and_then(|a| a.parse::<usize>().ok()) else {
            return "usage: fix <tool 1-4>".to_string();
        };
        if !(1..=4).contains(&n) {
            return "no such tool on the desk.".to_string();
        }
        let idx = n - 1;
        let case = &TOOLS[idx];
        if case.truth == Defect::Lawful {
            return format!(
                "{}. {} is lawful as defined — there is nothing to repair.",
                n, case.tool
            );
        }
        if self.judgments[idx] != Some(case.truth) {
            return format!(
                "{}. {} cannot be repaired before it is judged truly — name its \
                 defect first.",
                n, case.tool
            );
        }
        self.repaired[idx] = true;
        self.feeder.success();
        format!("{}. {} repaired: {}", n, case.tool, case.repair)
    }

    fn open(&mut self) -> String {
        let mut open_items: Vec<String> = Vec::new();
        for (i, c) in TOOLS.iter().enumerate() {
            if self.judgments[i] != Some(c.truth) {
                open_items.push(format!("{}. {} unjudged or misjudged", i + 1, c.tool));
            } else if c.truth != Defect::Lawful && !self.repaired[i] {
                open_items.push(format!("{}. {} judged but unrepaired", i + 1, c.tool));
            }
        }
        if !open_items.is_empty() {
            return format!("the surface does not open: {}", open_items.join("; "));
        }
        self.opened = true;
        "THE SURFACE OPENS: schemas first, async only at the border, the core \
         synchronous and deterministic. Sana answers every call, in order."
            .to_string()
    }
}

impl Default for AsyncBorders {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "judge",
        label: "Judge a tool",
        args: "<n> <lawful|schema|border>",
    },
    ExerciseCommand {
        verb: "fix",
        label: "Repair a tool",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "open",
        label: "Open the surface",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for AsyncBorders {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S6 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str("the surface under review — schemas first; async only at the border.\n");
        for (i, c) in TOOLS.iter().enumerate() {
            let judged = match self.judgments[i] {
                Some(d) => d.name(),
                None => "—",
            };
            let mark = if self.judgments[i] == Some(c.truth) && self.judgments[i].is_some() {
                " ✓"
            } else {
                ""
            };
            let fixed = if self.repaired[i] { " · repaired" } else { "" };
            out.push_str(&format!(
                " {}. {:<16} {} · judged: {}{}{}\n",
                i + 1,
                c.tool,
                c.definition,
                judged,
                mark,
                fixed
            ));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        match verb {
            "judge" => self.judge(args),
            "fix" => self.fix(args),
            "open" => self.open(),
            "reset" => {
                *self = Self::new();
                "the desk resets: four tools, unjudged.".to_string()
            }
            _ => format!("unknown verb '{verb}' — judge, fix, open, reset."),
        }
    }

    fn passed(&self) -> bool {
        self.opened
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (i, c) in TOOLS.iter().enumerate() {
            let n = (i + 1).to_string();
            let verdict = match c.truth {
                Defect::Lawful => "lawful",
                Defect::SchemaLie => "schema",
                Defect::BorderViolation => "border",
            };
            out.push_str(&self.judge(&[n.as_str(), verdict]));
            out.push('\n');
            if c.truth != Defect::Lawful {
                out.push_str(&self.fix(&[n.as_str()]));
                out.push('\n');
            }
        }
        out.push_str(&self.open());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_opens_the_surface() {
        let mut ex = AsyncBorders::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
    }

    #[test]
    fn a_schema_lie_cannot_be_fixed_before_it_is_named() {
        let mut ex = AsyncBorders::new();
        let out = ex.fix(&["2"]);
        assert!(out.contains("judged truly"), "{out}");
        let _ = ex.judge(&["2", "schema"]);
        let out = ex.fix(&["2"]);
        assert!(out.contains("repaired"), "{out}");
    }

    #[test]
    fn the_surface_stays_shut_over_an_unrepaired_tool() {
        let mut ex = AsyncBorders::new();
        for (i, c) in TOOLS.iter().enumerate() {
            let n = (i + 1).to_string();
            let verdict = match c.truth {
                Defect::Lawful => "lawful",
                Defect::SchemaLie => "schema",
                Defect::BorderViolation => "border",
            };
            let _ = ex.judge(&[n.as_str(), verdict]);
        }
        let out = ex.open();
        assert!(out.contains("unrepaired"), "{out}");
        assert!(!ex.passed());
    }
}
