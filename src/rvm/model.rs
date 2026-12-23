use super::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
pub type Point = [f32; 3];
pub type Result<T> = std::result::Result<T, &'static str>;
const BAD: &str = "RVM 레코드가 손상되었거나 형식이 다릅니다.";
const LIMIT: &str = "모델이 너무 큽니다. 구역별로 나누어 내보내세요.";
const PARAMS: [usize; 12] = [0, 7, 3, 4, 3, 2, 2, 9, 2, 1, 2, 0];
const MAX_VERTS: usize = 16_000_000;

#[derive(Clone, Copy)]
pub struct Bounds {
    pub lo: Point,
    pub hi: Point,
}
impl Default for Bounds {
    fn default() -> Self {
        Self {
            lo: [f32::INFINITY; 3],
            hi: [f32::NEG_INFINITY; 3],
        }
    }
}
impl Bounds {
    pub(super) fn add(&mut self, p: Point) {
        for i in 0..3 {
            self.lo[i] = self.lo[i].min(p[i]);
            self.hi[i] = self.hi[i].max(p[i]);
        }
    }
    pub fn size(self) -> Point {
        std::array::from_fn(|i| self.hi[i] - self.lo[i])
    }
    pub fn center(self) -> Point {
        std::array::from_fn(|i| (self.hi[i] + self.lo[i]) * 0.5)
    }
}
#[derive(Default, Clone)]
pub struct Group {
    pub name: String,
    pub parent: usize,
    pub end: usize,
    pub level: usize,
    pub count: usize,
    pub bounds: Bounds,
    pub(super) direct: Bounds,
    pub material: u32,
    pub offset: Point,
    pub primitives: Vec<([u8; 4], Box<[u8]>)>,
    pub batches: std::ops::Range<usize>,
}
impl Group {
    pub fn equipment_bounds(&self) -> Bounds {
        if self.direct.lo[0].is_finite() {
            self.direct
        } else {
            self.bounds
        }
    }
}
pub struct Face {
    pub group: usize,
    pub range: std::ops::Range<usize>,
}
// Consecutive faces in the same component are usually spatial neighbours.
// Maintain source order so coincident faces keep the same picking priority.
pub struct Batch {
    pub faces: std::ops::Range<usize>,
    pub group: usize,
    pub center: Point,
    pub radius: Point,
    pub color: Color32,
}
#[derive(Default)]
pub struct Model {
    pub(super) analysis: analysis::Analysis,
    pub batches: Vec<Batch>,
    pub groups: Vec<Group>,
    pub points: Vec<Point>,
    pub faces: Vec<Face>,
    pub skipped: usize,
    palette: HashMap<u32, Color32>,
    pub binary: bool,
}
impl Model {
    pub fn index(&mut self) {
        self.batches.clear();
        for g in &mut self.groups {
            g.batches = usize::MAX..0;
        }
        let mut i = 0;
        while i < self.faces.len() {
            let start = i;
            let group = self.faces[i].group;
            let mut b = Bounds::default();
            while i < self.faces.len() && i < start + 24 && self.faces[i].group == group {
                for &p in &self.points[self.faces[i].range.clone()] {
                    if !p[0].is_nan() {
                        b.add(p);
                    }
                }
                i += 1;
            }
            let range = &mut self.groups[group].batches;
            range.start = range.start.min(self.batches.len());
            range.end = self.batches.len() + 1;
            self.batches.push(Batch {
                faces: start..i,
                group,
                center: b.center(),
                radius: b.size().map(|x| x * 0.5),
                color: self.color(group),
            });
        }
        for i in (1..self.groups.len()).rev() {
            let child = self.groups[i].batches.clone();
            let parent = self.groups[i].parent;
            let range = &mut self.groups[parent].batches;
            range.start = range.start.min(child.start);
            range.end = range.end.max(child.end);
        }
    }
    pub fn color(&self, id: usize) -> Color32 {
        let k = self.groups[id].material;
        let colors = [
            rgb(85, 153, 210),
            rgb(49, 176, 136),
            rgb(242, 163, 43),
            rgb(65, 171, 203),
            rgb(182, 115, 182),
            rgb(213, 91, 70),
            rgb(148, 164, 181),
            rgb(114, 191, 69),
        ];
        self.palette
            .get(&k)
            .copied()
            .unwrap_or(colors[k as usize % colors.len()])
    }
    pub fn path(&self, mut group: usize) -> String {
        let mut names = vec![];
        loop {
            let g = &self.groups[group];
            names.push(g.name.as_str());
            if group == 0 {
                break;
            }
            group = g.parent;
        }
        names.reverse();
        names.join("  /  ")
    }
}

