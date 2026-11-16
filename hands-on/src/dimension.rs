//! P9 — The Third Dimension: the codified exercise.
//!
//! The curriculum designs this level **codified, with no
//! engine work in this pass** (CURRICULUM P9): what is built
//! here is the exercise's contract surface — the GLB export
//! record, the House Cel toon-shading material spec, and the
//! twin-run determinism gate over five angle render
//! manifests. The GLB/render engine itself is lumen's lane
//! (a named sub-deliverable, flagged at delivery); this
//! module renders nothing and pretends to render nothing —
//! it codifies what a lawful export and a deterministic
//! render manifest *are*, and grades the player on them.
//!
//! The estate's ruled route is renders-of-the-3D (2D emitted
//! from 3D, never an independent 2D projection). In 3D the
//! style lanes become material/shading specs: House Cel is a
//! toon-shading contract — [`TOON_BANDS`] bands, a geometry
//! outline, toon shading (not PBR) — and the eye rule
//! survives as geometry + texture, not pixels: heart-shaped
//! pupil geometry, iris texture at its natural colour. The
//! export refuses, typed and named, any spec that breaks the
//! contract. A lawful export then faces the determinism
//! gate: five angle manifests, each rendered (as a manifest
//! record) twice from the same seed — twin-run hashes must
//! match, or the route is not the estate's route.

use crate::exercise::{Exercise, ExerciseCommand, Feeder, fnv1a};
use crate::level::LevelDescriptor;

/// The scene's named seed — determinism starts at a name.
pub const SEED: &str = "ines-scene-a1";
/// The House Cel toon contract's band count.
pub const TOON_BANDS: u8 = 3;
/// The five render angles of the manifest set.
pub const ANGLES: [&str; 5] = [
    "front",
    "three-quarter left",
    "profile left",
    "three-quarter right",
    "back",
];

/// The material/shading spec the player assembles. Every
/// field starts unset; the export judges the assembled spec
/// against the House Cel toon contract.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShadingSpec {
    /// Toon shading chosen (House Cel) vs PBR.
    pub toon: Option<bool>,
    /// Toon band count.
    pub bands: Option<u8>,
    /// Geometry outline enabled.
    pub outline: Option<bool>,
    /// Pupil geometry is heart-shaped.
    pub heart_pupil: Option<bool>,
    /// Iris texture keeps its natural colour.
    pub natural_iris: Option<bool>,
}

impl ShadingSpec {
    /// The contract breaches in this spec, named — an empty
    /// list is a lawful House Cel spec. Unset is a breach:
    /// the contract is chosen, never defaulted into.
    #[must_use]
    pub fn breaches(&self) -> Vec<String> {
        let mut out = Vec::new();
        match self.toon {
            Some(true) => {}
            Some(false) => {
                out.push("shading is PBR — House Cel in 3D is a toon-shading contract".to_string())
            }
            None => out.push("shading unchosen — the lane names its shading".to_string()),
        }
        match self.bands {
            Some(TOON_BANDS) => {}
            Some(n) => out.push(format!(
                "toon bands {n} — the House Cel contract is {TOON_BANDS} bands"
            )),
            None => out.push("toon bands unchosen".to_string()),
        }
        match self.outline {
            Some(true) => {}
            Some(false) => out.push(
                "geometry outline off — the cel edge is geometry in 3D, not a post pass"
                    .to_string(),
            ),
            None => out.push("geometry outline unchosen".to_string()),
        }
        match self.heart_pupil {
            Some(true) => {}
            Some(false) => out.push(
                "pupil geometry is round — the eye rule survives as geometry: heart pupils"
                    .to_string(),
            ),
            None => out.push("pupil geometry unchosen — the eye rule is geometry here".to_string()),
        }
        match self.natural_iris {
            Some(true) => {}
            Some(false) => out.push(
                "iris texture tinted — the eye rule keeps the iris at its natural colour"
                    .to_string(),
            ),
            None => out.push("iris texture unchosen".to_string()),
        }
        out
    }

