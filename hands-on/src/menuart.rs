//! menuart — part sets, atlases, and CPU composition for the
//! animated menu (DESIGN §5.3/§5.4, DP-3).
//!
//! A host is menu-animatable exactly when she has a part set
//! here: layered parts with named pivots plus an authored
//! expression set (the trial's §7 minimum). E1 ships one set —
//! Betsy's, repackaged from `codeanim-trial/parts/` with zero
//! new generations; her trial parameters are the evaluator's
//! oracle. Hosts without a set are reported as such, in data,
//! never silently (the pilot's rows keep the list presentation
//! for them; G7's no-mixed-menu rule binds landings, not this
//! proof build).
//!
//! This module owns: the part table (draw order, embedded
//! bytes), Betsy's idle evaluation (her record's fence-lean
//! breathing, scripted by CAST.md and parameterised by the
//! trial), atlas packing (parts trimmed to their alpha
//! bounding boxes, shelf-packed), a deterministic CPU
//! compositor (the TUI's renderer and the gates' frame-hash
//! source), and the terminal half-block panel.

use std::f64::consts::PI;
use std::sync::OnceLock;

use image::GenericImage as _;

use crate::codeanim::{Affine, FrameSpec, LayerPose, SpringTable, beat_s, expr_weights};

/// Stage canvas width in pixels (= stage units at rest).
pub const STAGE_PX_W: u32 = 800;
/// Stage canvas height in pixels.
pub const STAGE_PX_H: u32 = 520;
/// The full stage as a crop `(x, y, w, h)` in stage units.
pub const STAGE_CROP: [f64; 4] = [0.0, 0.0, 800.0, 520.0];
/// Betsy's bust crop in stage units: her front-view head,
/// shoulders, and the hearts field above her.
pub const BETSY_BUST_CROP: [f64; 4] = [480.0, 110.0, 240.0, 230.0];
/// The TUI panel's crop: Betsy's front figure, full height.
pub const TUI_PANEL_CROP: [u32; 4] = [440, 60, 360, 460];
/// TUI panel width in terminal cells.
pub const TUI_PANEL_COLS: usize = 76;
/// TUI panel height in terminal cells.
pub const TUI_PANEL_ROWS: usize = 28;
/// Atlas edge cap in pixels (DESIGN §5.3: ≤ 2048×2048).
pub const ATLAS_MAX_DIM: u32 = 2048;
/// The menu's texture residency cap on Android (DESIGN §5.3).
pub const RESIDENCY_CAP_BYTES: usize = 32 * 1024 * 1024;

// Part indices in draw order (the trial's LAYER_ORDER, sky
// first). Face layers sit above the head base, as authored.
const SKY: usize = 0;
const BG: usize = 1;
const REAR_BODY: usize = 2;
const REAR_TAIL: usize = 3;
const BUCKET: usize = 4;
const FRONT_OUTFIT: usize = 5;
const CHEST: usize = 6;
const HAND_L: usize = 7;
const HAND_R: usize = 8;
const HEAD_BASE: usize = 9;
const HEAD_HAIR: usize = 10;
const FACE_BLUSH: usize = 11;
const FACE_EYES_OPEN: usize = 12;
const FACE_EYES_HALF: usize = 13;
const FACE_EYES_UP: usize = 14;
const FACE_EYES_MELT: usize = 15;
const FACE_SPARKLES: usize = 16;
const FACE_MOUTH_SMILE: usize = 17;
const FACE_MOUTH_OPEN: usize = 18;
const FACE_HEARTS: usize = 19;

/// Every layer of the stage figure, in draw order.
pub const BETSY_STAGE_LAYERS: [usize; 20] = [
    SKY,
    BG,
    REAR_BODY,
    REAR_TAIL,
    BUCKET,
    FRONT_OUTFIT,
    CHEST,
    HAND_L,
    HAND_R,
    HEAD_BASE,
    HEAD_HAIR,
    FACE_BLUSH,
    FACE_EYES_OPEN,
    FACE_EYES_HALF,
    FACE_EYES_UP,
    FACE_EYES_MELT,
    FACE_SPARKLES,
    FACE_MOUTH_SMILE,
    FACE_MOUTH_OPEN,
    FACE_HEARTS,
];
/// The bust's layers: backdrop, shoulders, and the head stack.
pub const BETSY_BUST_LAYERS: &[usize] = &[
    SKY,
    BG,
    FRONT_OUTFIT,
    CHEST,
    HEAD_BASE,
    HEAD_HAIR,
    FACE_BLUSH,
    FACE_EYES_OPEN,
    FACE_EYES_HALF,
    FACE_EYES_UP,
    FACE_EYES_MELT,
    FACE_SPARKLES,
    FACE_MOUTH_SMILE,
    FACE_MOUTH_OPEN,
    FACE_HEARTS,
];

