//! S1 — Own the Puppet: ownership, borrowing, lifetimes.
//!
//! The Study's first lesson (Rust Book ch. 4, 5, 6, 10;
//! CAST host Alba, the puppet-keeper). The exercise is a
//! puppet-file parser whose ownership must be *arranged*, not
//! merely written: own the buffer, borrow it to scan record
//! spans, build an index that borrows the buffer (a lifetime:
//! the index cannot outlive what it borrows), discover that
//! the fix-up pass needs `&mut` while the index holds `&` —
//! the staged borrow error, E0502, arriving as the sitting
//! stopping safely: Alba resets the puppet, unruffled, and
//! the log names the rule. The lawful arrangement is the
//! lesson: release the index, patch, rebuild the index,
//! finish. Every wrong verb is refused with the compiler's
//! own name for the rule it breaks — a borrow error is not a
//! failure state, it is the lesson arriving.

use crate::exercise::{Exercise, ExerciseCommand, Feeder};
use crate::level::LevelDescriptor;

/// Records in the practice puppet file.
pub const RECORDS: usize = 14;

/// The parser's ownership state — the whole lesson in one
/// struct: what is owned, what is borrowed, what is held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParseState {
    /// The parser owns the file buffer (moved in at `load`).
    pub loaded: bool,
    /// The buffer has been borrowed and scanned for spans.
    pub scanned: bool,
    /// An index borrowing the buffer is alive.
    pub index_held: bool,
    /// The fix-up pass has run (needs `&mut`, exclusively).
    pub patched: bool,
    /// The parse finished: owned records produced.
    pub finished: bool,
}

/// S1 as an [`Exercise`]: arrange the parse's ownership.
pub struct OwnThePuppet {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    state: ParseState,
    /// Borrow errors staged so far (each one reset the pose).
    errors: u32,
    /// The passing parse already fed its successes.
    fed_pass: bool,
}

impl OwnThePuppet {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Study, 1);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            state: ParseState::default(),
            errors: 0,
            fed_pass: false,
        }
    }

    /// A staged borrow error: the sitting stops safely, the
    /// puppet resets to unloaded, the rule is named.
    fn staged_error(&mut self, rule: &str) -> String {
        self.errors += 1;
        self.state = ParseState::default();
        self.feeder.failure();
        format!(
            "error[{rule}] — the sitting stops safely. Alba resets the puppet, \
             unruffled; nothing was harmed, and the log names the rule: {rule}. \
             Begin again: load."
        )
    }

    fn load(&mut self) -> String {
        if self.state.loaded {
            return "the buffer is already owned by the parser — a value has one owner."
                .to_string();
        }
        self.state.loaded = true;
        "load: the parser takes ownership of the puppet file buffer (a move — the \
         caller's binding is gone, and that is the point)."
            .to_string()
    }

    fn scan(&mut self) -> String {
        if !self.state.loaded {
            return self.staged_error("E0382 use of uninitialised value — scan before load");
        }
        if self.state.scanned {
            return "already scanned: the spans are recorded.".to_string();
        }
        self.state.scanned = true;
        self.feeder.success();
        format!(
            "scan: an immutable borrow walks the buffer and records {RECORDS} record \
             spans — the spans borrow the buffer, so the buffer must outlive them."
        )
    }

    fn index(&mut self) -> String {
        if !self.state.scanned {
            return self
                .staged_error("E0597 the index borrows spans that do not exist yet — scan first");
        }
        if self.state.index_held {
            return "the index is already built and borrowing.".to_string();
        }
        self.state.index_held = true;
        self.feeder.success();
        "index: the record index is built from the spans — it borrows the buffer, so \
         its lifetime is bounded by the buffer's. While it lives, the buffer is \
         shared-borrowed: readable, not mutable."
            .to_string()
    }

    fn release(&mut self) -> String {
        if !self.state.index_held {
            return "no index is held — nothing to release.".to_string();
        }
        self.state.index_held = false;
        "release: the index is dropped; its borrow ends. The buffer is exclusively \
         the parser's again."
            .to_string()
    }

    fn patch(&mut self) -> String {
        if !self.state.loaded {
            return self.staged_error("E0382 use of uninitialised value — patch before load");
        }
        if self.state.index_held {
            return self.staged_error(
                "E0502 cannot borrow `buffer` as mutable because it is also borrowed as immutable by `index`",
            );
        }
        if self.state.patched {
            return "the fix-up already ran.".to_string();
        }
        self.state.patched = true;
        self.feeder.success();
        "patch: the fix-up pass takes &mut buffer and repairs the two malformed \
         spans — lawful now, because no borrow is alive."
            .to_string()
    }

    fn finish(&mut self) -> String {
        if !self.state.loaded {
            return self.staged_error("E0382 use of uninitialised value — finish before load");
        }
        if !self.state.patched {
            return "the parse cannot finish on unpatched spans — the fix-up is part of \
                    the contract. Release the index if it is held, patch, rebuild."
                .to_string();
        }
        if !self.state.index_held {
            return "the parse cannot finish without the index — the records are \
                    produced *through* it. Rebuild it: index."
                .to_string();
        }
        self.state.finished = true;
        if !self.fed_pass {
            self.fed_pass = true;
            self.feeder.success();
            self.feeder.success();
        }
        format!(
            "finish: {RECORDS} records, owned by the parsed puppet — no borrows \
             outstanding, every lifetime satisfied. Alba holds the pose; so does \
             the parse."
        )
    }
}

