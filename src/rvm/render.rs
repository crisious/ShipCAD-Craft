use super::*;
use model::{Bounds, Point};
use rayon::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub pan: Vec2,
    pub focus: usize,
    pub selected: Option<usize>,
    pub wire: bool,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.68,
            pitch: 0.45,
            zoom: 1.,
            pan: Vec2::ZERO,
            focus: 0,
            selected: None,
            wire: false,
        }
    }
}
pub struct Projection {
    pub center: Point,
    pub origin: Pos2,
    pub scale: f32,
    pub axes: [Point; 3],
}
impl Projection {
    pub fn new(c: Camera, b: Bounds, size: Vec2) -> Self {
        let (s, t) = c.yaw.sin_cos();
        let (u, v) = c.pitch.sin_cos();
        let axes = [[t, -s * u, -s * v], [s, t * u, t * v], [0., -v, u]];
        let [x, y, z] = b.size();
        let scale = c.zoom
            * ((size.x * 0.87) / (t.abs() * x + s.abs() * y).max(1e-6)).min(
                (size.y * 0.8) / ((s.abs() * x + t.abs() * y) * u.abs() + v.abs() * z).max(1e-6),
            );
        Self {
            axes,
            origin: (size * 0.5 + c.pan).to_pos2(),
            center: b.center(),
            scale,
        }
    }
    pub fn project(&self, p: Point) -> Point {
        let [a, b, c] = self.axes;
        let [x, y, z] = std::array::from_fn(|i| (p[i] - self.center[i]) * self.scale);
        [
            self.origin.x + x * a[0] + y * b[0] + z * c[0],
            self.origin.y + x * a[1] + y * b[1] + z * c[1],
            x * a[2] + y * b[2] + z * c[2],
        ]
    }
}
pub struct Render {
    pub preview: bool,
    pub camera: Camera,
    pub size: Vec2,
    pub texture: TextureHandle,
    pub ids: Vec<u32>,
    pub projection: Projection,
}
impl Render {
    pub fn pick(&self, p: Vec2) -> Option<usize> {
        let [w, h] = self.texture.size();
        let i = (p.x / self.size.x * w as f32) as usize;
        let j = (p.y / self.size.y * h as f32) as usize;
        if i >= w || j >= h {
            return None;
        }
        let id = self.ids[j * w + i];
        (id != u32::MAX).then_some(id as usize)
    }
}
struct Band<'a> {
    width: usize,
    top: usize,
    bottom: usize,
    pixels: &'a mut [Color32],
    depth: &'a mut [f32],
    ids: &'a mut [u32],
}
impl Band<'_> {
    fn line(&mut self, a: Point, b: Point, col: Color32, id: u32) {
        let (w, h) = (self.width, self.bottom);
        let n = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()) as usize).clamp(1, 16384);
        // Restrict the DDA interval to this band (including rounded endpoints).
        let mut first = 0;
        let mut last = n;
        for (k, low, high) in [(0, 0., w as f32), (1, self.top as f32, h as f32)] {
            let delta = b[k] - a[k];
            if delta.abs() < 1e-8 {
                continue;
            }
            let x = (low - a[k]) / delta;
            let y = (high - a[k]) / delta;
            first = first.max(((x.min(y) * n as f32) as usize).saturating_sub(1));
            last = last.min(((x.max(y) * n as f32) as usize).saturating_add(1));
        }
        for i in first..=last {
            let t = i as f32 / n as f32;
            let [x, y, z] = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
            if x >= 0. && y >= self.top as f32 && x < w as f32 && y < h as f32 {
                let j = (y as usize - self.top) * w + x as usize;
                if z >= self.depth[j] {
                    self.depth[j] = z;
                    self.ids[j] = id;
                    self.pixels[j] = col;
                }
            }
        }
    }
    // Even-odd scan conversion handles holes and concave facet outlines.
    fn polygon(
        &mut self,
        points: &[Point],
        col: Color32,
        id: u32,
        wire: bool,
        hits: &mut Vec<(f32, f32)>,
    ) {
        let (w, h) = (self.width, self.bottom);
        if points.len() == 2 {
            self.line(points[0], points[1], col, id);
            return;
        }
        let mut lo = h;
        let mut hi = 0;
        let mut normal = [0.; 3];
        let mut first = 0;
        for (i, &a) in points.iter().enumerate() {
            if a[0].is_nan() {
                first = i + 1;
                continue;
            }
            let b = if i + 1 == points.len() || points[i + 1][0].is_nan() {
                points[first]
            } else {
                points[i + 1]
            };
            if wire {
                self.line(a, b, col, id);
                continue;
            }
            lo = lo.min(a[1].floor() as usize);
            hi = hi.max(a[1].ceil() as usize);
            for k in 0..3 {
                let j = (k + 1) % 3;
                let l = (k + 2) % 3;
                normal[k] += (a[j] - b[j]) * (a[l] + b[l]);
            }
        }
        if hi <= lo {
            return;
        }
        let [x, y, z] = normal;
        let brightness = 0.62
            + 0.44
                * ((-0.37 * x - 0.55 * y + 0.75 * z) / (x * x + y * y + z * z).sqrt().max(0.0001))
                    .abs();
        let shade = |n: u8| (n as f32 * brightness) as u8;
        let color = rgb(shade(col.r()), shade(col.g()), shade(col.b()));
        for row in lo.max(self.top)..hi.min(h) {
            let y = row as f32 + 0.5;
            hits.clear();
            first = 0;
            for (i, &a) in points.iter().enumerate() {
                if a[0].is_nan() {
                    first = i + 1;
                    continue;
                }
                let b = if i + 1 == points.len() || points[i + 1][0].is_nan() {
                    points[first]
                } else {
                    points[i + 1]
                };
                if (a[1] > y) != (b[1] > y) {
                    let t = (y - a[1]) / (b[1] - a[1]);
                    hits.push((a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t));
                }
            }
            hits.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            for edge in hits.chunks_exact(2) {
                let (x, z) = edge[0];
                let (end, far) = edge[1];
                let slope = (far - z) / (end - x).max(1e-8);
                for i in ((x - 0.5).ceil() as usize)..((end - 0.5).ceil() as usize).min(w) {
                    let j = w * (row - self.top) + i;
                    let d = z + (i as f32 + 0.5 - x) * slope;
                    if d >= self.depth[j] {
                        self.depth[j] = d;
                        self.pixels[j] = color;
                        self.ids[j] = id;
                    }
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Request {
    pub camera: Camera,
    pub size: Vec2,
    pub preview: bool,
}

#[derive(Default)]
pub struct Scratch {
    depth: Vec<f32>,
    ids: Vec<u32>,
    bins: Vec<Vec<(u32, u32)>>,
}

pub struct FrameData {
    image: ColorImage,
    projection: Projection,
    pub request: Request,
    pub scratch: Scratch,
}

impl FrameData {
    pub fn upload(mut self, ctx: &Context, previous: Option<Render>) -> (Render, Scratch) {
        let ids = std::mem::take(&mut self.scratch.ids);
        let texture = if let Some(old) = previous {
            self.scratch.ids = old.ids;
            let mut tex = old.texture;
            tex.set(self.image, TextureOptions::LINEAR);
            tex
        } else {
            ctx.load_texture("rvm scene", self.image, TextureOptions::LINEAR)
        };
        (
            Render {
                camera: self.request.camera,
                size: self.request.size,
                preview: self.request.preview,
                texture,
                ids,
                projection: self.projection,
            },
            self.scratch,
        )
    }
}

pub fn raster(scene: &Scene, request: Request, mut scratch: Scratch) -> FrameData {
    let Request {
        camera: c,
        size,
        preview,
    } = request;
    let projection = Projection::new(c, scene.group(c.focus).bounds, size);
    let factor = if preview {
        (1024. / size.max_elem()).min(0.85)
    } else {
        (1800. / size.max_elem()).min(1.5)
    };
    let w = ((size.x * factor).ceil() as usize).max(1);
    let h = ((size.y * factor).ceil() as usize).max(1);
    let mut image = ColorImage::new([w, h], Color32::TRANSPARENT);
    scratch.depth.resize(w * h, f32::NEG_INFINITY);
    scratch.ids.resize(w * h, u32::MAX);
    let rows = h
        .div_ceil(rayon::current_num_threads().clamp(1, 16) * 2)
        .max(32);
    let count = h.div_ceil(rows);
    let bins = &mut scratch.bins;
    bins.resize_with(count, Vec::new);
    for bin in bins.iter_mut() {
        bin.clear();
    }
    let selected = c.selected.map(|i| scene.range(i));
    let visible = scene.range(c.focus);

    // Project the bounds once. Each band receives just the batches that can
    // touch it. Keep one pixel of slack for edge rounding.
    let [a, b, d] = projection.axes;
    for (layer_index, file) in scene.files.iter().enumerate() {
        let m = &file.model;
        if !file.visible
            || (c.focus != 0 && !(file.base..file.base + m.groups.len()).contains(&c.focus))
        {
            continue;
        }
        let focus = c.focus.saturating_sub(file.base);
        for index in m.groups[focus].batches.clone() {
            let batch = &m.batches[index];
            if !visible.contains(&(file.base + batch.group)) {
                continue;
            }
            let center = projection.project(batch.center);
            let [x, y, z] = batch.radius;
            let span = |k: usize| {
                (x * a[k].abs() + y * b[k].abs() + z * d[k].abs()) * projection.scale * factor + 1.
            };
            let (cx, cy) = (center[0] * factor, center[1] * factor);
            let (dx, dy) = (span(0), span(1));
            if cx + dx < 0. || cx - dx >= w as f32 || cy + dy < 0. || cy - dy >= h as f32 {
                continue;
            }
            let lo = ((cy - dy) as usize / rows).min(count - 1);
            let hi = ((cy + dy) as usize / rows).min(count - 1);
            for bin in &mut bins[lo..=hi] {
                bin.push((layer_index as u32, index as u32));
            }
        }
    }

    // Disjoint bands need no locks or depth merging. Process batches in
    // original order within each band so color and selection agree on ties.
    let step = rows * w;
    image
        .pixels
        .par_chunks_mut(step)
        .zip(scratch.depth.par_chunks_mut(step))
        .zip(scratch.ids.par_chunks_mut(step))
        .enumerate()
        .for_each(|(i, ((pixels, depth), ids))| {
            depth.fill(f32::NEG_INFINITY);
            ids.fill(u32::MAX);
            let top = i * rows;
            let bottom = (top + rows).min(h);
            let mut buf = Band {
                width: w,
                top,
                bottom,
                pixels,
                depth,
                ids,
            };
            let mut points = Vec::with_capacity(24);
            let mut hits = Vec::with_capacity(4);
            for &(layer_index, index) in &bins[i] {
                let file = &scene.files[layer_index as usize];
                let m = &file.model;
                let batch = &m.batches[index as usize];
                let group = file.base + batch.group;
                let color = if selected.as_ref().is_some_and(|r| r.contains(&group)) {
                    rgb(255, 188, 43)
                } else {
                    batch.color
                };
                for f in &m.faces[batch.faces.clone()] {
                    points.clear();
                    let mut lo = [f32::INFINITY; 2];
                    let mut hi = [f32::NEG_INFINITY; 2];
                    for &p in &m.points[f.range.clone()] {
                        let v = projection.project(p).map(|v| v * factor);
                        for k in 0..2 {
                            lo[k] = lo[k].min(v[k]);
                            hi[k] = hi[k].max(v[k]);
                        }
                        points.push(v);
                    }
                    if hi[0] < 0.
                        || hi[1] < top as f32
                        || lo[0] >= w as f32
                        || lo[1] >= bottom as f32
                    {
                        continue;
                    }
                    buf.polygon(&points, color, group as u32, c.wire, &mut hits);
                }
            }
        });
    FrameData {
        request,
        projection,
        image,
        scratch,
    }
}

#[cfg(test)]
pub fn render(ctx: &Context, scene: &Scene, camera: Camera, size: Vec2) -> Render {
    raster(
        scene,
        Request {
            camera,
            size,
            preview: false,
        },
        Scratch::default(),
    )
    .upload(ctx, None)
    .0
}