// Binary RVM uses big-endian words and absolute offsets. Text exports
// use the same geometry fields, with one record marker per line.
enum Fields<'a> {
    Bin(&'a [u8]),
    Text(std::str::SplitWhitespace<'a>),
}
impl<'a> Fields<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let Self::Bin(b) = self else { return Err(BAD) };
        let (v, rest) = b.split_at_checked(n).ok_or(BAD)?;
        *b = rest;
        Ok(v)
    }
    fn int(&mut self) -> Result<u32> {
        match self {
            Self::Bin(_) => Ok(u32::from_be_bytes(self.bytes(4)?.try_into().unwrap())),
            Self::Text(t) => t.next().ok_or(BAD)?.parse().map_err(|_| BAD),
        }
    }
    fn float(&mut self) -> Result<f32> {
        let v = match self {
            Self::Bin(_) => f32::from_bits(self.int()?),
            Self::Text(t) => t.next().ok_or(BAD)?.parse().map_err(|_| BAD)?,
        };
        if !v.is_finite() || v.abs() > 1e10 {
            return Err(BAD);
        }
        Ok(v)
    }
    fn vector<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut a = [0.; N];
        for f in &mut a {
            *f = self.float()?
        }
        Ok(a)
    }
    fn name(&mut self) -> Result<String> {
        let n = self.int()? as usize;
        if n > 16384 {
            return Err(BAD);
        }
        let bytes = self.bytes(n * 4)?;
        Ok(
            String::from_utf8_lossy(bytes.split(|&b| b == 0).next().unwrap())
                .trim()
                .to_owned(),
        )
    }
}
// Keep parametric primitive records for export. The display mesh alone loses
// cylinder radii, facet normals, cutouts and the original transformation.
struct Capture<'a> {
    fields: Fields<'a>,
    bytes: Vec<u8>,
}
impl Capture<'_> {
    fn int(&mut self) -> Result<u32> {
        let n = self.fields.int()?;
        self.bytes.extend(n.to_be_bytes());
        Ok(n)
    }
    fn float(&mut self) -> Result<f32> {
        let x = self.fields.float()?;
        self.bytes.extend(x.to_be_bytes());
        Ok(x)
    }
    fn vector<const N: usize>(&mut self) -> Result<[f32; N]> {
        let values = self.fields.vector::<N>()?;
        for x in values {
            self.bytes.extend(x.to_be_bytes());
        }
        Ok(values)
    }
}

