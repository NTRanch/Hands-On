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
//! (Lessons S1..S8, designed only). Built: P1 and the P4 Loop
//! Studio slice. Everything else is registry data the menu shows
//! and the curriculum designs, and selecting it says so honestly.

use milking_core::sim::SensitivityProfile;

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
}

/// Which curriculum track a level belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Track {
    /// The Playroom track: game systems and deterministic
    /// animation, taught by playing them (P1..P9).
    Playroom,
    /// The Study: Rust mastery — you are summoned for a lesson
    /// and the compiler corrects you at the desk (S1..S8).
    /// Codified; designed only in this pass.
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
    /// Whether an engine exists yet. P1 and the P4 slice only.
    pub built: bool,
}

/// A level the framework can host. Built levels implement this;
/// designed levels are registry data until their engine lands.
pub trait Level {
    /// The level's static descriptor.
    fn descriptor(&self) -> &LevelDescriptor;
}

/// Mireille's profile (P4's host).
fn mireille_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.4,
        threshold: 65.0,
        reservoir_capacity: 140.0,
        reservoir_rate: 0.45,
        refractory_ticks: 240,
    }
}

/// Vigil's profile (P5's host).
fn vigil_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.9,
        threshold: 85.0,
        reservoir_capacity: 260.0,
        reservoir_rate: 0.6,
        refractory_ticks: 360,
    }
}

/// Petra's profile (P6's host; CAST sketch, Owner-approved
/// 2026-12-07 — see the cast review pack).
fn petra_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.0,
        threshold: 88.0,
        reservoir_capacity: 150.0,
        reservoir_rate: 0.35,
        refractory_ticks: 420,
    }
}

/// Wren's profile (P7's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn wren_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 2.2,
        threshold: 55.0,
        reservoir_capacity: 220.0,
        reservoir_rate: 0.8,
        refractory_ticks: 180,
    }
}

/// Noor's profile (P8's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn noor_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.0,
        threshold: 70.0,
        reservoir_capacity: 340.0,
        reservoir_rate: 0.5,
        refractory_ticks: 300,
    }
}

/// Ines's profile (P9's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn ines_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.5,
        threshold: 95.0,
        reservoir_capacity: 480.0,
        reservoir_rate: 0.85,
        refractory_ticks: 480,
    }
}

/// Alba's profile (S1's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn alba_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.8,
        threshold: 68.0,
        reservoir_capacity: 160.0,
        reservoir_rate: 0.4,
        refractory_ticks: 200,
    }
}

/// Ruth's profile (S2's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn ruth_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.4,
        threshold: 99.0,
        reservoir_capacity: 220.0,
        reservoir_rate: 0.15,
        refractory_ticks: 600,
    }
}

/// Cleo's profile (S3's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn cleo_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.0,
        threshold: 70.0,
        reservoir_capacity: 220.0,
        reservoir_rate: 0.55,
        refractory_ticks: 240,
    }
}

/// Yara's profile (S4's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn yara_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.0,
        threshold: 78.0,
        reservoir_capacity: 240.0,
        reservoir_rate: 0.5,
        refractory_ticks: 360,
    }
}

/// Mina's profile (S5's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn mina_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.2,
        threshold: 90.0,
        reservoir_capacity: 120.0,
        reservoir_rate: 0.55,
        refractory_ticks: 540,
    }
}

/// Sana's profile (S6's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn sana_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.6,
        threshold: 68.0,
        reservoir_capacity: 220.0,
        reservoir_rate: 0.55,
        refractory_ticks: 300,
    }
}

/// Odette's profile (S7's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn odette_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 1.3,
        threshold: 72.0,
        reservoir_capacity: 220.0,
        reservoir_rate: 0.55,
        refractory_ticks: 360,
    }
}

