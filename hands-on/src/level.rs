//! The level framework (SPEC §6): a registry of levels, each
//! hosted by an original adult character with her *own* default
//! sensitivity profile. Learning her profile — how much gain she
//! runs, where her threshold sits, how big her reservoir is — is
//! part of the play, because a reaction profile is data, and data
//! differs per character exactly the way it will in Torogao.
//!
//! Two tracks (Amendment 8): the **Playroom**, which holds the
//! play levels and the deterministic-animation levels in one
//! sequence (P1..P9), and **the Study**, the Rust-mastery track
//! (Lessons S1..S8).
//!
//! The cast of record is CAST.md: one host per level, seventeen
//! hosts for seventeen levels. The five original hosts keep their
//! coded profiles exactly; the twelve hosts CAST.md designed as
//! records (Petra, Wren, Noor, Ines; Alba, Ruth, Cleo, Yara,
//! Mina, Sana, Odette, June) carry profiles converted from their
//! records' sensitivity sketches onto the coded scale the first
//! five hosts established (gain 0.45..=2.6, threshold 42..=98,
//! capacity 140..=420, rate 0.2..=0.9, refractory 200..=420) —
//! the sketch's *ordering* is the record's law (who is twitchier
//! than whom, whose reservoir is smallest), and each conversion
//! is noted at its definition.

use milking_core::sim::SensitivityProfile;

/// The style lane a level's spec names (SPEC §7.1, CAST.md).
/// A spec names its lane up front; the eye rule binds both.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StyleLane {
    /// Flat cel, hard shadow shapes, bold lineart. The default.
    HouseCel,
    /// Painterly/glossy: soft gradients, glossier skin and eyes.
    PonyPainterly,
}

impl StyleLane {
    /// The lane's display name, as the style lines print it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            StyleLane::HouseCel => "House Cel",
            StyleLane::PonyPainterly => "Pony Painterly",
        }
    }
}

/// A level's host: an original adult character plus the reaction
/// profile she ships with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostGirl {
    /// Her name.
    pub name: &'static str,
    /// One-line role/sketch.
    pub sketch: &'static str,
    /// Her default sensitivity profile.
    pub profile: SensitivityProfile,
    /// The style lane her level's spec names (CAST.md).
    pub lane: StyleLane,
}

/// Which curriculum track a level belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Track {
    /// The Playroom track: game systems and deterministic
    /// animation, taught by playing them (P1..P9).
    Playroom,
    /// The Study: Rust mastery — you are summoned for a lesson
    /// and the compiler corrects you at the desk (S1..S8).
    Study,
}

/// Static description of one level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelDescriptor {
    /// Track this level sits on.
    pub track: Track,
    /// Level number within its track (1-based).
    pub id: u8,
    /// Display title.
    pub title: &'static str,
    /// The codified source system this level teaches.
    pub source_system: &'static str,
    /// Who hosts it.
    pub host: HostGirl,
    /// Whether an engine exists yet.
    pub built: bool,
}

/// A level the framework can host. Built levels implement this;
/// designed levels are registry data until their engine lands.
pub trait Level {
    /// The level's static descriptor.
    fn descriptor(&self) -> &LevelDescriptor;
}

/// Look up one level's descriptor in the registry — the single
/// home of level data, so an engine and the menus can never
/// disagree about a level's host or title.
#[must_use]
pub fn descriptor(track: Track, id: u8) -> LevelDescriptor {
    registry()
        .into_iter()
        .find(|l| l.track == track && l.id == id)
        .expect("registry covers P1..P9 and S1..S8")
}

/// Mireille's profile (P4's host), exactly as coded.
fn mireille_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.4,
        threshold: 65.0,
        reservoir_capacity: 140.0,
        reservoir_rate: 0.45,
        refractory_ticks: 240,
    }
}

/// Vigil's profile (P5's host), exactly as coded.
fn vigil_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.9,
        threshold: 85.0,
        reservoir_capacity: 260.0,
        reservoir_rate: 0.6,
        refractory_ticks: 360,
    }
}

