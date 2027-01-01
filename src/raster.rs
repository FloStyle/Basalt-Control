//! CPU painter for egui's premultiplied sRGBA meshes and an opaque softbuffer surface.
use egui::{
    Color32 as C, ColorImage, TextureFilter, TextureId, TextureOptions, TextureWrapMode,
    epaint::{Primitive, Vertex},
};
use std::collections::HashMap;

#[derive(Default)]
pub struct Raster {
    textures: HashMap<TextureId, Texture>,
}

struct Texture {
    image: ColorImage,
    options: TextureOptions,
}

impl Texture {
    fn sample(&self, x: f32, y: f32, filter: TextureFilter) -> C {
        let [w, h] = self.image.size;
        let wrap = |i: i32, size: usize| {
            let len = size as i32;
            (match self.options.wrap_mode {
                TextureWrapMode::ClampToEdge => i.clamp(0, len - 1),
                TextureWrapMode::Repeat => i.rem_euclid(len),
                TextureWrapMode::MirroredRepeat => {
                    let t = i.rem_euclid(2 * len);
                    t.min(2 * len - 1 - t)
                }
            }) as usize
        };
        let pixel = |u, v| self.image.pixels[wrap(v, h) * w + wrap(u, w)];
        if filter == TextureFilter::Nearest {
            return pixel(x.floor() as i32, y.floor() as i32);
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let (u, v) = (x.floor() as i32, y.floor() as i32);
        let row = |j| pixel(u, j).lerp_to_gamma(pixel(u.saturating_add(1), j), x - x.floor());
        row(v).lerp_to_gamma(row(v.saturating_add(1)), y - y.floor())
    }
}

#[inline]
fn rgb(c: C) -> u32 {
    u32::from_be_bytes([0, c.r(), c.g(), c.b()])
}
#[inline]
fn blend(dst: &mut u32, src: C) {
    if src.a() == 255 {
        *dst = rgb(src);
    } else if src != C::TRANSPARENT {
        let [_, r, g, b] = dst.to_be_bytes();
        *dst = rgb(C::from_rgb(r, g, b).blend(src));
    }
}
fn fill(row: &mut [u32], c: C) {
    if c.a() == 255 {
        row.fill(rgb(c));
    } else if c != C::TRANSPARENT {
        for dst in row {
            blend(dst, c);
        }
    }
}

struct Target<'a> {
    pixels: &'a mut [u32],
    width: usize,
    clip: [usize; 4],
    ppp: f32,
    texture: &'a Texture,
}