struct Parser {
    model: Model,
    group: usize,
    ended: bool,
}
impl Parser {
    fn new(binary: bool) -> Self {
        Self {
            model: Model {
                groups: vec![Group {
                    name: "Model".into(),
                    ..Default::default()
                }],
                binary,
                ..Default::default()
            },
            group: 0,
            ended: false,
        }
    }
    fn begin(&mut self, name: String, material: u32) -> Result<()> {
        let g = &mut self.model.groups;
        let level = g[self.group].level + 1;
        if level > 256 || g.len() > 500_000 || name.len() > 65536 {
            return Err(LIMIT);
        }
        g.push(Group {
            name: if name.is_empty() {
                format!("Group {}", g.len())
            } else {
                name
            },
            material,
            parent: self.group,
            level,
            ..Default::default()
        });
        self.group = g.len() - 1;
        Ok(())
    }
    fn end(&mut self) -> Result<()> {
        if self.group == 0 {
            return Err(BAD);
        }
        let g = &mut self.model.groups;
        let i = self.group;
        g[i].end = g.len();
        let p = g[i].parent;
        if g[i].count > 0 {
            let bounds = g[i].bounds;
            g[p].bounds.add(bounds.lo);
            g[p].bounds.add(bounds.hi);
            g[p].count += g[i].count;
        }
        self.group = p;
        Ok(())
    }
    fn primitive(&mut self, tag: &str, fields: Fields) -> Result<()> {
        let mut f = Capture {
            fields,
            bytes: Vec::with_capacity(116),
        };
        f.int()?;
        let kind = f.int()? as usize;
        if !(1..=11).contains(&kind) {
            self.model.skipped += 1;
            return Ok(());
        }
        let mat = f.vector::<12>()?;
        let _local = f.vector::<6>()?;
        if tag != "PRIM" {
            f.int()?;
        }
        let model = &mut self.model;
        let id = self.group;
        let before = model.faces.len();
        let mut face = |points: &[Point]| -> Result<()> {
            let start = model.points.len();
            if start + points.len() > MAX_VERTS || model.faces.len() > 4_000_000 {
                return Err(LIMIT);
            }
            for &[x, y, z] in points {
                // NaN separators here are internal contour breaks, never file values.
                if x.is_nan() {
                    model.points.push([f32::NAN; 3]);
                    continue;
                }
                let p = std::array::from_fn(|i| {
                    x * mat[i] + y * mat[3 + i] + z * mat[6 + i] + mat[9 + i]
                });
                if p.iter().any(|v| !v.is_finite() || v.abs() > 1e10) {
                    return Err(BAD);
                }
                model.groups[id].bounds.add(p);
                model.groups[id].direct.add(p);
                model.points.push(p);
            }
            model.faces.push(Face {
                group: id,
                range: start..model.points.len(),
            });
            Ok(())
        };
        if kind == 11 {
            for _ in 0..f.int()? {
                let mut polygon = vec![];
                for c in 0..f.int()? {
                    let n = f.int()? as usize;
                    if n < 3 || n + polygon.len() > 200_000 {
                        return Err(BAD);
                    }
                    if c > 0 {
                        polygon.push([f32::NAN; 3]);
                    }
                    for _ in 0..n {
                        polygon.push(f.vector::<3>()?);
                        f.vector::<3>()?;
                    }
                }
                if !polygon.is_empty() {
                    face(&polygon)?
                }
            }
        } else {
            let mut a = [0.; 9];
            for v in &mut a[..PARAMS[kind]] {
                *v = f.float()?
            }
            solid(kind, a, face)?;
        }
        if model.faces.len() > before {
            model.groups[id].count += 1;
            model.groups[id].primitives.push((
                tag.as_bytes().try_into().map_err(|_| BAD)?,
                f.bytes.into_boxed_slice(),
            ));
        }
        Ok(())
    }
    fn binary(&mut self, bytes: &[u8]) -> Result<()> {
        let mut pos = 0;
        while pos < bytes.len() {
            let head = bytes.get(pos..pos + 24).ok_or(BAD)?;
            let mut tag = [0u8; 4];
            for i in 0..4 {
                if head[i * 4..i * 4 + 3] != [0, 0, 0] {
                    return Err(BAD);
                }
                tag[i] = head[i * 4 + 3];
            }
            let tag = std::str::from_utf8(&tag).map_err(|_| BAD)?;
            if tag == "END:" {
                self.ended = true;
                break;
            }
            let next = u32::from_be_bytes(head[16..20].try_into().unwrap()) as usize;
            let mut f = Fields::Bin(bytes.get(pos + 24..next).ok_or(BAD)?);
            match tag {
                "HEAD" => {
                    f.int()?;
                }
                "MODL" => {
                    f.int()?;
                    f.name()?;
                    let name = f.name()?;
                    if !name.is_empty() {
                        self.model.groups[0].name = name;
                    }
                }
                "CNTB" => {
                    f.int()?;
                    let name = f.name()?;
                    let offset = f.vector::<3>()?;
                    self.begin(name, f.int()?)?;
                    self.model.groups[self.group].offset = offset;
                }
                "CNTE" => self.end()?,
                "PRIM" | "INSU" | "OBST" => self.primitive(tag, f)?,
                "COLR" => {
                    f.int()?;
                    let k = f.int()?;
                    let c = f.bytes(3)?;
                    self.model.palette.insert(k, rgb(c[0], c[1], c[2]));
                }
                _ => self.model.skipped += 1,
            }
            pos = next;
        }
        Ok(())
    }
    fn text(&mut self, s: &str) -> Result<()> {
        let mut lines = s.lines().map(str::trim).peekable();
        while let Some(tag) = lines.next() {
            match tag {
                "END:" | "END" => {
                    self.ended = true;
                    break;
                }
                "MODL" => {
                    lines.next().ok_or(BAD)?;
                    lines.next().ok_or(BAD)?;
                    if let Some(name) = lines.next().filter(|v| !v.is_empty()) {
                        self.model.groups[0].name = name.to_owned();
                    }
                }
                "CNTB" => {
                    lines.next().ok_or(BAD)?;
                    let name = lines.next().ok_or(BAD)?;
                    let mut args = vec![];
                    while args.len() < 4 {
                        let row = lines.next().ok_or(BAD)?;
                        args.extend(row.split_whitespace().take(4));
                    }
                    let mat = args[3].parse().map_err(|_| BAD)?;
                    self.begin(name.to_owned(), mat)?;
                    self.model.groups[self.group].offset = std::array::from_fn(|i| {
                        args[i]
                            .parse::<f32>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .unwrap_or(0.)
                    });
                }
                "CNTE" => self.end()?,
                "PRIM" | "INSU" | "OBST" => {
                    let mut body = String::new();
                    while let Some(line) = lines.peek() {
                        if line.starts_with(char::is_alphabetic) {
                            break;
                        }
                        body.push_str(line);
                        body.push(' ');
                        lines.next();
                    }
                    self.primitive(tag, Fields::Text(body.split_whitespace()))?;
                }
                _ => {}
            }
        }
        Ok(())
    }
}
pub fn parse(bytes: &[u8]) -> Result<Model> {
    let binary = bytes.starts_with(&[0, 0, 0, b'H', 0, 0, 0, b'E', 0, 0, 0, b'A', 0, 0, 0, b'D']);
    let mut p = Parser::new(binary);
    if binary {
        p.binary(bytes)?
    } else {
        let s = String::from_utf8_lossy(bytes);
        let s = s.trim_start_matches('\u{feff}').trim_start();
        if !s.starts_with("HEAD") {
            return Err("RVM 또는 REV 파일인지 확인하세요.");
        }
        p.text(s)?
    }
    if !p.ended || p.group != 0 {
        return Err("파일이 끝까지 저장되지 않았습니다.");
    }
    if p.model.faces.is_empty() {
        return Err("표시할 수 있는 RVM 형상이 없습니다.");
    }
    p.model.groups[0].end = p.model.groups.len();
    p.model.index();
    p.model.analysis = analysis::Analysis::scan(&p.model);
    Ok(p.model)
}