/// One part of a host's set: its name and its embedded PNG
/// (the trial's raster layer, full-canvas 800×520).
pub struct PartDef {
    /// Layer name, as in the trial's `parts/` directory.
    pub name: &'static str,
    /// Embedded PNG bytes.
    pub bytes: &'static [u8],
}

macro_rules! part {
    ($name:literal, $file:literal) => {
        PartDef {
            name: $name,
            bytes: include_bytes!(concat!("../assets/betsy/", $file)),
        }
    };
}

/// Betsy's part table, in draw order — the trial's twenty
/// layers, repackaged unchanged (0 new generations).
pub const BETSY_PARTS: [PartDef; 20] = [
    part!("sky", "sky.png"),
    part!("bg", "bg.png"),
    part!("rear_body", "rear_body.png"),
    part!("rear_tail", "rear_tail.png"),
    part!("bucket", "bucket.png"),
    part!("front_outfit", "front_outfit.png"),
    part!("chest", "chest.png"),
    part!("handL", "handL.png"),
    part!("handR", "handR.png"),
    part!("head_base", "head_base.png"),
    part!("head_hair", "head_hair.png"),
    part!("face_blush", "face_blush.png"),
    part!("face_eyes_open", "face_eyes_open.png"),
    part!("face_eyes_half", "face_eyes_half.png"),
    part!("face_eyes_up", "face_eyes_up.png"),
    part!("face_eyes_melt", "face_eyes_melt.png"),
    part!("face_sparkles", "face_sparkles.png"),
    part!("face_mouth_smile", "face_mouth_smile.png"),
    part!("face_mouth_open", "face_mouth_open.png"),
    part!("face_hearts", "face_hearts.png"),
];

/// Whether a host has a menu part set, by host name. Data,
/// not silence: the menu and the gates both read this.
#[must_use]
pub fn part_set_for(host_name: &str) -> Option<&'static [PartDef]> {
    match host_name {
        "Betsy" => Some(&BETSY_PARTS),
        _ => None,
    }
}

// ---------------------------------------------------------------- Betsy's idle

/// Betsy's tail spring table (trial idle: k 55, c 6.5, drive
/// 6°·sin(2πt/2 + 0.9) at a 2 s period), built once.
fn tail_table() -> &'static SpringTable {
    static TABLE: OnceLock<SpringTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        SpringTable::new(55.0, 6.5, 2.0, |t| 6.0 * (2.0 * PI * t / 2.0 + 0.9).sin())
    })
}

/// The blink depth at loop time `t` (seconds, folded into the
/// 4 s idle loop): the trial's two scheduled blinks — frames
/// 20–25 and 50–55 at 16 fps, a `sin(πu)` profile with the
/// half-lid layer as the lid.
fn blink_at(t: f64) -> f64 {
    let local = t.rem_euclid(4.0);
    let mut blink = 0.0_f64;
    for start in [1.25, 3.125] {
        if (start..start + 0.375).contains(&local) {
            blink = blink.max((PI * (local - start) / 0.375).sin());
        }
    }
    blink
}