impl Target<'_> {
    fn vertex(&self, mut v: Vertex) -> Vertex {
        v.pos.x *= self.ppp;
        v.pos.y *= self.ppp;
        v.uv.x *= self.texture.image.size[0] as f32;
        v.uv.y *= self.texture.image.size[1] as f32;
        v
    }

    // egui emits glyphs as pairs of triangles with pixel-aligned, 1:1 atlas coordinates.
    // Copy directly from the atlas without filtering or calculating barycentric coordinates.
    fn glyph(&mut self, [a, b, c, d]: [Vertex; 4]) -> bool {
        if a.color != b.color
            || a.color != c.color
            || a.color != d.color
            || a.pos.y != b.pos.y
            || a.pos.x != c.pos.x
            || d.pos.y != c.pos.y
            || d.pos.x != b.pos.x
            || a.uv.y != b.uv.y
            || a.uv.x != c.uv.x
            || d.uv.y != c.uv.y
            || d.uv.x != b.uv.x
        {
            return false;
        }
        let (x, y, u, v) = (
            a.pos.x.round(),
            a.pos.y.round(),
            a.uv.x.round(),
            a.uv.y.round(),
        );
        let (w, h) = (d.pos.x.round() - x, d.pos.y.round() - y);
        let image = &self.texture.image;
        if w <= 0.
            || h <= 0.
            || u < 0.
            || v < 0.
            || u + w > image.size[0] as f32
            || v + h > image.size[1] as f32
            || [
                a.pos.x - x,
                a.pos.y - y,
                a.uv.x - u,
                a.uv.y - v,
                d.pos.x - x - w,
                d.pos.y - y - h,
                d.uv.x - u - w,
                d.uv.y - v - h,
            ]
            .iter()
            .any(|e| e.abs() > 0.001)
        {
            return false;
        }
        let [left, top, right, bottom] = self.clip;
        let (x0, x1) = (left.max(x as usize), right.min((x + w) as usize));
        if x1 <= x0 {
            return true;
        }
        let col = (u + x0 as f32 - x) as usize;
        for j in top.max(y as usize)..bottom.min((y + h) as usize) {
            let offset = (v + j as f32 - y) as usize * image.size[0] + col;
            let source = &image.pixels[offset..offset + x1 - x0];
            let row = &mut self.pixels[j * self.width + x0..j * self.width + x1];
            for (dst, &mask) in row.iter_mut().zip(source) {
                if mask != C::TRANSPARENT {
                    blend(
                        dst,
                        if mask == C::WHITE {
                            a.color
                        } else {
                            a.color * mask
                        },
                    );
                }
            }
        }
        true
    }

    fn triangle(&mut self, mut vertices: [Vertex; 3]) {
        vertices.sort_unstable_by(|a, b| a.pos.y.total_cmp(&b.pos.y));
        let [a, b, c] = vertices;
        let [left, top, right, bottom] = self.clip;
        // Top and left are included, bottom and right excluded. Shared edges are
        // evaluated in the same direction, regardless of triangle winding.
        let first = |edge: f32| (edge - 0.5).ceil() as usize;
        let y0 = first(a.pos.y).max(top);
        let y1 = first(c.pos.y).min(bottom);
        if y0 >= y1 {
            return;
        }
        let ab = b.pos - a.pos;
        let ac = c.pos - a.pos;
        let det = ab.x * ac.y - ab.y * ac.x;
        if det == 0. || !det.is_finite() {
            return;
        }
        let slope = ac.x / ac.y;
        let upper = if ab.y > 0. { ab.x / ab.y } else { 0. };
        let lower = if c.pos.y > b.pos.y {
            (c.pos.x - b.pos.x) / (c.pos.y - b.pos.y)
        } else {
            0.
        };
        let uniform = a.color == b.color && a.color == c.color;
        let fixed = a.uv == b.uv && a.uv == c.uv;
        let texture = self.texture;
        let texel = if fixed
            && a.uv == egui::Pos2::ZERO
            && texture.options.wrap_mode == TextureWrapMode::ClampToEdge
        {
            texture.image.pixels[0]
        } else if fixed {
            texture.sample(a.uv.x, a.uv.y, texture.options.magnification)
        } else {
            C::WHITE
        };
        let horizontal = (b.uv - a.uv) * (ac.y / det) - (c.uv - a.uv) * (ab.y / det);
        let vertical = (c.uv - a.uv) * (ab.x / det) - (b.uv - a.uv) * (ac.x / det);
        let filter = if horizontal.length_sq().max(vertical.length_sq()) > 1. {
            texture.options.minification
        } else {
            texture.options.magnification
        };
        let solid = if uniform && fixed {
            Some(a.color * texel)
        } else {
            None
        };
        for j in y0..y1 {
            let y = j as f32 + 0.5;
            let dy = y - a.pos.y;
            let end = a.pos.x + dy * slope;
            let side = if y < b.pos.y {
                a.pos.x + dy * upper
            } else {
                b.pos.x + (y - b.pos.y) * lower
            };
            let x0 = first(end.min(side)).max(left);
            let x1 = first(end.max(side)).min(right);
            if x1 <= x0 {
                continue;
            }
            let row = &mut self.pixels[j * self.width + x0..j * self.width + x1];
            if let Some(color) = solid {
                fill(row, color);
                continue;
            }
            for (i, dst) in row.iter_mut().enumerate() {
                let dx = (x0 + i) as f32 + 0.5 - a.pos.x;
                let color = if uniform {
                    a.color
                } else {
                    let u = (dx * ac.y - dy * ac.x) / det;
                    let v = (dy * ab.x - dx * ab.y) / det;
                    let channel = |k: usize| {
                        let base = a.color[k] as f32;
                        (base
                            + (b.color[k] as f32 - base) * u
                            + (c.color[k] as f32 - base) * v
                            + 0.5) as u8
                    };
                    C::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3))
                };
                let sample = if fixed {
                    texel
                } else {
                    let uv = a.uv + horizontal * dx + vertical * dy;
                    texture.sample(uv.x, uv.y, filter)
                };
                blend(
                    dst,
                    if sample == C::WHITE {
                        color
                    } else {
                        color * sample
                    },
                );
            }
        }
    }

    fn draw(&mut self, mesh: &egui::Mesh) {
        let vertex = |i: u32| mesh.vertices[i as usize];
        let mut ids = mesh.indices.as_slice();
        while ids.len() >= 3 {
            let [a, b, c] = [ids[0], ids[1], ids[2]].map(|i| self.vertex(vertex(i)));
            if ids.len() >= 6
                && ids[3] == ids[2]
                && ids[4] == ids[1]
                && a.uv != b.uv
                && self.glyph([a, b, c, self.vertex(vertex(ids[5]))])
            {
                ids = &ids[6..];
            } else {
                self.triangle([a, b, c]);
                ids = &ids[3..];
            }
        }
    }
}

