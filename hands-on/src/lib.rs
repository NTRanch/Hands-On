//! hands-on — the framework library (SPEC §6): the level
//! registry and the shared feedback engine, shared by every
//! front-end. The TUI binary (`src/main.rs`) is one front-end;
//! the egui app (`hands-on-app/`) is another. All game logic
//! lives here and in `milking-core`; front-ends only render
//! and forward input.
//!
//! Nothing in this library does I/O, reads a clock, or renders:
//! front-ends fold their own wall-clock time into the core's
//! fixed ticks and hand the engine timestamped events, exactly
//! as the determinism contract (SPEC §4) requires.
#![forbid(unsafe_code)]

pub mod feedback;
pub mod level;