/// Evaluate Betsy's idle at an anim tick — a pure function of
/// `tick`, the reaction beat's phase, and the motion
/// amplitude.
///
/// The motion is the trial's `motion_idle`, term for term:
/// breath (2.2 px bob, 0.6% scale, chest micro-scale
/// phase-offset π/2), two scheduled blinks (depth 0.92), look
/// drift (±2 px gaze, head follows at 0.8 px), hair sway
/// phase-lagged −0.7 rad, tail on its spring. The beat adds
/// the trial climb's posture terms at ladder position `s`
/// (head tilt −0.85°/s about the neck pivot, head lift
/// −1.6 px/s, chest fullness +1.2%/s, hair +0.5°/s) and
/// excites the tail spring's swing while `s` rides the
/// envelope.
///
/// `amp` is the reduced-motion law (DESIGN §3.5): it scales
/// every deviation from rest, so `amp = 0` yields her
/// authored neutral at any tick — semantically complete,
/// fully readable. The beat is juice and is suppressed by
/// the caller passing `None` under reduced motion.
#[must_use]
pub fn betsy_idle(tick: u64, beat_phase_s: Option<f64>, amp: f64) -> FrameSpec {
    let t = tick as f64 / crate::codeanim::TICK_HZ as f64;
    let ph = 2.0 * PI * t / 4.0;
    let s = beat_phase_s.map_or(0.0, beat_s);

    let bob = 2.2 * ph.sin() * amp;
    let bs = 1.0 + 0.006 * (ph + PI / 2.0).sin() * amp;
    let chest_scale = 1.0 + 0.010 * (ph + PI / 2.0).sin() * amp + 0.012 * s;
    let blink_depth = 0.92 * blink_at(t) * amp;
    let gaze = (2.0 * (ph + 1.2).sin() * amp, 0.6 * (ph + 1.2).sin() * amp);

    let m_rear = Affine::about_pivot((195.0, 520.0), bs, bs, 0.0, 0.0, bob);
    let m_front = Affine::about_pivot((600.0, 520.0), bs, bs, 0.0, 0.0, bob);
    let m_chest = Affine::about_pivot((600.0, 345.0), chest_scale, chest_scale, 0.0, 0.0, 0.0)
        .compose(m_front);
    // The beat's head posture rides outside the idle's head
    // transform, about the neck pivot (the climb's (600, 302)).
    let m_beat_head = Affine::about_pivot((600.0, 302.0), 1.0, 1.0, -0.85 * s, 0.0, -1.6 * s);
    let m_head = m_beat_head.compose(Affine::about_pivot(
        (600.0, 520.0),
        bs,
        bs,
        0.0,
        0.8 * (ph + 1.2).sin() * amp,
        bob,
    ));
    let m_hair = Affine::about_pivot(
        (600.0, 168.0),
        1.0,
        1.0,
        1.5 * (ph - 0.7).sin() * amp + 0.5 * s,
        0.0,
        0.0,
    )
    .compose(m_head);
    let m_gaze = Affine::translation(gaze.0, gaze.1).compose(m_head);

    // The tail: spring response, plus the beat's excitation —
    // a flourish oscillation that lives and dies with the
    // envelope (zero at both ends by construction).
    let tail_angle = tail_table().at_tick(tick) * amp
        + beat_phase_s.map_or(0.0, |p| 3.0 * s * (2.0 * PI * p / 0.45).sin());
    let m_tail = Affine::about_pivot((262.0, 350.0), 1.0, 1.0, tail_angle, 0.0, 0.0);

    // Face weights: the ladder at the beat's `s`, with the
    // blink transferring open-weight to the lid layer (at
    // s = 0 this is exactly the trial idle's weight table).
    let w = expr_weights(s);
    let eyes_open = w.eyes_open * (1.0 - blink_depth);
    let eyes_half = w.eyes_half + w.eyes_open * blink_depth;

    let mut poses = vec![LayerPose::REST; BETSY_PARTS.len()];
    poses[REAR_BODY] = LayerPose {
        affine: m_rear,
        opacity: 1.0,
    };
    poses[REAR_TAIL] = LayerPose {
        affine: m_tail,
        opacity: 1.0,
    };
    poses[FRONT_OUTFIT] = LayerPose {
        affine: m_front,
        opacity: 1.0,
    };
    poses[CHEST] = LayerPose {
        affine: m_chest,
        opacity: 1.0,
    };
    // The idle authorises no hands (the trial's idle hides
    // them; contact is the milking loop's, out of menu scope).
    poses[HAND_L] = LayerPose::HIDDEN;
    poses[HAND_R] = LayerPose::HIDDEN;
    poses[HEAD_BASE] = LayerPose {
        affine: m_head,
        opacity: 1.0,
    };
    poses[HEAD_HAIR] = LayerPose {
        affine: m_hair,
        opacity: 1.0,
    };
    poses[FACE_BLUSH] = LayerPose {
        affine: m_head,
        opacity: w.blush,
    };
    poses[FACE_EYES_OPEN] = LayerPose {
        affine: m_gaze,
        opacity: eyes_open,
    };
    poses[FACE_EYES_HALF] = LayerPose {
        affine: m_gaze,
        opacity: eyes_half,
    };
    poses[FACE_EYES_UP] = LayerPose {
        affine: m_gaze,
        opacity: w.eyes_up,
    };
    poses[FACE_EYES_MELT] = LayerPose {
        affine: m_gaze,
        opacity: w.eyes_melt,
    };
    poses[FACE_SPARKLES] = LayerPose {
        affine: m_head,
        opacity: w.sparkles,
    };
    poses[FACE_MOUTH_SMILE] = LayerPose {
        affine: m_head,
        opacity: w.mouth_smile,
    };
    poses[FACE_MOUTH_OPEN] = LayerPose {
        affine: m_head,
        opacity: w.mouth_open,
    };
    poses[FACE_HEARTS] = LayerPose {
        affine: m_head,
        opacity: w.hearts,
    };
    FrameSpec { poses }
}

// ---------------------------------------------------------------- atlas

/// Why menu art could not be built.
#[derive(Debug)]
pub enum MenuArtError {
    /// A part's PNG did not decode.
    Decode {
        /// The part that failed.
        part: &'static str,
    },
    /// A part has no visible pixels to trim to.
    EmptyPart {
        /// The part that failed.
        part: &'static str,
    },
    /// The packed atlas exceeds the dimension cap.
    AtlasTooBig {
        /// The height the packing needed.
        needed_height: u32,
    },
}