fn solid(kind: usize, a: [f32; 9], mut face: impl FnMut(&[Point]) -> Result<()>) -> Result<()> {
    let rect = |w: f32, h: f32, x: f32, y: f32, z: f32| {
        [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
            .map(|[u, v]| [x + w * u * 0.5, y + h * v * 0.5, z])
            .to_vec()
    };
    let ring = |r: f32, z: f32| {
        (0..20)
            .map(|i| {
                let (s, c) = (TAU * i as f32 / 20.).sin_cos();
                [r * c, r * s, z]
            })
            .collect::<Vec<_>>()
    };
    let mut sections = vec![];
    match kind {
        1 | 2 => {
            let (w, h, x, y, d) = if kind == 1 {
                (a[2], a[3], a[4] * 0.5, a[5] * 0.5, a[6])
            } else {
                (a[0], a[1], 0., 0., a[2])
            };
            sections.push(rect(a[0], a[1], -x, -y, -d * 0.5));
            sections.push(rect(w, h, x, y, d * 0.5));
        }
        3 | 4 => {
            let angle = if kind == 3 { a[3] } else { a[2] };
            let n = ((angle.abs() * 6.).ceil() as usize).clamp(2, 48);
            for i in 0..=n {
                let (s, c) = (angle * i as f32 / n as f32).sin_cos();
                let mut sec = if kind == 3 {
                    rect(a[1] - a[0], a[2], (a[1] + a[0]) * 0.5, 0., 0.)
                } else {
                    ring(a[1], 0.)
                };
                for p in &mut sec {
                    let r = p[0] + if kind == 4 { a[0] } else { 0. };
                    *p = [r * c, r * s, p[1]];
                }
                sections.push(sec);
            }
        }
        5 | 6 | 9 => {
            let (r, h, arc, offset) = match kind {
                5 => (a[0], a[1], PI / 2., 0.),
                6 => {
                    if a[1] <= 0. {
                        return Err(BAD);
                    }
                    let r = (a[0] * a[0] + a[1] * a[1]) / (2. * a[1]);
                    (r, r, 2. * a[1].atan2(a[0]), a[1] - r)
                }
                _ => (a[0] * 0.5, a[0] * 0.5, PI, 0.),
            };
            for i in 0..=12 {
                let (s, c) = (arc * i as f32 / 12.).sin_cos();
                sections.push(ring(r * s, offset + h * c));
            }
        }
        7 => {
            for k in 0..2 {
                let mut sec = ring(a[k], 0.);
                let t = k as f32 - 0.5;
                for p in &mut sec {
                    p[2] = a[2] * t + p[0] * a[5 + 2 * k].tan() + p[1] * a[6 + 2 * k].tan();
                    p[0] += a[3] * t;
                    p[1] += a[4] * t;
                }
                sections.push(sec);
            }
        }
        8 => {
            sections.push(ring(a[0], -a[1] * 0.5));
            sections.push(ring(a[0], a[1] * 0.5));
        }
        10 => return face(&[[a[0], 0., 0.], [a[1], 0., 0.]]),
        _ => return Err(BAD),
    }
    if !matches!(kind, 5 | 6 | 9) {
        face(&sections[0])?;
        face(sections.last().unwrap())?;
    }
    for pair in sections.windows(2) {
        let n = pair[0].len();
        for i in 0..n {
            let j = (i + 1) % n;
            face(&[pair[0][i], pair[0][j], pair[1][j], pair[1][i]])?;
        }
    }
    Ok(())
}