impl Default for OwnThePuppet {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "load",
        label: "Load (own the buffer)",
        args: "",
    },
    ExerciseCommand {
        verb: "scan",
        label: "Scan (borrow &)",
        args: "",
    },
    ExerciseCommand {
        verb: "index",
        label: "Build index (borrows)",
        args: "",
    },
    ExerciseCommand {
        verb: "release",
        label: "Release the index",
        args: "",
    },
    ExerciseCommand {
        verb: "patch",
        label: "Patch (needs &mut)",
        args: "",
    },
    ExerciseCommand {
        verb: "finish",
        label: "Finish the parse",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for OwnThePuppet {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "S1 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "the puppet file: {RECORDS} records. state: loaded {} · scanned {} · \
             index held {} · patched {} · borrow errors staged {}\n",
            self.state.loaded,
            self.state.scanned,
            self.state.index_held,
            self.state.patched,
            self.errors
        ));
        out.push_str(
            "arrange the parse: own, borrow, index — then discover what the fix-up \
             needs, and arrange that too.\n",
        );
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        let _ = args;
        match verb {
            "load" => self.load(),
            "scan" => self.scan(),
            "index" => self.index(),
            "release" => self.release(),
            "patch" => self.patch(),
            "finish" => self.finish(),
            "reset" => {
                *self = Self::new();
                "the desk resets: buffer unloaded, puppet at rest.".to_string()
            }
            _ => {
                format!("unknown verb '{verb}' — load, scan, index, release, patch, finish, reset.")
            }
        }
    }

    fn passed(&self) -> bool {
        self.state.finished
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for verb in [
            "load", "scan", "index", "release", "patch", "index", "finish",
        ] {
            out.push_str(&self.apply(verb, &[]));
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_arranges_the_parse() {
        let mut ex = OwnThePuppet::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert_eq!(ex.errors, 0, "the lawful arrangement stages no error");
    }

    #[test]
    fn patch_under_a_live_index_is_the_staged_e0502() {
        let mut ex = OwnThePuppet::new();
        let _ = ex.load();
        let _ = ex.scan();
        let _ = ex.index();
        let out = ex.patch();
        assert!(out.contains("E0502"), "{out}");
        assert!(
            !ex.state.loaded,
            "the sitting stopped safely: the pose reset"
        );
        assert_eq!(ex.errors, 1);
    }

    #[test]
    fn finish_needs_the_patch_and_the_rebuilt_index() {
        let mut ex = OwnThePuppet::new();
        let _ = ex.load();
        let _ = ex.scan();
        let _ = ex.index();
        let out = ex.finish();
        assert!(out.contains("cannot finish on unpatched spans"), "{out}");
        let _ = ex.release();
        let _ = ex.patch();
        let out = ex.finish();
        assert!(out.contains("without the index"), "{out}");
        assert!(!ex.passed());
    }
}