impl std::fmt::Display for MenuArtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MenuArtError::Decode { part } => write!(f, "part {part}: PNG decode failed"),
            MenuArtError::EmptyPart { part } => {
                write!(f, "part {part}: no visible pixels")
            }
            MenuArtError::AtlasTooBig { needed_height } => {
                write!(
                    f,
                    "atlas needs height {needed_height} > cap {ATLAS_MAX_DIM}"
                )
            }
        }
    }
}

impl std::error::Error for MenuArtError {}

/// One part's place in the atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AtlasPart {
    /// Part name (parallel to the part table).
    pub name: &'static str,
    /// Rectangle in the atlas image: `(x, y, w, h)`.
    pub rect: [u32; 4],
    /// The trimmed part's origin in stage coordinates — where
    /// its top-left pixel sits on the 800×520 canvas.
    pub canvas: [u32; 2],
}

/// A packed atlas: one image holding every part, trimmed.
#[derive(Debug)]
pub struct Atlas {
    /// The atlas image (RGBA).
    pub image: image::RgbaImage,
    /// Per-part placement, parallel to the part table.
    pub parts: Vec<AtlasPart>,
}

impl Atlas {
    /// Decoded texture residency in bytes (`w·h·4`) — the
    /// number the 32 MB Android cap binds.
    #[must_use]
    pub fn residency_bytes(&self) -> usize {
        self.image.width() as usize * self.image.height() as usize * 4
    }
}

