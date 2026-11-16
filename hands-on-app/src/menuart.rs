//! menuart — the app's menu textures and mesh composer
//! (DESIGN §5.2, §5.3).
//!
//! There are no frame strips: egui draws the part set
//! directly, per frame, from the evaluator's output. Each
//! layer is one textured quad mesh whose corners are placed
//! by the layer's affine about its named pivot; warp is not
//! in the menu evaluator (menu idles are affine + cross-fade
//! only). One atlas texture per host, residency-bookkept
//! against the 32 MB Android cap.

use eframe::egui;

use hands_on::codeanim::FrameSpec;
use hands_on::menuart::{Atlas, betsy_atlas};

/// The featured host's loaded menu art: her packed atlas and
/// its egui texture.
pub struct MenuArt {
    atlas: Atlas,
    texture: egui::TextureHandle,
}

impl MenuArt {
    /// Decode + pack the atlas and upload it as one texture.
    ///
    /// # Errors
    /// The part set's build error, as text — the menu shows
    /// it and keeps the list presentation (honest degradation,
    /// never a panic on art).
    pub fn load(ctx: &egui::Context) -> Result<MenuArt, String> {
        let atlas = betsy_atlas().map_err(|e| e.to_string())?;
        let size = [atlas.image.width() as usize, atlas.image.height() as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, atlas.image.as_raw());
        let texture = ctx.load_texture("betsy-menu-atlas", image, egui::TextureOptions::LINEAR);
        Ok(MenuArt { atlas, texture })
    }

    /// Decoded texture residency in bytes — the number the
    /// Android cap binds (DESIGN §5.3).
    #[must_use]
    pub fn residency_bytes(&self) -> usize {
        self.atlas.residency_bytes()
    }
}

/// Map a stage point through the view: `crop` (stage units)
/// stretched onto `dest` (screen points).
fn view_map(dest: egui::Rect, crop: [f64; 4], x: f64, y: f64) -> egui::Pos2 {
    let sx = dest.width() as f64 / crop[2];
    let sy = dest.height() as f64 / crop[3];
    egui::pos2(
        dest.min.x + ((x - crop[0]) * sx) as f32,
        dest.min.y + ((y - crop[1]) * sy) as f32,
    )
}

/// One layer's textured quad: the part's canvas rect corners,
/// posed by its affine, mapped into the view; UVs from its
/// atlas rect; tint alpha from its cross-fade opacity.
fn layer_mesh(
    art: &MenuArt,
    part_idx: usize,
    spec: &FrameSpec,
    dest: egui::Rect,
    crop: [f64; 4],
) -> egui::Mesh {
    let part = &art.atlas.parts[part_idx];
    let pose = spec.poses[part_idx];
    let (ox, oy) = (f64::from(part.canvas[0]), f64::from(part.canvas[1]));
    let (w, h) = (f64::from(part.rect[2]), f64::from(part.rect[3]));
    let corners = [(ox, oy), (ox + w, oy), (ox + w, oy + h), (ox, oy + h)];
    let (aw, ah) = (
        art.atlas.image.width() as f64,
        art.atlas.image.height() as f64,
    );
    let uv = [
        (f64::from(part.rect[0]) / aw, f64::from(part.rect[1]) / ah),
        (
            f64::from(part.rect[0] + part.rect[2]) / aw,
            f64::from(part.rect[1]) / ah,
        ),
        (
            f64::from(part.rect[0] + part.rect[2]) / aw,
            f64::from(part.rect[1] + part.rect[3]) / ah,
        ),
        (
            f64::from(part.rect[0]) / aw,
            f64::from(part.rect[1] + part.rect[3]) / ah,
        ),
    ];
    let alpha = (pose.opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    let color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, alpha);
    let mut mesh = egui::Mesh::with_texture(art.texture.id());
    for (i, (cx, cy)) in corners.iter().enumerate() {
        let (px, py) = pose.affine.apply(*cx, *cy);
        mesh.vertices.push(egui::epaint::Vertex {
            pos: view_map(dest, crop, px, py),
            uv: egui::pos2(uv[i].0 as f32, uv[i].1 as f32),
            color,
        });
    }
    mesh.indices = vec![0, 1, 2, 0, 2, 3];
    mesh
}

/// Draw a set of layers (part indices, in draw order) into
/// `dest`, viewing the stage through `crop`. Hidden layers
/// (opacity ~0) are skipped, as the trial's renderer skipped
/// them.
pub fn draw_layers(
    painter: &egui::Painter,
    art: &MenuArt,
    spec: &FrameSpec,
    layers: &[usize],
    dest: egui::Rect,
    crop: [f64; 4],
) {
    for &idx in layers {
        if spec.poses[idx].opacity <= 0.001 {
            continue;
        }
        painter.add(egui::Shape::mesh(layer_mesh(art, idx, spec, dest, crop)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_map_stretches_the_crop_onto_the_dest() {
        let dest = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(240.0, 115.0));
        let crop = [480.0, 110.0, 240.0, 230.0];
        // Crop corners land on dest corners; centre on centre.
        assert_eq!(view_map(dest, crop, 480.0, 110.0), egui::pos2(10.0, 20.0));
        assert_eq!(view_map(dest, crop, 720.0, 340.0), egui::pos2(250.0, 135.0));
        assert_eq!(view_map(dest, crop, 600.0, 225.0), egui::pos2(130.0, 77.5));
    }
}