    /// The spec's canonical text — hashed into every render
    /// manifest, so a spec change is a manifest change.
    #[must_use]
    pub fn canonical(&self) -> String {
        format!(
            "shading={} bands={} outline={} pupil={} iris={}",
            if self.toon == Some(true) {
                "toon"
            } else {
                "other"
            },
            self.bands.unwrap_or(0),
            if self.outline == Some(true) {
                "geometry"
            } else {
                "off"
            },
            if self.heart_pupil == Some(true) {
                "heart"
            } else {
                "other"
            },
            if self.natural_iris == Some(true) {
                "natural"
            } else {
                "other"
            },
        )
    }
}

/// One angle's render manifest: the deterministic record of
/// a render that the twin-run gate compares.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderManifest {
    /// The angle rendered.
    pub angle: &'static str,
    /// FNV-1a over (seed, angle, spec) — the manifest's hash.
    pub hash: u64,
}

/// Build the five manifests for a spec. Pure: same seed,
/// same spec, same manifests — the twin-run's whole claim.
#[must_use]
pub fn render_manifests(spec: &ShadingSpec) -> Vec<RenderManifest> {
    ANGLES
        .iter()
        .map(|angle| {
            let bytes = format!("{SEED}|{angle}|{}", spec.canonical());
            RenderManifest {
                angle,
                hash: fnv1a(bytes.as_bytes()),
            }
        })
        .collect()
}

/// P9 as an [`Exercise`]: assemble the toon spec, export the
/// GLB record, pass the five-angle twin-run gate.
pub struct ThirdDimension {
    descriptor: LevelDescriptor,
    feeder: Feeder,
    spec: ShadingSpec,
    /// The exported record's hash, once exported.
    exported: Option<u64>,
    /// The twin-run gate passed over all five angles.
    rendered: bool,
    /// The passing render already fed its successes.
    fed_pass: bool,
}

impl ThirdDimension {
    #[must_use]
    pub fn new() -> Self {
        let descriptor = crate::level::descriptor(crate::level::Track::Playroom, 9);
        Self {
            feeder: Feeder::new(descriptor.host),
            descriptor,
            spec: ShadingSpec::default(),
            exported: None,
            rendered: false,
            fed_pass: false,
        }
    }

    fn export(&mut self) -> String {
        let breaches = self.spec.breaches();
        if !breaches.is_empty() {
            self.feeder.failure();
            return format!(
                "EXPORT REFUSED (typed): {} — the GLB record is not written.",
                breaches.join("; ")
            );
        }
        let record = format!(
            "glb-export seed={SEED} route=renders-of-3d spec=[{}] angles={}",
            self.spec.canonical(),
            ANGLES.len()
        );
        let hash = fnv1a(record.as_bytes());
        self.exported = Some(hash);
        format!(
            "EXPORTED: the GLB record is written (hash {hash:016x}) — renders-of-3D route, \
             seed {SEED}, House Cel toon spec lawful."
        )
    }

    fn run_render(&mut self) -> String {
        if self.exported.is_none() {
            return "nothing to render — the export writes the record the manifests \
                    render from."
                .to_string();
        }
        let a = render_manifests(&self.spec);
        let b = render_manifests(&self.spec);
        let mut lines = Vec::new();
        let mut all_identical = true;
        for (x, y) in a.iter().zip(b.iter()) {
            let identical = x.hash == y.hash;
            all_identical &= identical;
            lines.push(format!(
                "  angle {:<18} twin hashes {:016x} / {:016x} {}",
                x.angle,
                x.hash,
                y.hash,
                if identical {
                    "identical ✓"
                } else {
                    "DIVERGED ✗"
                }
            ));
        }
        if all_identical {
            self.rendered = true;
            if !self.fed_pass {
                self.fed_pass = true;
                self.feeder.success();
                self.feeder.success();
            }
            lines.push(
                "TWIN-RUN GATE: PASS — the same scene, the same seed, five angles, \
                 byte-identical manifests. Ines signs the route."
                    .to_string(),
            );
        } else {
            self.feeder.failure();
            lines.push("TWIN-RUN GATE: FAIL — the route is not deterministic.".to_string());
        }
        lines.join("\n")
    }
}

