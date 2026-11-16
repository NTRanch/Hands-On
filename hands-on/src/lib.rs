//! hands-on — the framework library (SPEC §6): the level
//! registry, the shared feedback engine, and the built levels'
//! exercise engines, shared by every front-end. The TUI binary
//! (`src/main.rs`) is one front-end; the egui app
//! (`hands-on-app/`) is another. All game logic lives here and
//! in `milking-core`; front-ends only render and forward input.
//!
//! Nothing in this library does I/O, reads a clock, or renders
//! to a device: front-ends fold their own wall-clock time into
//! the core's fixed ticks and hand the engine timestamped
//! events, exactly as the determinism contract (SPEC §4)
//! requires. The exercise engines are deterministic state
//! machines on their own logical clocks for the same reason.
#![forbid(unsafe_code)]

pub mod accumulator;
pub mod aftercare;
pub mod asyncborder;
pub mod bake;
pub mod beat;
pub mod border;
pub mod codeanim;
pub mod dimension;
pub mod exercise;
pub mod failclosed;
pub mod feedback;
pub mod frame;
pub mod funscript;
pub mod level;
pub mod menuart;
pub mod puppet;
pub mod queues;
pub mod router;
pub mod stage;
pub mod studio;
pub mod tracking;
