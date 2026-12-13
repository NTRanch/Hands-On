# Hands-On — Claude Code notes

`AGENTS.md` in this repository root is the primary instruction file. Read it first; it covers what Hands-On is, the Playroom/Study tracks, the workspace layout, the documents of record, and the build/play/test commands. This file adds only Claude-Code-specific notes.

## Claude-specific notes

- Load the repo's own skills before working: `skills/daddy-style/SKILL.md` for any code work (it is the operational form of `SPEC.md` §7.4) and `skills/hands-on/SKILL.md` for any level, host, animation, or sound work. They are the lane's conventions, not optional background.
- The workspace is zero-dependency and toolchain-pinned (`rust-toolchain.toml`). Do not add crates or change the toolchain without naming why the existing structure cannot carry the work.
- When checking roadmap status, read `.ai/roadmap.md` and `.ai/memory/current.md` rather than inferring progress from the source tree — most levels are designed in `CURRICULUM.md` but not built, and only P1 and the P4 Loop Studio slice are playable.
- Cast work is gated on the Owner's review: the twelve newer hosts in `CAST.md` are deliberately not yet wired into `hands-on/src/level.rs`. Do not wire them in on your own initiative.
- Verify with `cargo build` / `cargo test` and, for playable slices, the `--demo` smoke session — and report determinism evidence (twin-run hash) where the slice produces it.