/// June's profile (S8's host; CAST sketch, Owner-approved
/// 2026-12-07).
fn june_profile() -> SensitivityProfile {
    SensitivityProfile {
        gain: 0.6,
        threshold: 92.0,
        reservoir_capacity: 380.0,
        reservoir_rate: 0.7,
        refractory_ticks: 600,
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
/// folded in by Amendment 8). Each level is hosted by its CAST.md
/// host of record (wired 2026-12-07, tranche T2); a host always
/// carries the same profile wherever she appears.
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
            },
            built: false,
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
            },
            built: false,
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
            },
            built: false,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 6,
            title: "Format Border — moc3 V3_0 Export & the Loss Report",
            source_system: "Lumen moc3 exporter: EXACT / LOSSY / NO-MAP mapping classes",
            host: HostGirl {
                name: "Petra",
                sketch: "border inspector of formats; nothing crosses without a class — correctness warms her slowly, sloppiness not at all",
                profile: petra_profile(),
            },
            built: false,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 7,
            title: "Sprite & GIF Bake — Frames That Loop",
            source_system: "Lumen sprite baker: frame selection, closure across the bake",
            host: HostGirl {
                name: "Wren",
                sketch: "frame tender of the bakehouse-darkroom; heats fast, and the level keeps holding her at the edge anyway",
                profile: wren_profile(),
            },
            built: false,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 8,
            title: "Funscript Timeline — Motion Becomes Touch",
            source_system: "Lumen funscript writer · torogao-haptics player",
            host: HostGirl {
                name: "Noor",
                sketch: "the booth's timeline percussionist; turns motion curves into touch — steady, deep, no shortcuts",
                profile: noor_profile(),
            },
            built: false,
        },
        LevelDescriptor {
            track: Track::Playroom,
            id: 9,
            title: "The Third Dimension — GLB & Renders of the 3D",
            source_system: "Lumen 3D route: GLB export, deterministic renders (DESIGNED ONLY)",
            host: HostGirl {
                name: "Ines",
                sketch: "a sculptor's model who holds poses for the orbiting camera; a long posed build, a still recovery",
                profile: ines_profile(),
            },
            built: false,
        },
    ]
}

