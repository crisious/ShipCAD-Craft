//! Optional software renderer for screenshot tests without a window server.
use super::*;
use eframe::egui::epaint::Primitive;
use std::collections::HashMap;

pub fn capture(path: &str) {
    let ctx = Context::default();
    let mut app = Studio::new(&ctx, Some(path.to_owned()));
    let (w, h) = (1340usize, 840usize);
    let mut textures = HashMap::<TextureId, ColorImage>::new();
    let mut pixels = vec![Color32::WHITE; w * h];
    for frame in 0..120 {
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                time: Some(frame as f64 / 60.),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        for (id, delta) in out.textures_delta.set {
            let im = match delta.image {
                ImageData::Color(im) => (*im).clone(),
                ImageData::Font(f) => ColorImage {
                    size: f.size,
                    pixels: f.srgba_pixels(None).collect(),
                },
            };
            if let Some([x, y]) = delta.pos {
                let tex = textures.get_mut(&id).unwrap();
                for row in 0..im.height() {
                    let offset = (row + y) * tex.width() + x;
                    tex.pixels[offset..offset + im.width()]
                        .copy_from_slice(&im.pixels[row * im.width()..(row + 1) * im.width()]);
                }
            } else {
                textures.insert(id, im);
            }
        }
        if frame == 119 {
            for item in ctx.tessellate(out.shapes, out.pixels_per_point) {
                let Primitive::Mesh(mesh) = item.primitive else {
                    continue;
                };
                let tex = &textures[&mesh.texture_id];
                for tri in mesh.indices.chunks_exact(3) {
                    let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.vertices[i as usize]);
                    let bb = Rect::from_points(&[a.pos, b.pos, c.pos]).intersect(item.clip_rect);
                    let ab = b.pos - a.pos;
                    let ac = c.pos - a.pos;
                    let cross = |a: Vec2, b: Vec2| a.x * b.y - b.x * a.y;
                    let area = cross(ab, ac);
                    if area.abs() < 0.00001 {
                        continue;
                    }
                    for y in bb.min.y as usize..h.min(bb.max.y.ceil() as usize) {
                        for x in bb.min.x as usize..w.min(bb.max.x.ceil() as usize) {
                            let d = pos2(x as f32 + 0.5, y as f32 + 0.5) - a.pos;
                            let u = cross(d, ac) / area;
                            let v = cross(ab, d) / area;
                            let t = 1. - u - v;
                            if u < 0. || v < 0. || t < 0. {
                                continue;
                            }
                            let uv = a.uv.to_vec2() * t + b.uv.to_vec2() * u + c.uv.to_vec2() * v;
                            let tx = ((uv.x * tex.width() as f32) as usize).min(tex.width() - 1);
                            let ty = ((uv.y * tex.height() as f32) as usize).min(tex.height() - 1);
                            let texel = tex.pixels[ty * tex.width() + tx];
                            let source: [f32; 4] = std::array::from_fn(|k| {
                                texel[k] as f32 / 255.
                                    * (a.color[k] as f32 * t
                                        + b.color[k] as f32 * u
                                        + c.color[k] as f32 * v)
                            });
                            let dst = &mut pixels[y * w + x];
                            let ch = |k: usize| {
                                (source[k] + dst[k] as f32 * (1. - source[3] / 255.)).round() as u8
                            };
                            *dst = rgb(ch(0), ch(1), ch(2));
                        }
                    }
                }
            }
        }
        for id in out.textures_delta.free {
            textures.remove(&id);
        }
    }
    let bytes: Vec<_> = pixels.into_iter().flat_map(|p| p.to_array()).collect();
    image::save_buffer(path, &bytes, w as u32, h as u32, image::ColorType::Rgba8).unwrap();
}