impl Raster {
    pub fn paint(
        &mut self,
        pixels: &mut [u32],
        width: usize,
        height: usize,
        ppp: f32,
        meshes: &[egui::ClippedPrimitive],
        textures: &egui::TexturesDelta,
    ) {
        for (id, delta) in &textures.set {
            let egui::ImageData::Color(image) = &delta.image;
            let [w, h] = image.size;
            if w == 0 || h == 0 {
                continue;
            }
            if let Some([x, y]) = delta.pos {
                if let Some(texture) = self.textures.get_mut(id) {
                    let [stride, rows] = texture.image.size;
                    if x.saturating_add(w) > stride || y.saturating_add(h) > rows {
                        continue;
                    }
                    for (j, src) in image.pixels.chunks_exact(w).enumerate() {
                        let offset = (j + y) * stride + x;
                        texture.image.pixels[offset..offset + w].copy_from_slice(src);
                    }
                    texture.options = delta.options;
                }
            } else {
                self.textures.insert(
                    *id,
                    Texture {
                        image: image.as_ref().clone(),
                        options: delta.options,
                    },
                );
            }
        }
        pixels.fill(rgb(C::from_gray(24)));
        for primitive in meshes {
            let Primitive::Mesh(mesh) = &primitive.primitive else {
                continue;
            };
            let Some(texture) = self.textures.get(&mesh.texture_id) else {
                continue;
            };
            let r = primitive.clip_rect;
            let px = |v: f32| (v * ppp).round() as usize;
            let clip = [
                px(r.left()),
                px(r.top()),
                px(r.right()).min(width),
                px(r.bottom()).min(height),
            ];
            if clip[0] < clip[2] && clip[1] < clip[3] {
                Target {
                    pixels,
                    width,
                    clip,
                    ppp,
                    texture,
                }
                .draw(mesh);
            }
        }
        for id in &textures.free {
            self.textures.remove(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{ClippedPrimitive, Mesh, Rect, TexturesDelta, epaint::ImageDelta, pos2, vec2};
    fn texture(image: ColorImage) -> TexturesDelta {
        TexturesDelta {
            set: vec![(
                TextureId::default(),
                ImageDelta::full(image, TextureOptions::LINEAR),
            )],
            free: vec![],
        }
    }
    fn primitive(mesh: Mesh) -> ClippedPrimitive {
        ClippedPrimitive {
            clip_rect: Rect::EVERYTHING,
            primitive: Primitive::Mesh(mesh),
        }
    }
    #[test]
    fn clipped_scaled_alpha_has_no_diagonal_seam() {
        let mut pixels = [0; 16];
        let mut mesh = Mesh::default();
        let shade = C::from_rgba_premultiplied(100, 0, 0, 128);
        mesh.add_colored_rect(Rect::from_min_size(pos2(0., 0.), vec2(2., 2.)), shade);
        mesh.indices[3..].reverse();
        let mut clipped = primitive(mesh);
        clipped.clip_rect = Rect::from_min_max(pos2(0.5, 0.), pos2(1.5, 2.));
        Raster::default().paint(
            &mut pixels,
            4,
            4,
            2.,
            &[clipped],
            &texture(ColorImage::filled([1, 1], C::WHITE)),
        );
        assert_eq!(
            pixels,
            [0x181818, 0x700c0c, 0x700c0c, 0x181818]
                .repeat(4)
                .as_slice()
        );
    }
    #[test]
    fn stretched_uv_blends_between_texel_centers() {
        let mut pixels = [0; 4];
        let mut mesh = Mesh::default();
        mesh.add_rect_with_uv(
            Rect::from_min_size(pos2(0., 0.), vec2(4., 1.)),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            C::WHITE,
        );
        Raster::default().paint(
            &mut pixels,
            4,
            1,
            1.,
            &[primitive(mesh)],
            &texture(ColorImage::new([2, 1], vec![C::RED, C::BLUE])),
        );
        assert_eq!(pixels, [0xff0000, 0xbf0040, 0x4000bf, 0x0000ff]);
    }

    #[test]
    fn clipped_glyph_respects_atlas_patch_and_free() {
        let mut cpu = Raster::default();
        let mut pixels = [0; 2];
        cpu.paint(
            &mut pixels,
            2,
            1,
            1.,
            &[],
            &texture(ColorImage::filled([3, 1], C::TRANSPARENT)),
        );
        let mut mesh = Mesh::default();
        mesh.add_rect_with_uv(
            Rect::from_min_size(pos2(-1., 0.), vec2(3., 1.)),
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            C::GREEN,
        );
        let id = TextureId::default();
        let delta = TexturesDelta {
            set: vec![(
                id,
                ImageDelta::partial(
                    [1, 0],
                    ColorImage::filled([1, 1], C::WHITE),
                    TextureOptions::LINEAR,
                ),
            )],
            free: vec![id],
        };
        cpu.paint(&mut pixels, 2, 1, 1., &[primitive(mesh)], &delta);
        assert_eq!(pixels, [0x00ff00, 0x181818]);
        assert!(cpu.textures.is_empty());
    }
}