/// The Study (Amendment 8): Rust mastery as Lessons S1..S8,
/// codified as first-class registry entries and shown in the
/// menu as locked/designed. NONE are built in this pass — the
/// designs, chapter maps, and Torogao use cases live in
/// CURRICULUM.md. The framing: you are summoned to the Study for
/// a lesson; the compiler corrects you at the desk. Each lesson
/// is hosted by its CAST.md host of record (wired 2026-12-07,
/// tranche T2); each lesson's feedback runs on her profile.
#[must_use]
pub fn study_levels() -> Vec<LevelDescriptor> {
    let alba = HostGirl {
        name: "Alba",
        sketch: "the Study's puppet-keeper; tends the jointed puppet the parsing lessons are practiced on — she responds more than she stores",
        profile: alba_profile(),
    };
    let ruth = HostGirl {
        name: "Ruth",
        sketch: "the Study's terms-keeper; drafts the contracts the desk runs on — almost nothing stores except exact correctness, filed clause by clause",
        profile: ruth_profile(),
    };
    let cleo = HostGirl {
        name: "Cleo",
        sketch: "the Study's timekeeper; keeps the tick the whole house runs on — off-beat stimulation simply does not store",
        profile: cleo_profile(),
    };
    let yara = HostGirl {
        name: "Yara",
        sketch: "the Study's frame-keeper; carries the gilt frame — the render target — and every resource in it, in protocol order",
        profile: yara_profile(),
    };
    let mina = HostGirl {
        name: "Mina",
        sketch: "queue mistress of the Study's router annex; her reservoir is bounded hard, insisted on — unbounded storage is how routers and girls both get hurt",
        profile: mina_profile(),
    };
    let sana = HostGirl {
        name: "Sana",
        sketch: "the Study's correspondence keeper; every request crosses her desk — a reservoir that fills per well-formed request, and malformed ones store nothing",
        profile: sana_profile(),
    };
    let odette = HostGirl {
        name: "Odette",
        sketch: "the watcher in the booth; tracks the performer through the glass and calls every state",
        profile: odette_profile(),
    };
    let june = HostGirl {
        name: "June",
        sketch: "the Study's aftercare keeper, in whose room every sitting ends; she is, by design, the descent",
        profile: june_profile(),
    };
    vec![
        LevelDescriptor {
            track: Track::Study,
            id: 1,
            title: "Own the Puppet — Ownership, Borrowing, Lifetimes",
            source_system: "Rust Book ch. 4, 5, 6, 10 · torogao-format parsing",
            host: alba,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 2,
            title: "Fail Closed — Typed Errors & Contracts",
            source_system: "Rust Book ch. 9, 10 · moc3 importer/exporter gates",
            host: ruth,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 3,
            title: "The Accumulator — Fixed-Step Engine Arithmetic",
            source_system: "Rust Book ch. 3, 13 · torogao-engine fixed step",
            host: cleo,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 4,
            title: "Hold the Frame — Renderer Resource Ownership",
            source_system: "Rust Book ch. 15, 16 · winit/wgpu/egui renderer",
            host: yara,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 5,
            title: "Bounded Queues — The Haptics Router",
            source_system: "Rust Book ch. 10, 16, 19 · torogao-haptics router",
            host: mina,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 6,
            title: "Async Borders — MCP + A2A Surfaces",
            source_system: "Rust Book ch. 17 · MCP/A2A schema discipline",
            host: sana,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 7,
            title: "Track the Performer — State Machines & Calibration",
            source_system: "Rust Book ch. 6, 19 · live mode tracking/interop",
            host: odette,
            built: false,
        },
        LevelDescriptor {
            track: Track::Study,
            id: 8,
            title: "Aftercare — Tests, Review & the Gate Suite",
            source_system: "Rust Book ch. 11 · the capstone: verification after the intensity",
            host: june,
            built: false,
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
    fn playroom_track_is_one_sequence_of_nine_with_two_built() {
        let reg = playroom_levels();
        assert_eq!(reg.len(), 9);
        assert_eq!(reg.iter().filter(|l| l.built).count(), 2);
        assert_eq!(reg[0].host.name, "Betsy");
        assert!(reg[0].built, "P1 is playable");
        assert!(reg[3].built, "P4 Loop Studio's slice is playable");
        assert!(reg.iter().all(|l| l.track == Track::Playroom));
        assert!(
            reg.iter().enumerate().all(|(i, l)| l.id as usize == i + 1),
            "Playroom ids are a single sequence P1..P9"
        );
    }

    #[test]
    fn study_track_is_codified_but_nothing_is_built() {
        let study = study_levels();
        assert_eq!(study.len(), 8);
        assert!(study.iter().all(|l| l.track == Track::Study && !l.built));
        assert_eq!(
            study[7].title, "Aftercare — Tests, Review & the Gate Suite",
            "S8 stays the Aftercare capstone"
        );
        assert_eq!(study[7].host.name, "June", "S8 is June's room");
    }

    #[test]
    fn each_study_host_has_one_consistent_distinct_profile() {
        // The Study's eight hosts are distinct girls (CAST.md);
        // the invariant is one profile per host, distinct per
        // host — the Study twin of the Playroom invariant.
        let study = study_levels();
        let mut hosts: Vec<(&str, SensitivityProfile)> = Vec::new();
        for l in &study {
            if let Some((_, p)) = hosts.iter().find(|(n, _)| *n == l.host.name) {
                assert_eq!(*p, l.host.profile, "{} changed profile", l.host.name);
            } else {
                assert!(
                    hosts.iter().all(|(_, p)| *p != l.host.profile),
                    "{}'s profile collides with another host's",
                    l.host.name
                );
                hosts.push((l.host.name, l.host.profile));
            }
        }
        assert_eq!(hosts.len(), 8);
    }

    #[test]
    fn registry_hosts_match_cast_with_all_profiles_distinct() {
        // CAST.md parity at the value level (tranche T2): all 17
        // registry hosts are distinct girls and no two profiles
        // in the registry are equal.
        let reg = registry();
        let mut names: Vec<&str> = Vec::new();
        let mut profiles: Vec<SensitivityProfile> = Vec::new();
        for l in &reg {
            assert!(
                !names.contains(&l.host.name),
                "{} hosts more than one level",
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
    }

    #[test]
    fn registry_covers_both_tracks() {
        assert_eq!(registry().len(), 17);
    }

    #[test]
    fn each_playroom_host_has_one_consistent_distinct_profile() {
        // Hosts repeat across levels after the merge; the
        // invariant is one profile per host, distinct per host.
        let reg = playroom_levels();
        let mut hosts: Vec<(&str, SensitivityProfile)> = Vec::new();
        for l in &reg {
            if let Some((_, p)) = hosts.iter().find(|(n, _)| *n == l.host.name) {
                assert_eq!(*p, l.host.profile, "{} changed profile", l.host.name);
            } else {
                assert!(
                    hosts.iter().all(|(_, p)| *p != l.host.profile),
                    "{}'s profile collides with another host's",
                    l.host.name
                );
                hosts.push((l.host.name, l.host.profile));
            }
        }
        assert_eq!(hosts.len(), 9);
    }

    #[test]
    fn level_trait_exposes_the_descriptor() {
        let level = MilkingLevel::new();
        assert_eq!(level.descriptor().id, 1);
        assert!(level.descriptor().built);
    }
}
