# Hands-On — agent instructions

Hands-On is Nice Thoughts Ranch's teaching game: the studio's own game systems codified as levels. Each level takes one real system — a fixed-step simulation, a reaction profile, a safety router, a format border — turns it into an exercise, and pays success out as live feedback on the level's host, whose reactions run on the same deterministic tick as the player's inputs. Learn the system by playing it, then read the Rust module it twins.

## Tracks and current state

- **The Playroom (P1–P9)** — game systems and deterministic animation, learned by playing.
- **The Study (S1–S8)** — Rust mastery as lessons, under Daddy Style (see below).
- Seventeen levels, seventeen hosts. `CAST.md` is the cast of record — one record per level, each with identity, palette, dynamic, sensitivity sketch, and an Evaluation block. Every verdict reads `pending — Owner play` until the Owner plays it.
- Built and playable: Level P1 (First Milking) and the P4 Loop Studio slice (loop closure + bake + twin-run hash). `game.html` is P1's visual prototype — no build step, no assets. The other fifteen levels are designed in `CURRICULUM.md`, not built.
- `MASTERY.md` designs four mastery arcs above the core map (Bevy/stage systems; the D→Rust port and its tooling; animation/rendering/GPU; haptics + cross-platform Rust UI).

## Layout

Cargo workspace (resolver 3, version 0.2.0, toolchain pinned in `rust-toolchain.toml`):

- `milking-core` — the deterministic fixed-step core: simulation, reaction profiles, expression ladder, authoring gates. No rendering, no I/O.
- `hands-on` — the TUI: level registry, feedback engine, menus.
- `hands-on-app` — the third workspace member (see `Cargo.toml`).
- The workspace is zero-external-dependency by design; keep it that way unless a dependency is genuinely load-bearing.
- `book/` + `book.toml` — the same documents as an mdBook (`mdbook build`, output in `book/dist/`).
- `code-intel/` — a SCIP index of the Rust workspace.
- `skills/` — this lane's working skills for agents (below).

## Documents of record — which document owns what

- `SPEC.md` — the behavioral design spec; §7.4 is the canonical statement of Daddy Style.
- `CURRICULUM.md` — level designs and setup routes.
- `CAST.md` — cast of record. Do not invent hosts or wire new hosts into `hands-on/src/level.rs` ahead of the Owner's cast review.
- `MASTERY.md` — the mastery arcs.
- `REPORT.md` — build report and amendment log.
- `.ai/memory/current.md` — current state (bloch layout); `.ai/roadmap.md` — the v0.1 → v1.0 roadmap.

## Build, play, test

```sh
cargo build --release
./target/release/hands-on          # interactive TUI
./target/release/hands-on --demo   # scripted smoke session
cargo test
```

Roadmap work runs through bloch: `bloch task start R-xxx --agent <you>` before working a task, `bloch task done R-xxx` when complete (it runs every `verify:` command; there is no override), `bloch task fail R-xxx --error "..."` to record a failure. Lessons land in `.ai/memory/lessons.md` via the inbox/promote flow.

## Skills in this repo

- `skills/daddy-style/` — the engineering discipline for this lane: explicit contracts and assertions, bounded work with named bounds, typed errors, determinism, no hidden behavior, safety first. Use it when writing, regenerating, refactoring, or reviewing any code here — Rust crates, Lua launchers, trial tooling. Canonical text: `SPEC.md` §7.4, quoted in the skill's `references/spec-source.md`.
- `skills/hands-on/` — project conventions: reaction profiles, the expression ladder and eye rule, cast Evaluation blocks and the Owner-play verdict workflow, the animation quality bar, the audio silence rule, fakes-only haptics, determinism evidence, and which document owns what. Use it when adding a level, a host, an animation, a sound spec, or any content.

## Standing rules the evidence shows

- Determinism is the product: hosts react on the same deterministic tick as player inputs, and slices prove themselves with twin-run hashes, not impressions.
- A level is not done because it compiles — it is done when it has been played and its Evaluation block verdict moves by the Owner's play.
- Audio is silent by default in delivered artefacts; haptics work is fakes-only in this lane.
- Keep the core/UI split: simulation and reaction logic belong in `milking-core`; presentation belongs in `hands-on`.