/// Petra's profile (P6), from her CAST sketch: mid gain, high
/// threshold — correctness warms her slowly; a small, slow
/// reservoir (she stores little, she *files* it); a long,
/// procedural refractory.
fn petra_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.2,
        threshold: 88.0,
        reservoir_capacity: 180.0,
        reservoir_rate: 0.35,
        refractory_ticks: 360,
    }
}

/// Wren's profile (P7), from her CAST sketch: high gain and a
/// low-mid threshold — she heats fast; a reservoir that fills in
/// spurts; the cast's shortest refractory — she is ready to bake
/// again almost at once.
fn wren_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 2.2,
        threshold: 55.0,
        reservoir_capacity: 200.0,
        reservoir_rate: 0.7,
        refractory_ticks: 200,
    }
}

/// Noor's profile (P8), from her CAST sketch: mid gain, mid
/// threshold; a steady, deep reservoir that fills evenly — no
/// spurts, no shortcuts; a musical refractory.
fn noor_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.15,
        threshold: 70.0,
        reservoir_capacity: 320.0,
        reservoir_rate: 0.5,
        refractory_ticks: 300,
    }
}

/// Ines's profile (P9), from her CAST sketch: low gain, high
/// threshold; a vast, slow reservoir — a long posed build;
/// a statuesque refractory.
fn ines_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.5,
        threshold: 95.0,
        reservoir_capacity: 420.0,
        reservoir_rate: 0.35,
        refractory_ticks: 360,
    }
}

/// Alba's profile (S1), from her CAST sketch: mid-high gain with
/// a threshold that drops for praise; a small reservoir (she
/// does not store much, she *responds*); a short refractory —
/// she resets eager.
fn alba_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.6,
        threshold: 60.0,
        reservoir_capacity: 150.0,
        reservoir_rate: 0.5,
        refractory_ticks: 200,
    }
}

/// Ruth's profile (S2), from her CAST sketch: low gain, very
/// high threshold; a nearly sealed reservoir — almost nothing
/// stores except exact correctness; an absolute refractory: a
/// full re-reading of the terms before anything resumes.
fn ruth_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.5,
        threshold: 98.0,
        reservoir_capacity: 260.0,
        reservoir_rate: 0.2,
        refractory_ticks: 420,
    }
}

/// Cleo's profile (S3), from her CAST sketch: exact mid gain,
/// mid threshold; a reservoir that fills only on-tick; a counted
/// refractory — a fixed number of beats, announced in advance.
fn cleo_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.0,
        threshold: 75.0,
        reservoir_capacity: 240.0,
        reservoir_rate: 0.5,
        refractory_ticks: 300,
    }
}

/// Yara's profile (S4), from her CAST sketch: mid gain, mid-high
/// threshold; a moderate reservoir that fills in protocol order;
/// a formal refractory — recovery proceeds through its steps.
fn yara_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.2,
        threshold: 80.0,
        reservoir_capacity: 260.0,
        reservoir_rate: 0.5,
        refractory_ticks: 330,
    }
}

/// Mina's profile (S5), from her CAST sketch: firm mid gain,
/// high threshold; a reservoir bounded *hard* — small capacity,
/// insisted on; her refractory is the stop itself: a long,
/// total window.
fn mina_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.3,
        threshold: 88.0,
        reservoir_capacity: 160.0,
        reservoir_rate: 0.45,
        refractory_ticks: 360,
    }
}

/// Sana's profile (S6), from her CAST sketch: responsive gain,
/// mid threshold; a reservoir that fills per *well-formed*
/// request — malformed ones store nothing.
fn sana_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.5,
        threshold: 70.0,
        reservoir_capacity: 240.0,
        reservoir_rate: 0.6,
        refractory_ticks: 270,
    }
}

/// Odette's profile (S7), from her CAST sketch: a watcher's
/// profile — mid gain (rising with observed accuracy), mid
/// threshold; a reservoir that mirrors the performer;
/// an observational refractory.
fn odette_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.1,
        threshold: 72.0,
        reservoir_capacity: 280.0,
        reservoir_rate: 0.55,
        refractory_ticks: 300,
    }
}