impl Default for ThirdDimension {
    fn default() -> Self {
        Self::new()
    }
}

const COMMANDS: &[ExerciseCommand] = &[
    ExerciseCommand {
        verb: "shading",
        label: "Shading",
        args: "<toon|pbr>",
    },
    ExerciseCommand {
        verb: "bands",
        label: "Toon bands",
        args: "<n>",
    },
    ExerciseCommand {
        verb: "outline",
        label: "Geometry outline",
        args: "<on|off>",
    },
    ExerciseCommand {
        verb: "pupil",
        label: "Pupil geometry",
        args: "<heart|round>",
    },
    ExerciseCommand {
        verb: "iris",
        label: "Iris texture",
        args: "<natural|tinted>",
    },
    ExerciseCommand {
        verb: "export",
        label: "Export the GLB record",
        args: "",
    },
    ExerciseCommand {
        verb: "render",
        label: "Twin-run the manifests",
        args: "",
    },
    ExerciseCommand {
        verb: "reset",
        label: "Reset",
        args: "",
    },
];

impl Exercise for ThirdDimension {
    fn descriptor(&self) -> &LevelDescriptor {
        &self.descriptor
    }

    fn commands(&self) -> &'static [ExerciseCommand] {
        COMMANDS
    }

    fn render(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "P9 — {} · host {} ({})\n",
            self.descriptor.title, self.descriptor.host.name, self.descriptor.host.sketch
        ));
        out.push_str(&format!(
            "the codified exercise: a GLB export record + the House Cel toon spec + the \
             five-angle twin-run gate. seed {SEED} · spec: {}\n",
            self.spec.canonical()
        ));
        match self.exported {
            Some(h) => out.push_str(&format!("export record: written (hash {h:016x})\n")),
            None => out.push_str("export record: not written\n"),
        }
        let breaches = self.spec.breaches();
        if breaches.is_empty() {
            out.push_str("spec: lawful House Cel toon contract ✓\n");
        } else {
            out.push_str(&format!("spec breaches: {}\n", breaches.join("; ")));
        }
        out.push_str(&self.feeder.render());
        out
    }

    fn apply(&mut self, verb: &str, args: &[&str]) -> String {
        // A spec change after export un-writes the record: the
        // manifests render the exported spec, not a later one.
        let spec_changed = |ex: &mut Self| {
            ex.exported = None;
            ex.rendered = false;
        };
        match verb {
            "shading" => {
                self.spec.toon = match args.first().copied() {
                    Some("toon") => Some(true),
                    Some("pbr") => Some(false),
                    _ => return "usage: shading <toon|pbr>".to_string(),
                };
                spec_changed(self);
                format!("shading: {}", args[0])
            }
            "bands" => {
                let Some(n) = args.first().and_then(|a| a.parse::<u8>().ok()) else {
                    return "usage: bands <n>".to_string();
                };
                self.spec.bands = Some(n);
                spec_changed(self);
                format!("toon bands: {n}")
            }
            "outline" => {
                self.spec.outline = match args.first().copied() {
                    Some("on") => Some(true),
                    Some("off") => Some(false),
                    _ => return "usage: outline <on|off>".to_string(),
                };
                spec_changed(self);
                format!("geometry outline: {}", args[0])
            }
            "pupil" => {
                self.spec.heart_pupil = match args.first().copied() {
                    Some("heart") => Some(true),
                    Some("round") => Some(false),
                    _ => return "usage: pupil <heart|round>".to_string(),
                };
                spec_changed(self);
                format!("pupil geometry: {}", args[0])
            }
            "iris" => {
                self.spec.natural_iris = match args.first().copied() {
                    Some("natural") => Some(true),
                    Some("tinted") => Some(false),
                    _ => return "usage: iris <natural|tinted>".to_string(),
                };
                spec_changed(self);
                format!("iris texture: {}", args[0])
            }
            "export" => self.export(),
            "render" => self.run_render(),
            "reset" => {
                *self = Self::new();
                "the scene resets: spec unassembled, record unwritten.".to_string()
            }
            _ => format!(
                "unknown verb '{verb}' — shading, bands, outline, pupil, iris, export, \
                 render, reset."
            ),
        }
    }

    fn passed(&self) -> bool {
        self.exported.is_some() && self.rendered
    }

    fn solve(&mut self) -> String {
        let mut out = String::new();
        for (verb, arg) in [
            ("shading", "toon"),
            ("bands", "3"),
            ("outline", "on"),
            ("pupil", "heart"),
            ("iris", "natural"),
        ] {
            out.push_str(&self.apply(verb, &[arg]));
            out.push('\n');
        }
        out.push_str(&self.export());
        out.push('\n');
        out.push_str(&self.run_render());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lawful() -> ShadingSpec {
        ShadingSpec {
            toon: Some(true),
            bands: Some(TOON_BANDS),
            outline: Some(true),
            heart_pupil: Some(true),
            natural_iris: Some(true),
        }
    }

    #[test]
    fn the_lawful_spec_has_no_breaches_and_the_unset_spec_has_five() {
        assert!(lawful().breaches().is_empty());
        assert_eq!(ShadingSpec::default().breaches().len(), 5);
    }

    #[test]
    fn every_single_breach_is_named() {
        for (spec, needle) in [
            (
                ShadingSpec {
                    toon: Some(false),
                    ..lawful()
                },
                "toon-shading contract",
            ),
            (
                ShadingSpec {
                    bands: Some(2),
                    ..lawful()
                },
                "3 bands",
            ),
            (
                ShadingSpec {
                    outline: Some(false),
                    ..lawful()
                },
                "geometry outline off",
            ),
            (
                ShadingSpec {
                    heart_pupil: Some(false),
                    ..lawful()
                },
                "heart pupils",
            ),
            (
                ShadingSpec {
                    natural_iris: Some(false),
                    ..lawful()
                },
                "natural colour",
            ),
        ] {
            let breaches = spec.breaches();
            assert_eq!(breaches.len(), 1, "{breaches:?}");
            assert!(breaches[0].contains(needle), "{breaches:?}");
        }
    }

    #[test]
    fn manifests_are_twin_identical_and_spec_sensitive() {
        let a = render_manifests(&lawful());
        let b = render_manifests(&lawful());
        assert_eq!(a, b);
        assert_eq!(a.len(), 5);
        let other = ShadingSpec {
            bands: Some(4),
            ..lawful()
        };
        assert_ne!(
            a,
            render_manifests(&other),
            "a spec change is a manifest change"
        );
    }

    #[test]
    fn solve_exports_and_passes_the_twin_run() {
        let mut ex = ThirdDimension::new();
        let out = ex.solve();
        assert!(ex.passed(), "{out}");
        assert!(out.contains("TWIN-RUN GATE: PASS"), "{out}");
    }

    #[test]
    fn an_unlawful_export_is_refused_typed() {
        let mut ex = ThirdDimension::new();
        let out = ex.export();
        assert!(out.contains("EXPORT REFUSED (typed)"), "{out}");
        assert!(!ex.passed());
    }

    #[test]
    fn a_spec_change_after_export_unwrites_the_record() {
        let mut ex = ThirdDimension::new();
        let _ = ex.solve();
        assert!(ex.passed());
        let _ = ex.apply("bands", &["4"]);
        assert!(!ex.passed(), "the manifests render the exported spec only");
    }
}