/// The alpha bounding box of a decoded part, if it has any
/// visible pixel.
fn alpha_bbox(img: &image::RgbaImage) -> Option<[u32; 4]> {
    let (mut x0, mut y0) = (u32::MAX, u32::MAX);
    let (mut x1, mut y1) = (0_u32, 0_u32);
    for (x, y, px) in img.enumerate_pixels() {
        if px.0[3] > 0 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x0 == u32::MAX {
        None
    } else {
        Some([x0, y0, x1 - x0 + 1, y1 - y0 + 1])
    }
}

/// Build a host's atlas from her part table: decode, trim to
/// alpha bounding boxes, shelf-pack (tallest first) into an
/// image no larger than [`ATLAS_MAX_DIM`] on either axis.
///
/// # Errors
/// [`MenuArtError`] on a decode failure, an empty part, or a
/// packing that exceeds the cap.
pub fn build_atlas(parts: &[PartDef]) -> Result<Atlas, MenuArtError> {
    // Decode + trim.
    let mut trimmed: Vec<(&'static str, [u32; 2], image::RgbaImage)> = Vec::new();
    for def in parts {
        let img = image::load_from_memory(def.bytes)
            .map_err(|_| MenuArtError::Decode { part: def.name })?
            .to_rgba8();
        let [bx, by, bw, bh] =
            alpha_bbox(&img).ok_or(MenuArtError::EmptyPart { part: def.name })?;
        let crop = image::imageops::crop_imm(&img, bx, by, bw, bh).to_image();
        trimmed.push((def.name, [bx, by], crop));
    }
    // Shelf-pack, tallest first.
    let mut order: Vec<usize> = (0..trimmed.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(trimmed[i].2.height()));
    let mut rects: Vec<[u32; 4]> = vec![[0; 4]; trimmed.len()];
    let (mut x, mut y, mut shelf_h, mut used_w) = (0_u32, 0_u32, 0_u32, 0_u32);
    for &i in &order {
        let (w, h) = (trimmed[i].2.width(), trimmed[i].2.height());
        if x + w > ATLAS_MAX_DIM {
            x = 0;
            y += shelf_h;
            shelf_h = 0;
        }
        rects[i] = [x, y, w, h];
        x += w;
        shelf_h = shelf_h.max(h);
        used_w = used_w.max(x);
    }
    let used_h = y + shelf_h;
    if used_h > ATLAS_MAX_DIM {
        return Err(MenuArtError::AtlasTooBig {
            needed_height: used_h,
        });
    }
    let mut image = image::RgbaImage::new(used_w, used_h);
    let mut atlas_parts = Vec::with_capacity(trimmed.len());
    for (i, (name, canvas, crop)) in trimmed.iter().enumerate() {
        // The packer computed these rects inside the image it
        // sized — placement cannot fail; assert the invariant.
        image
            .copy_from(crop, rects[i][0], rects[i][1])
            .expect("packer places every part inside the atlas");
        atlas_parts.push(AtlasPart {
            name,
            rect: rects[i],
            canvas: *canvas,
        });
    }
    Ok(Atlas {
        image,
        parts: atlas_parts,
    })
}

/// Betsy's atlas (her part table, packed).
///
/// # Errors
/// [`MenuArtError`] as [`build_atlas`].
pub fn betsy_atlas() -> Result<Atlas, MenuArtError> {
    build_atlas(&BETSY_PARTS)
}

// ---------------------------------------------------------------- compositor

/// Bilinear sample of the atlas at a continuous position
/// (pixel centres at `i + 0.5`), channels as f32 RGBA.
fn sample_bilinear(img: &image::RgbaImage, x: f64, y: f64) -> [f32; 4] {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let fx = x - 0.5;
    let fy = y - 0.5;
    let x0 = fx.floor() as i64;
    let y0 = fy.floor() as i64;
    let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
    let mut out = [0.0_f32; 4];
    for (dx, wx) in [(0_i64, 1.0 - tx), (1, tx)] {
        for (dy, wy) in [(0_i64, 1.0 - ty), (1, ty)] {
            let px = img.get_pixel(
                (x0 + dx).clamp(0, w - 1) as u32,
                (y0 + dy).clamp(0, h - 1) as u32,
            );
            let weight = wx * wy;
            for (ch, &v) in px.0.iter().enumerate() {
                out[ch] += f32::from(v) * weight;
            }
        }
    }
    out
}

/// Composite a frame over a stage region `(x, y, w, h)`:
/// layers in draw order, each inverse-mapped through its
/// pose's affine, bilinear-sampled, opacity-scaled, and
/// source-over blended. Deterministic by construction — the
/// same atlas + spec always produce the same pixels, which
/// is what the twin-run frame-hash gate hashes.
///
/// Pixel-exact agreement with the trial's PIL renderer is
/// *not* claimed (its resampling is its own); the port's
/// oracle is the trial's parameters and values, and this
/// compositor is the port's own reference rasteriser.
#[must_use]
pub fn compose_region(atlas: &Atlas, spec: &FrameSpec, region: [u32; 4]) -> image::RgbImage {
    let [rx, ry, rw, rh] = region;
    // Canvas: rgb in 0..=255, alpha in 0..=1, both f32.
    let mut canvas = vec![[0.0_f32; 4]; rw as usize * rh as usize];
    for (idx, part) in atlas.parts.iter().enumerate() {
        let pose = spec.poses[idx];
        if pose.opacity <= 0.001 {
            continue;
        }
        let Some(inv) = pose.affine.inverse() else {
            continue;
        };
        let [ax, ay, aw, ah] = part.rect;
        let (ox, oy) = (f64::from(part.canvas[0]), f64::from(part.canvas[1]));
        // Destination bounds: the part's canvas rect, posed,
        // clipped to the region.
        let corners = [
            pose.affine.apply(ox, oy),
            pose.affine.apply(ox + f64::from(aw), oy),
            pose.affine.apply(ox, oy + f64::from(ah)),
            pose.affine.apply(ox + f64::from(aw), oy + f64::from(ah)),
        ];
        let (mut minx, mut miny) = (f64::MAX, f64::MAX);
        let (mut maxx, mut maxy) = (f64::MIN, f64::MIN);
        for (cx, cy) in corners {
            minx = minx.min(cx);
            miny = miny.min(cy);
            maxx = maxx.max(cx);
            maxy = maxy.max(cy);
        }
        let x_lo = ((minx.floor() as i64).max(i64::from(rx)) - i64::from(rx)) as u32;
        let y_lo = ((miny.floor() as i64).max(i64::from(ry)) - i64::from(ry)) as u32;
        let x_hi = (((maxx.ceil() as i64).min(i64::from(rx + rw))) - i64::from(rx)).max(0) as u32;
        let y_hi = (((maxy.ceil() as i64).min(i64::from(ry + rh))) - i64::from(ry)).max(0) as u32;
        for py in y_lo..y_hi.min(rh) {
            for px in x_lo..x_hi.min(rw) {
                let stage_x = f64::from(rx + px) + 0.5;
                let stage_y = f64::from(ry + py) + 0.5;
                let (src_x, src_y) = inv.apply(stage_x, stage_y);
                let (local_x, local_y) = (src_x - ox, src_y - oy);
                if local_x < 0.0
                    || local_y < 0.0
                    || local_x >= f64::from(aw)
                    || local_y >= f64::from(ah)
                {
                    continue;
                }
                let s = sample_bilinear(
                    &atlas.image,
                    f64::from(ax) + local_x,
                    f64::from(ay) + local_y,
                );
                let sa = f64::from(s[3]) / 255.0 * pose.opacity;
                if sa <= 0.0 {
                    continue;
                }
                let cell = &mut canvas[py as usize * rw as usize + px as usize];
                let da = f64::from(cell[3]);
                let out_a = sa + da * (1.0 - sa);
                if out_a <= 0.0 {
                    continue;
                }
                for ch in 0..3 {
                    cell[ch] = ((f64::from(s[ch]) * sa + f64::from(cell[ch]) * da * (1.0 - sa))
                        / out_a) as f32;
                }
                cell[3] = out_a as f32;
            }
        }
    }
    let mut out = image::RgbImage::new(rw, rh);
    for (i, px) in out.pixels_mut().enumerate() {
        let c = canvas[i];
        px.0 = [
            c[0].round().clamp(0.0, 255.0) as u8,
            c[1].round().clamp(0.0, 255.0) as u8,
            c[2].round().clamp(0.0, 255.0) as u8,
        ];
    }
    out
}

/// Composite the full stage (800×520).
#[must_use]
pub fn compose(atlas: &Atlas, spec: &FrameSpec) -> image::RgbImage {
    compose_region(atlas, spec, [0, 0, STAGE_PX_W, STAGE_PX_H])
}

// ---------------------------------------------------------------- terminal panel

/// Box-average one rectangle of an RGB image (the half-block
/// sub-pixel read).
fn box_average(img: &image::RgbImage, x0: u32, y0: u32, x1: u32, y1: u32) -> [u8; 3] {
    if x1 <= x0 || y1 <= y0 {
        return [0, 0, 0];
    }
    let (mut r, mut g, mut b, mut n) = (0_u64, 0_u64, 0_u64, 0_u64);
    for y in y0..y1 {
        for x in x0..x1 {
            let px = img.get_pixel(x, y);
            r += u64::from(px.0[0]);
            g += u64::from(px.0[1]);
            b += u64::from(px.0[2]);
            n += 1;
        }
    }
    [(r / n) as u8, (g / n) as u8, (b / n) as u8]
}

/// Render an RGB image as truecolor half-block text — the
/// estate terminal treatment (Niflheim TUI practice): each
/// cell is one `▀` whose foreground is the cell's top
/// sub-pixel and background its bottom, so vertical resolution
/// doubles. Pure function of the image; no I/O.
#[must_use]
pub fn halfblock(img: &image::RgbImage, cols: usize, rows: usize) -> String {
    assert!((1..=256).contains(&cols), "panel columns bounded");
    assert!((1..=128).contains(&rows), "panel rows bounded");
    let (w, h) = (img.width(), img.height());
    let mut out = String::with_capacity(cols * rows * 42);
    for row in 0..rows {
        let y0 = (row as u32 * h) / rows as u32;
        let y1 = ((row as u32 + 1) * h) / rows as u32;
        let ymid = y0 + (y1 - y0) / 2;
        for col in 0..cols {
            let x0 = (col as u32 * w) / cols as u32;
            let x1 = ((col as u32 + 1) * w) / cols as u32;
            let top = box_average(img, x0, y0, x1, ymid.max(y0 + 1).min(y1));
            let bot = box_average(img, x0, ymid.max(y0 + 1).min(y1), x1, y1);
            out.push_str(&format!(
                "\x1b[38;2;{};{};{}m\x1b[48;2;{};{};{}m\u{2580}",
                top[0], top[1], top[2], bot[0], bot[1], bot[2]
            ));
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

/// Betsy's terminal panel: her atlas, ready to render her
/// animated presence in the TUI menu (DP-3).
pub struct BetsyPanel {
    atlas: Atlas,
}

impl BetsyPanel {
    /// Load (decode + pack) her part set.
    ///
    /// # Errors
    /// [`MenuArtError`] as [`betsy_atlas`].
    pub fn load() -> Result<BetsyPanel, MenuArtError> {
        Ok(BetsyPanel {
            atlas: betsy_atlas()?,
        })
    }

    /// Her residency in bytes (the shared atlas).
    #[must_use]
    pub fn residency_bytes(&self) -> usize {
        self.atlas.residency_bytes()
    }

    /// Render her at an anim tick: the same part set and idle
    /// table the app evaluates, composited and half-blocked.
    #[must_use]
    pub fn render(&self, tick: u64) -> String {
        let spec = betsy_idle(tick, None, 1.0);
        let frame = compose_region(&self.atlas, &spec, TUI_PANEL_CROP);
        halfblock(&frame, TUI_PANEL_COLS, TUI_PANEL_ROWS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 1e-9;

    /// FNV-1a 64 — a specified, platform-stable hash for the
    /// determinism gate (std's DefaultHasher makes no
    /// cross-release promise; this one is the test's own).
    fn fnv1a(bytes: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    fn spec_hash(spec: &FrameSpec) -> u64 {
        let mut bytes = Vec::with_capacity(spec.poses.len() * 56);
        for pose in &spec.poses {
            for v in [
                pose.affine.a,
                pose.affine.b,
                pose.affine.c,
                pose.affine.d,
                pose.affine.e,
                pose.affine.f,
                pose.opacity,
            ] {
                bytes.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }
        fnv1a(&bytes)
    }

    #[test]
    fn part_set_coverage_is_data() {
        assert_eq!(BETSY_PARTS.len(), 20);
        assert!(part_set_for("Betsy").is_some());
        // The sixteen unarted hosts report no set — in data.
        for name in ["Sable", "Vega", "Mireille", "Vigil", "Ines", "June"] {
            assert!(part_set_for(name).is_none(), "{name}");
        }
    }

    #[test]
    fn idle_matches_the_trial_oracle() {
        // Tick 0 (trial frame 0): breath scale 1.006 about the
        // ground pivot puts the front outfit's f at
        // 520 − 1.006·520 = −3.12, e at 600 − 1.006·600 = −3.6.
        let spec = betsy_idle(0, None, 1.0);
        let front = spec.poses[FRONT_OUTFIT].affine;
        assert!((front.f - -3.12).abs() <= 1e-9, "f {}", front.f);
        assert!((front.e - -3.6).abs() <= 1e-9, "e {}", front.e);
        // Tail at frame 0: the spring oracle value, as a
        // rotation about (262, 350) — b = sin(angle).
        let tail = spec.poses[REAR_TAIL].affine;
        let expected_b = 3.046_443_925_964_493_5_f64.to_radians().sin();
        assert!((tail.b - expected_b).abs() <= TOL, "tail b {}", tail.b);
        // Tick 240 = t 1.0 s (trial frame 16): bob peaks at
        // +2.2 px, breath scale back to 1.0.
        let spec = betsy_idle(240, None, 1.0);
        let front = spec.poses[FRONT_OUTFIT].affine;
        assert!((front.f - 2.2).abs() <= TOL, "bob f {}", front.f);
        assert!((front.a - 1.0).abs() <= TOL, "scale a {}", front.a);
        // Tick 345 = t 1.4375 s (trial frame 23): mid-blink —
        // open weight 1 − 0.92, lid weight 0.92.
        let spec = betsy_idle(345, None, 1.0);
        assert!((spec.poses[FACE_EYES_OPEN].opacity - 0.08).abs() <= TOL);
        assert!((spec.poses[FACE_EYES_HALF].opacity - 0.92).abs() <= TOL);
        // Hands are hidden in the idle, as the trial authored.
        assert_eq!(spec.poses[HAND_L].opacity, 0.0);
        assert_eq!(spec.poses[HAND_R].opacity, 0.0);
    }

    #[test]
    fn beat_steps_the_expression_one_ladder_step() {
        // At the beat's peak (phase 0.2 s) s = 1: the blush
        // weight is the oracle's seg(1, 0.8, 2) value, and the
        // smile stays on.
        let spec = betsy_idle(0, Some(0.2), 1.0);
        assert!(
            (spec.poses[FACE_BLUSH].opacity - 0.074_074_074_074_074_06).abs() <= TOL,
            "blush {}",
            spec.poses[FACE_BLUSH].opacity
        );
        assert_eq!(spec.poses[FACE_MOUTH_SMILE].opacity, 1.0);
        // Outside the beat there is no blush at rest.
        let spec = betsy_idle(0, Some(1.5), 1.0);
        assert_eq!(spec.poses[FACE_BLUSH].opacity, 0.0);
    }

    #[test]
    fn reduced_motion_rest_frame_is_tick_invariant() {
        // DESIGN §3.5: at amplitude 0 the frame is her
        // authored neutral at ANY tick — the rest frame must
        // carry the meaning alone.
        let rest = betsy_idle(0, None, 0.0);
        for tick in [1_u64, 345, 12_345, 999_999] {
            assert_eq!(betsy_idle(tick, None, 0.0), rest, "tick {tick}");
        }
        for (i, pose) in rest.poses.iter().enumerate() {
            if i == HAND_L || i == HAND_R {
                assert_eq!(*pose, LayerPose::HIDDEN);
            } else if i >= FACE_BLUSH {
                // Face layers: only open eyes + smile present.
                let want = if i == FACE_EYES_OPEN || i == FACE_MOUTH_SMILE {
                    1.0
                } else {
                    0.0
                };
                assert_eq!(pose.opacity, want, "layer {i}");
                assert_eq!(pose.affine, Affine::IDENTITY, "layer {i}");
            } else {
                assert_eq!(*pose, LayerPose::REST, "layer {i}");
            }
        }
    }

    #[test]
    fn atlas_packs_inside_the_cap_with_trial_bboxes() {
        let atlas = betsy_atlas().expect("atlas builds");
        assert_eq!(atlas.parts.len(), 20);
        assert!(atlas.image.width() <= ATLAS_MAX_DIM);
        assert!(atlas.image.height() <= ATLAS_MAX_DIM);
        assert!(
            atlas.residency_bytes() <= RESIDENCY_CAP_BYTES,
            "residency {} over cap",
            atlas.residency_bytes()
        );
        // Trim origins are the trial rasterizer's own alpha
        // bboxes (codeanim-trial/parts, measured 2026-10-26):
        // bg (0, 237), head_base (517, 140), chest (519, 310).
        let by_name = |n: &str| atlas.parts.iter().find(|p| p.name == n).unwrap();
        assert_eq!(by_name("bg").canvas, [0, 237]);
        assert_eq!(by_name("head_base").canvas, [517, 140]);
        assert_eq!(by_name("chest").canvas, [519, 310]);
        assert_eq!(by_name("sky").rect[2], 800);
        assert_eq!(by_name("sky").rect[3], 520);
        // No two atlas rects overlap.
        for (i, a) in atlas.parts.iter().enumerate() {
            for b in atlas.parts.iter().skip(i + 1) {
                let overlap = a.rect[0] < b.rect[0] + b.rect[2]
                    && b.rect[0] < a.rect[0] + a.rect[2]
                    && a.rect[1] < b.rect[1] + b.rect[3]
                    && b.rect[1] < a.rect[1] + a.rect[3];
                assert!(!overlap, "{} x {}", a.name, b.name);
            }
        }
    }

    #[test]
    fn twin_run_frames_are_byte_identical() {
        // DESIGN G4: fixed ticks 0 / 90 / 180 / 270, evaluated
        // and composited twice from independent constructions
        // — spec hashes and pixel hashes must agree exactly,
        // and the pinned golden hashes fix the port's output.
        let atlas_a = betsy_atlas().expect("atlas A");
        let atlas_b = betsy_atlas().expect("atlas B");
        for (tick, golden) in [
            (0_u64, GOLDEN_T0),
            (90, GOLDEN_T90),
            (180, GOLDEN_T180),
            (270, GOLDEN_T270),
        ] {
            let spec_a = betsy_idle(tick, None, 1.0);
            let spec_b = betsy_idle(tick, None, 1.0);
            assert_eq!(spec_hash(&spec_a), spec_hash(&spec_b), "spec tick {tick}");
            let frame_a = compose(&atlas_a, &spec_a);
            let frame_b = compose(&atlas_b, &spec_b);
            assert_eq!(frame_a.as_raw(), frame_b.as_raw(), "pixels tick {tick}");
            let hash = fnv1a(frame_a.as_raw());
            assert_eq!(hash, golden, "golden hash tick {tick}");
        }
    }

    #[test]
    fn the_idle_visibly_moves_between_ticks() {
        // The estate standard: posture/expression change must
        // be visible — here, countable. Tick 40 (eyes open)
        // vs tick 352 (mid-blink, breath and tail swung).
        let atlas = betsy_atlas().expect("atlas");
        let a = compose(&atlas, &betsy_idle(40, None, 1.0));
        let b = compose(&atlas, &betsy_idle(352, None, 1.0));
        let mut moved = 0_usize;
        for (pa, pb) in a.pixels().zip(b.pixels()) {
            let d = (0..3)
                .map(|ch| (i32::from(pa.0[ch]) - i32::from(pb.0[ch])).abs())
                .max()
                .unwrap();
            if d > 8 {
                moved += 1;
            }
        }
        assert!(moved > 1_000, "only {moved} pixels moved");
    }

    #[test]
    fn panel_renders_and_moves() {
        let panel = BetsyPanel::load().expect("panel loads");
        let a = panel.render(40);
        let b = panel.render(352);
        assert_eq!(a.lines().count(), TUI_PANEL_ROWS);
        assert_ne!(a, b, "panel must differ between ticks");
        // The difference is in cells, not just bytes: count
        // differing lines as a floor.
        let differing = a.lines().zip(b.lines()).filter(|(x, y)| x != y).count();
        assert!(differing >= 3, "only {differing} panel lines differ");
    }

    // Golden frame hashes (FNV-1a over the composited RGB) —
    // pinned from the port's first verified run; the oracle
    // tests above pin the values those pixels come from.
    const GOLDEN_T0: u64 = 0xc025_fc08_bfa7_24b6;
    const GOLDEN_T90: u64 = 0x3511_fe30_7971_815b;
    const GOLDEN_T180: u64 = 0x62c2_6e95_830d_2a0d;
    const GOLDEN_T270: u64 = 0xcad1_5ed8_29e4_d4f4;
}