/// June's profile (S8), from her CAST sketch: she is, by design,
/// the descent — low gain of her own, high threshold, a deep
/// reservoir that fills with other people's recoveries.
fn june_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.6,
        threshold: 92.0,
        reservoir_capacity: 380.0,
        reservoir_rate: 0.4,
        refractory_ticks: 360,
    }
}

/// P1 — the milking game (proving level).
pub struct MilkingLevel {
    descriptor: LevelDescriptor,
}

impl MilkingLevel {
    /// Betsy's level, with her balanced default profile.
    #[must_use]
    pub fn new() -> Self {
        Self {
            descriptor: LevelDescriptor {
                track: Track::Playroom,
                id: 1,
                title: "First Milking — Parameters & Reaction Profiles",
                source_system: "Torogao parameter model + reaction profiles",
                host: HostGirl {
                    name: "Betsy",
                    sketch: "cowgirl hostess of the teaching farm; patient, teasing, hard to rush",
                    profile: SensitivityProfile::default(),
                    lane: StyleLane::HouseCel,
                },
                built: true,
            },
        }
    }
}

impl Default for MilkingLevel {
    fn default() -> Self {
        Self::new()
    }
}

impl Level for MilkingLevel {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }
}

/// The Playroom track: one sequence, P1..P9 — play levels first,
/// then the deterministic-animation levels (the animation strand
/// folded in by Amendment 8). One host per level (CAST.md, the
/// cast of record); a host always carries the same profile
/// wherever she appears.
#[must_use]
pub fn playroom_levels() -> Vec<LevelDescriptor> {
    vec![
        MilkingLevel::new().descriptor,
        LevelDescriptor {
            track: Track::Playroom,
            id: 2,
            title: "Fixed-Step Rhythm — Beat Sync",
            source_system: "Strobe beat-sync on a deterministic clock",
            host: HostGirl {
                name: "Sable",
                sketch: "night-drive DJ who lives on the beat grid; twitchy, low threshold",
                profile: SensitivityProfile::high(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 3,
            title: "Stage Systems — Order the Club Scene",
            source_system: "Strobe on Bevy: ECS systems, schedules & queries",
            host: HostGirl {
                name: "Vega",
                sketch: "Strobe club stage manager; runs the scene from the booth — slow build, deep reservoir, enormous payoff when the scene holds together",
                profile: SensitivityProfile::low(),
                lane: StyleLane::PonyPainterly,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 4,
            title: "Loop Studio — Closure, Bake, Twin-Run Hash",
            source_system: "Torogao animation authoring · Lumen rig parameter space (INP1 generation)",
            host: HostGirl {
                name: "Mireille",
                sketch: "stop-motion animator; hosts the animation levels (the playable slice runs on Betsy)",
                profile: mireille_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 5,
            title: "Router's Gate — Haptics Safety",
            source_system: "torogao-haptics router contract (ceiling, watchdog, stop)",
            host: HostGirl {
                name: "Vigil",
                sketch: "gatekeeper of the router shrine; exacting — spills cost her trust fast",
                profile: vigil_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 6,
            title: "Format Border — moc3 V3_0 Export & the Loss Report",
            source_system: "Lumen moc3 exporter: EXACT / LOSSY / NO-MAP mapping classes",
            host: HostGirl {
                name: "Petra",
                sketch: "border inspector of formats; nothing crosses without a class — ash-blonde, steel-gray eyes, a loupe on a cord",
                profile: petra_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 7,
            title: "Sprite & GIF Bake — Frames That Loop",
            source_system: "Lumen sprite baker: frame selection, closure across the bake",
            host: HostGirl {
                name: "Wren",
                sketch: "frame tender of the bakehouse-darkroom; counts frames on her fingers — short copper-red hair, warm brown eyes",
                profile: wren_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 8,
            title: "Funscript Timeline — Motion Becomes Touch",
            source_system: "Lumen funscript writer · torogao-haptics player",
            host: HostGirl {
                name: "Noor",
                sketch: "the booth's timeline percussionist; turns motion curves into touch — espresso hair worn long, deep brown eyes",
                profile: noor_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 9,
            title: "The Third Dimension — GLB & Renders of the 3D",
            source_system: "Lumen 3D route: GLB export, deterministic renders",
            host: HostGirl {
                name: "Ines",
                sketch: "a sculptor's model who holds poses for the orbiting camera — lilac-silver hair, violet eyes, trained stillness",
                profile: ines_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
    ]
}

/// The Study (Amendment 8): Rust mastery as Lessons S1..S8.
/// Each lesson's host is CAST.md's record for it, and each
/// lesson's exercise feeds the shared feedback engine on her
/// profile — the compiler corrects you at the desk, and she
/// responds on the same tick.
#[must_use]
pub fn study_levels() -> Vec<LevelDescriptor> {
    vec![
        LevelDescriptor {
            track: Track::Study,
            id: 1,
            title: "Own the Puppet — Ownership, Borrowing, Lifetimes",
            source_system: "Rust Book ch. 4, 5, 6, 10 · torogao-format parsing",
            host: HostGirl {
                name: "Alba",
                sketch: "the Study's puppet-keeper; tends the jointed puppet the parsing lessons practice on — strawberry-blonde braid, green eyes",
                profile: alba_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 2,
            title: "Fail Closed — Typed Errors & Contracts",
            source_system: "Rust Book ch. 9, 10 · moc3 importer/exporter gates",
            host: HostGirl {
                name: "Ruth",
                sketch: "the Study's terms-keeper; drafts the contracts the desk runs on — dark auburn hair, gray-green eyes, glasses on a chain",
                profile: ruth_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 3,
            title: "The Accumulator — Fixed-Step Engine Arithmetic",
            source_system: "Rust Book ch. 3, 13 · torogao-engine fixed step",
            host: HostGirl {
                name: "Cleo",
                sketch: "the Study's timekeeper; keeps the tick the whole house runs on — mahogany bob, topaz eyes, a metronome brooch",
                profile: cleo_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 4,
            title: "Hold the Frame — Renderer Resource Ownership",
            source_system: "Rust Book ch. 15, 16 · winit/wgpu/egui renderer",
            host: HostGirl {
                name: "Yara",
                sketch: "the Study's frame-keeper; carries the gilt render frame and every resource in it — midnight-blue hair, white gloves",
                profile: yara_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 5,
            title: "Bounded Queues — The Haptics Router",
            source_system: "Rust Book ch. 10, 16, 19 · torogao-haptics router",
            host: HostGirl {
                name: "Mina",
                sketch: "queue mistress of the Study's router annex — wine-red hair in a high tail, a belt of queue tokens",
                profile: mina_profile(),
                lane: StyleLane::HouseCel,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 6,
            title: "Async Borders — MCP + A2A Surfaces",
            source_system: "Rust Book ch. 17, 14 · MCP/A2A schema discipline",
            host: HostGirl {
                name: "Sana",
                sketch: "the Study's correspondence keeper; every request crosses her desk — deep-teal waves, honey-brown eyes",
                profile: sana_profile(),
                lane: StyleLane::PonyPainterly,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 7,
            title: "Track the Performer — State Machines & Calibration",
            source_system: "Rust Book ch. 6, 19 · live mode tracking/interop",
            host: HostGirl {
                name: "Odette",
                sketch: "the watcher in the booth; tracks the performer and calls every state — rose-pink hair, opera glasses",
                profile: odette_profile(),
                lane: StyleLane::PonyPainterly,
            },
            built: true,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 8,
            title: "Aftercare — Tests, Review & the Gate Suite",
            source_system: "Rust Book ch. 11, 14 · the capstone: verification after the intensity",
            host: HostGirl {
                name: "June",
                sketch: "the Study's aftercare keeper; in her room every sitting ends — golden-brown hair, a blanket over one arm",
                profile: june_profile(),
                lane: StyleLane::PonyPainterly,
            },
            built: true,
        },
    ]
}

/// The full registry: both tracks.
#[must_use]
pub fn registry() -> Vec<LevelDescriptor> {
    let mut all = playroom_levels();
    all.extend(study_levels());
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playroom_track_is_one_sequence_of_nine() {
        let reg = playroom_levels();
        assert_eq!(reg.len(), 9);
        assert_eq!(reg[0].host.name, "Betsy");
        assert!(reg[0].built, "P1 is playable");
        assert!(reg.iter().all(|l| l.track == Track::Playroom));
        assert!(
            reg.iter().enumerate().all(|(i, l)| l.id as usize == i + 1),
            "Playroom ids are a single sequence P1..P9"
        );
    }

    #[test]
    fn study_track_is_eight_lessons_in_order() {
        let study = study_levels();
        assert_eq!(study.len(), 8);
        assert!(study.iter().all(|l| l.track == Track::Study));
        assert!(
            study
                .iter()
                .enumerate()
                .all(|(i, l)| l.id as usize == i + 1),
            "Study ids are a single sequence S1..S8"
        );
        assert_eq!(
            study[7].title, "Aftercare — Tests, Review & the Gate Suite",
            "S8 stays the Aftercare capstone"
        );
    }

    #[test]
    fn registry_covers_both_tracks() {
        assert_eq!(registry().len(), 17);
    }

    #[test]
    fn built_set_is_exactly_the_landed_levels() {
        // The completion ledger in code: a level's `built` flag
        // flips in the same commit that lands its engine, never
        // ahead of its gates. Update this list in that commit.
        let built: Vec<(Track, u8)> = registry()
            .iter()
            .filter(|l| l.built)
            .map(|l| (l.track, l.id))
            .collect();
        assert_eq!(
            built,
            vec![
                (Track::Playroom, 1),
                (Track::Playroom, 2),
                (Track::Playroom, 3),
                (Track::Playroom, 4),
                (Track::Playroom, 5),
                (Track::Playroom, 6),
                (Track::Playroom, 7),
                (Track::Playroom, 8),
                (Track::Playroom, 9),
                (Track::Study, 1),
                (Track::Study, 2),
                (Track::Study, 3),
                (Track::Study, 4),
                (Track::Study, 5),
                (Track::Study, 6),
                (Track::Study, 7),
                (Track::Study, 8),
            ]
        );
    }

    #[test]
    fn cast_of_record_one_host_per_level_all_distinct() {
        // CAST.md is the cast of record: seventeen levels,
        // seventeen hosts, one consistent and distinct profile
        // each — learning her profile is part of the play, so
        // no two hosts may share one.
        let reg = registry();
        let mut names: Vec<&str> = Vec::new();
        let mut profiles: Vec<SensitivityProfile> = Vec::new();
        for l in &reg {
            assert!(
                !names.contains(&l.host.name),
                "{} hosts two levels",
                l.host.name
            );
            assert!(
                !profiles.contains(&l.host.profile),
                "{}'s profile collides with another host's",
                l.host.name
            );
            names.push(l.host.name);
            profiles.push(l.host.profile);
        }
        assert_eq!(names.len(), 17);
        // The cast table, pinned so a re-pointing is a diff the
        // reviewer sees, never a silent drift.
        let table: Vec<&str> = reg.iter().map(|l| l.host.name).collect();
        assert_eq!(
            table,
            vec![
                "Betsy", "Sable", "Vega", "Mireille", "Vigil", "Petra", "Wren", "Noor", "Ines",
                "Alba", "Ruth", "Cleo", "Yara", "Mina", "Sana", "Odette", "June",
            ]
        );
    }

    #[test]
    fn original_five_profiles_are_exactly_as_coded() {
        // The five original hosts' profiles are canon (CAST.md
        // quotes them from the code); the completion pass must
        // never drift them.
        let reg = registry();
        let by_name = |n: &str| reg.iter().find(|l| l.host.name == n).unwrap().host.profile;
        assert_eq!(by_name("Betsy"), SensitivityProfile::default());
        assert_eq!(by_name("Sable"), SensitivityProfile::high());
        assert_eq!(by_name("Vega"), SensitivityProfile::low());
        assert_eq!(by_name("Mireille"), mireille_profile());
        assert_eq!(by_name("Vigil"), vigil_profile());
    }

    #[test]
    fn descriptor_lookup_matches_the_registry() {
        for l in registry() {
            assert_eq!(descriptor(l.track, l.id), l);
        }
    }

    #[test]
    fn level_trait_exposes_the_descriptor() {
        let level = MilkingLevel::new();
        assert_eq!(level.descriptor().id, 1);
        assert!(level.descriptor().built);
    }
}
