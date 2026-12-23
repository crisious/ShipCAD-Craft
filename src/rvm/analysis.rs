//! Derive design inputs from transformed geometry, keeping the original scene intact.
use super::*;
use model::{Bounds, Point};

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    #[default]
    Hull,
    Outfit,
}
impl Role {
    pub const ALL: [Self; 2] = [Self::Hull, Self::Outfit];
    pub fn label(self) -> &'static str {
        match self {
            Self::Hull => "Hull",
            Self::Outfit => "Outfit",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Hull => "Hull  ·  선체 추가",
            Self::Outfit => "Outfit  ·  의장 추가",
        }
    }
    pub fn color(self) -> Color32 {
        match self {
            Self::Hull => rgb(26, 103, 209),
            Self::Outfit => rgb(0, 125, 112),
        }
    }
    fn other(self) -> Self {
        match self {
            Self::Hull => Self::Outfit,
            Self::Outfit => Self::Hull,
        }
    }
}

#[derive(Default)]
pub struct Analysis {
    pub candidates: Vec<(usize, usize)>,
    pub materials: usize,
}
impl Analysis {
    // Scan once in the parser worker so reclassification never needs another import.
    pub fn scan(model: &Model) -> Self {
        let mut result = Self::default();
        let mut codes = std::collections::HashSet::new();

        for (i, g) in model.groups.iter().enumerate() {
            if g.count == 0 {
                continue;
            }
            codes.insert(g.material);

            if let Some(mut kind) = equipment(&g.name) {
                let [x, y, z] = g.equipment_bounds().size();
                if kind == 2
                    && g.name
                        .trim_start_matches('/')
                        .to_ascii_uppercase()
                        .starts_with("V-")
                    && z > 2.
                    && z > x.max(y) * 1.3
                {
                    kind = 0;
                }
                result.candidates.push((i, kind));
            }
        }
        result.materials = codes.len();
        result
    }
}

fn equipment(name: &str) -> Option<usize> {
    let upper = name.to_ascii_uppercase();
    for (k, word) in ["탱크", "펌프", "밸브", "분전반"].iter().enumerate() {
        if upper.contains(word) {
            return Some(k);
        }
    }
    let mut tokens = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(t) = tokens.next() {
        let code = t.trim_end_matches(|c: char| c.is_ascii_digit());
        let tag = t.len() != code.len()
            || tokens
                .peek()
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()));
        match code {
            "TANK" | "TK" | "VESSEL" => return Some(0),
            "PUMP" | "PMP" => return Some(1),
            "VALVE" | "VLV" => return Some(2),
            "PANEL" | "SWBD" | "DB" | "MCC" => return Some(3),
            "P" if tag => return Some(1),
            "V" if tag => return Some(2),
            _ => {}
        }
    }
    None
}

#[derive(Default)]
pub struct Overlay {
    pub visible: bool,
    size: Point,
    edges: Vec<[Point; 2]>,
}
impl Overlay {
    pub fn available(&self, d: D) -> bool {
        !self.edges.is_empty() && self.size == d[..3]
    }
    pub fn draw(&self, p: &Painter, d: D, project: impl Fn(f32, f32, f32) -> Pos2) {
        if !self.visible || !self.available(d) {
            return;
        }
        for edge in &self.edges {
            p.line_segment(
                edge.map(|[x, y, z]| project(x, y, z)),
                (1., Color32::from_rgba_unmultiplied(0, 154, 111, 172)),
            );
        }
    }
}

pub enum Design {
    Hull(Overlay, Point, f32),
    Outfit(Vec<Point>, bool),
}

#[derive(Default)]
struct Scope {
    bounds: Bounds,
    roots: Vec<usize>,
    shapes: usize,
    skipped: usize,
}
impl Scope {
    fn build(scene: &Scene, role: Role, selected: usize) -> Self {
        let mut scope = Self::default();
        for file in scene.files.iter().filter(|f| f.visible && f.role == role) {
            let id = if selected == 0 {
                file.base
            } else if (file.base..file.base + file.model.groups.len()).contains(&selected) {
                selected
            } else {
                continue;
            };
            let g = scene.group(id);
            if g.count == 0 {
                continue;
            }
            scope.bounds.add(g.bounds.lo);
            scope.bounds.add(g.bounds.hi);
            scope.shapes += g.count;
            scope.skipped += file.model.skipped;
            scope.roots.push(id);
        }
        scope
    }
    fn overlay(&self, scene: &Scene) -> Overlay {
        let size = self.bounds.size();
        let center = self.bounds.center();
        let mut edges = vec![];
        let budget = (6000 / self.roots.len().max(1)).max(1);
        for &id in &self.roots {
            let (file, i) = scene.local(id);
            let m = &file.model;
            let g = &m.groups[i];
            let batches = &m.batches[g.batches.clone()];
            if batches.is_empty() {
                continue;
            }
            let range = batches[0].faces.start..batches.last().unwrap().faces.end;
            let step = range.len().saturating_mul(4).div_ceil(budget).max(1);
            let cap = (edges.len() + budget).min(6000);
            for face in m.faces[range].iter().step_by(step) {
                if edges.len() >= cap {
                    break;
                }
                if !(i..g.end).contains(&face.group) {
                    continue;
                }
                for contour in m.points[face.range.clone()].split(|p| p[0].is_nan()) {
                    for (a, b) in contour.iter().zip(contour.iter().cycle().skip(1)) {
                        if edges.len() >= cap {
                            break;
                        }
                        edges.push([*a, *b].map(|p| {
                            [
                                (p[0] - self.bounds.lo[0]) / size[0],
                                p[1] - center[1],
                                (p[2] - self.bounds.lo[2]) / size[2],
                            ]
                        }));
                    }
                }
            }
        }
        Overlay {
            size,
            edges,
            visible: true,
        }
    }
}

pub fn summary(scene: &Scene, role: Role) -> String {
    let scope = Scope::build(scene, role, 0);
    let n = scope.roots.len();
    if n == 0 {
        return String::new();
    }
    match role {
        Role::Hull => {
            let [l, b, h] = scope.bounds.size();
            format!("Hull  {n}개 · {l:.2} × {b:.2} × {h:.2} m")
        }
        Role::Outfit => {
            let count = scope
                .roots
                .iter()
                .map(|&id| scene.local(id).0.model.analysis.candidates.len())
                .sum::<usize>();
            format!("Outfit  {n}개 · 장비 후보 {count}")
        }
    }
}

pub struct Review {
    role: Role,
    selected: usize,
    single: bool,
    scope: Scope,
    groups: Vec<usize>,
    picks: Vec<(usize, usize)>,
    total: usize,
    append: bool,
    draft: Option<f32>,
}
impl Review {
    pub fn new(scene: &Scene, selected: usize) -> Self {
        let role = if selected > 0 {
            scene.local(selected).0.role
        } else if scene
            .files
            .iter()
            .any(|f| f.visible && f.role == Role::Hull)
        {
            Role::Hull
        } else {
            Role::Outfit
        };
        Self::for_scope(scene, role, selected)
    }
    pub fn by_role(scene: &Scene, role: Role) -> Self {
        Self::for_scope(scene, role, 0)
    }
    fn for_scope(scene: &Scene, role: Role, selected: usize) -> Self {
        let mut r = Self {
            role,
            selected,
            single: selected > 0,
            scope: Scope::default(),
            groups: vec![],
            picks: vec![],
            total: 0,
            append: false,
            draft: None,
        };
        r.refresh(scene);
        r
    }
    fn refresh(&mut self, scene: &Scene) {
        self.scope = Scope::build(
            scene,
            self.role,
            if self.single { self.selected } else { 0 },
        );
        self.groups.clear();
        self.picks.clear();
        self.total = 0;
        self.draft = None;
        if self.role != Role::Outfit {
            return;
        }
        for &id in &self.scope.roots {
            let (file, i) = scene.local(id);
            let range = i..file.model.groups[i].end;
            for &(local, k) in &file.model.analysis.candidates {
                if range.contains(&local) {
                    self.total += 1;
                    if self.picks.len() < 24 {
                        self.picks.push((file.base + local, k));
                    }
                }
            }
            self.groups.extend(
                range
                    .filter(|&j| file.model.groups[j].count > 0)
                    .map(|j| file.base + j),
            );
        }
    }
    fn position(&self, scene: &Scene, id: usize) -> [f32; 2] {
        let center = scene.group(id).equipment_bounds().center();
        let bounds = self.scope.bounds;
        std::array::from_fn(|i| {
            let margin = [6., 10.][i];
            if bounds.size()[i] < 1e-6 {
                50.
            } else {
                ((center[i] - bounds.lo[i]) * 100. / bounds.size()[i]).clamp(margin, 100. - margin)
            }
        })
    }
    fn plan(&self, scene: &Scene) -> Vec<Point> {
        self.picks
            .iter()
            .map(|&(id, k)| {
                let [x, y] = self.position(scene, id);
                [k as f32, x, y]
            })
            .collect()
    }
    fn show(&mut self, scene: &Scene, ui: &mut Ui, d: D, current: usize) -> Option<Design> {
        let mut accept = None;
        ui.set_width(546.);
        ui.horizontal(|ui| {
            for role in Role::ALL {
                let count = scene
                    .files
                    .iter()
                    .filter(|f| f.visible && f.role == role)
                    .count();
                if ui
                    .add_enabled(
                        count > 0,
                        Button::new(format!("{}   {count}", role.label()))
                            .selected(self.role == role),
                    )
                    .clicked()
                    && self.role != role
                {
                    self.role = role;
                    self.single = false;
                    self.refresh(scene);
                }
            }
            if self.selected != 0
                && scene.local(self.selected).0.role == self.role
                && ui.checkbox(&mut self.single, "선택한 그룹만").changed()
            {
                self.refresh(scene);
            }
        });
        if self.scope.shapes == 0 {
            ui.label("분석할 형상이 없습니다.");
            return None;
        }
        let s = self.scope.bounds.size();
        let [l, b, h] = s;
        let title = if self.single {
            scene.path(self.selected)
        } else {
            format!(
                "표시 중인 {} 파일 {}개",
                self.role.label(),
                self.scope.roots.len()
            )
        };
        ui.add(Label::new(RichText::new(title).strong().color(self.role.color())).truncate());
        ui.label(format!(
            "형상 {}개     X {l:.3} m     Y {b:.3} m     Z {h:.3} m",
            self.scope.shapes
        ));
        if self.scope.skipped > 0 {
            ui.colored_label(
                Color32::DARK_RED,
                format!(
                    "원본의 미지원 레코드 {}개가 분석에서 제외되었습니다.",
                    self.scope.skipped
                ),
            );
        }
        ui.separator();
        match self.role {
            Role::Hull => {
                ui.strong("선체 주요 치수  ·  외곽 기준");
                Grid::new("hull-dimensions")
                    .spacing([22., 7.])
                    .show(ui, |ui| {
                        for (i, label) in ["길이 L", "폭 B", "깊이 D"].iter().enumerate() {
                            ui.label(*label);
                            ui.label(format!("{:.2} m   →", d[i]));
                            let ok = (MIN[i]..=MAX[i]).contains(&s[i]);
                            ui.colored_label(
                                if ok { NAVY } else { Color32::DARK_RED },
                                format!("{:.3} m", s[i]),
                            );
                            ui.weak(format!("{}–{} m", MIN[i], MAX[i]));
                            ui.end_row();
                        }
                    });
                let draft = self.draft.get_or_insert(d[3]);
                ui.horizontal(|ui| {
                    ui.label("흘수 T");
                    ui.add(
                        DragValue::new(draft)
                            .speed(0.05)
                            .range(MIN[3]..=MAX[3])
                            .suffix(" m"),
                    );
                });
                ui.label("X 길이 · Y 폭 · Z 높이 기준입니다. 선체 전체와 기준축을 확인하세요.");
                ui.label(
                    "녹색 참조선은 원본의 일부이며 계산에는 기존 선형과 변경한 치수를 사용합니다.",
                );
                let valid = s
                    .iter()
                    .enumerate()
                    .all(|(i, x)| (MIN[i]..=MAX[i]).contains(x))
                    && *draft <= h;
                if !valid {
                    ui.colored_label(
                        Color32::DARK_RED,
                        "치수가 허용 범위 밖이거나 흘수가 깊이보다 큽니다.",
                    );
                }
                if ui.add_enabled(valid, primary("선체 설계에 적용")).clicked() {
                    accept = Some(Design::Hull(self.scope.overlay(scene), s, *draft));
                }
            }
            Role::Outfit => {
                ui.strong(format!(
                    "장비 후보 {}개  ·  선택 {} / 24",
                    self.total,
                    self.picks.len()
                ));
                ui.label("그룹명으로 추정한 종류를 확인하세요. X·Y 중심을 갑판 내 상대 위치로 변환합니다.");
                if self.total > 24 {
                    ui.colored_label(
                        Color32::DARK_RED,
                        "앞의 24개만 선택했습니다. 필요에 따라 제외하고 추가하세요.",
                    );
                }
                ui.horizontal(|ui| {
                    for (width, label) in [
                        (145., "그룹 이름"),
                        (110., "X / Y (%)"),
                        (237., "장비 종류"),
                    ] {
                        ui.add_sized(
                            [width, 18.],
                            Label::new(RichText::new(label).size(12.).color(NAVY)),
                        );
                    }
                });
                ScrollArea::vertical()
                    .id_salt(("outfit-review", self.single))
                    .max_height(188.)
                    .show_rows(ui, 25., self.groups.len(), |ui, range| {
                        for i in range {
                            let id = self.groups[i];
                            let [x, y] = self.position(scene, id);
                            ui.push_id(id, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_sized(
                                        [145., 23.],
                                        Label::new(&scene.group(id).name).truncate(),
                                    )
                                    .on_hover_text(scene.path(id));
                                    ui.add_sized(
                                        [110., 23.],
                                        Label::new(format!("{x:.1} / {y:.1}")),
                                    );
                                    let old = self.picks.iter().position(|p| p.0 == id);
                                    let mut k = old.map(|j| self.picks[j].1).unwrap_or(4);
                                    for (kind, label) in ["탱크", "펌프", "밸브", "분전반", "제외"]
                                        .iter()
                                        .enumerate()
                                    {
                                        if ui
                                            .add_enabled(
                                                old.is_some() || self.picks.len() < 24,
                                                Button::new(*label).selected(k == kind),
                                            )
                                            .clicked()
                                        {
                                            k = kind;
                                        }
                                    }
                                    match old {
                                        Some(j) if k == 4 => {
                                            self.picks.remove(j);
                                        }
                                        Some(j) => self.picks[j].1 = k,
                                        None if k < 4 => self.picks.push((id, k)),
                                        _ => {}
                                    }
                                })
                            });
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button("추정값 복원").clicked() {
                        self.refresh(scene);
                    }
                    if ui.button("모두 제외").clicked() {
                        self.picks.clear();
                    }
                    ui.checkbox(
                        &mut self.append,
                        format!("기존 장비 {current}개 유지하고 추가"),
                    );
                });
                ui.label(
                    "기본은 목록 교체입니다. 배관은 목록 순으로 연결되며 전장 회로는 유지됩니다.",
                );
                let len = self.picks.len() + if self.append { current } else { 0 };
                if len > 24 {
                    ui.colored_label(
                        Color32::DARK_RED,
                        "기존 장비를 포함해 최대 24개까지 배치할 수 있습니다.",
                    );
                }
                if ui
                    .add_enabled(
                        !self.picks.is_empty() && len <= 24,
                        primary("의장 설계에 적용"),
                    )
                    .clicked()
                {
                    accept = Some(Design::Outfit(self.plan(scene), self.append));
                }
            }
        }
        accept
    }
}

impl Viewer {
    pub fn switch_role(&mut self, i: usize) {
        let scene = Arc::make_mut(&mut self.scene);
        let file = &mut scene.files[i];
        file.role = file.role.other();
        scene.reindex();
        self.review = None;
        self.overlay = Default::default();
    }
    pub fn path_choice(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            for role in Role::ALL {
                ui.selectable_value(&mut self.path_role, role, role.label());
            }
        });
    }
    pub fn dialogs(&mut self, ctx: &Context, d: D, current: usize) -> Option<Design> {
        if let Some(paths) = &self.choose_role {
            let mut choice = None;
            let mut open = true;
            Window::new("RVM 리소스 추가")
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .open(&mut open)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    if !paths.is_empty() {
                        ui.label(format!("끌어 놓은 파일 {}개", paths.len()));
                    }
                    ui.label("추가할 파일의 설계 용도를 선택하세요.");
                    for role in Role::ALL {
                        if ui
                            .add_sized(
                                [290., 35.],
                                Button::new(
                                    RichText::new(role.hint()).strong().color(Color32::WHITE),
                                )
                                .fill(role.color()),
                            )
                            .clicked()
                        {
                            choice = Some(role);
                        }
                        ui.small(if role == Role::Hull {
                            "선체 외곽 치수와 참조 형상 분석"
                        } else {
                            "장비 종류와 갑판 배치 분석"
                        });
                        ui.add_space(6.);
                    }
                });
            if let Some(role) = choice {
                let paths = self.choose_role.take().unwrap();
                if paths.is_empty() {
                    self.pick_files(ctx, role);
                } else {
                    for path in paths {
                        self.load(path, role, ctx);
                    }
                }
            } else if !open {
                self.choose_role = None;
            }
        }
        let mut result = None;
        if let Some(r) = &mut self.review {
            let mut open = true;
            Window::new("리소스 분석 결과")
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .resizable(false)
                .collapsible(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    result = r.show(&self.scene, ui, d, current);
                });
            if !open || result.is_some() {
                self.review = None;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OUTFIT: &[u8] = include_bytes!("../../assets/module.rev");
    fn block(x: f32) -> Model {
        let source =
            format!("HEAD\nPRIM\n1 2\n1 0 0 0 1 0 0 0 1 {x} 0 0\n-20 -6 -7 20 6 7\n40 12 14\nEND:");
        model::parse(source.as_bytes()).unwrap()
    }

    #[test]
    fn review_separates_roles_and_visible_bounds() {
        let mut viewer = Viewer::default();
        viewer.finish_import("a.rev".into(), Role::Hull, Ok(block(120.)));
        viewer.finish_import("b.rev".into(), Role::Hull, Ok(block(160.)));
        viewer.finish_import("module.rev".into(), Role::Outfit, model::parse(OUTFIT));
        let hull = Review::new(&viewer.scene, 0);
        assert_eq!(hull.scope.bounds.size(), [80., 12., 14.]);
        assert_eq!(hull.scope.shapes, 2);
        let mut studio = Studio::create(&Context::default(), None, PathBuf::new(), true);
        studio.apply_resource(Design::Hull(
            hull.scope.overlay(&viewer.scene),
            hull.scope.bounds.size(),
            9.,
        ));
        assert_eq!(studio.d[..4], [80., 12., 14., 9.]);
        assert!(studio.rvm.overlay.available(studio.d));
        assert_eq!(studio.prev, INIT);
        assert_eq!(studio.view, 0);
        viewer.change_file(0, false);
        assert_eq!(
            Review::new(&viewer.scene, 0).scope.bounds.size(),
            [40., 12., 14.]
        );
        viewer.switch_role(1);
        let review = Review::new(&viewer.scene, 0);
        assert_eq!(review.role, Role::Outfit);
        assert_eq!(review.scope.shapes, 167);
        viewer.change_file(1, true);
        assert_eq!(Review::new(&viewer.scene, 0).scope.shapes, 166);
    }

    #[test]
    fn nested_equipment_is_mapped_without_pipe_offsets() {
        let mut scene = Scene::default();
        scene
            .add(
                "module.rev".into(),
                Role::Outfit,
                model::parse(OUTFIT).unwrap(),
            )
            .unwrap();
        let review = Review::new(&scene, 0);
        let plan = review.plan(&scene);
        assert_eq!(plan.len(), 8);
        assert_eq!(plan[0][0], 0.);
        assert!((plan[0][2] - 40.).abs() < 0.01);
        assert_eq!(plan[1][0], 1.);
        assert!(outfit::valid(&plan));
        let pump = Review::new(&scene, review.picks[1].0);
        assert_eq!(pump.plan(&scene).len(), 1);
        let mut studio = Studio::create(&Context::default(), None, PathBuf::new(), true);
        studio.apply_resource(Design::Outfit(pump.plan(&scene), false));
        assert!(outfit::valid(&studio.fit.items));
        studio.apply_resource(Design::Outfit(plan.clone(), true));
        assert_eq!(studio.fit.items.len(), 9);
        studio.apply_resource(Design::Outfit(plan.clone(), false));
        assert_eq!(studio.fit.items, plan);
        assert_eq!(studio.view, 8);
        assert_eq!(studio.d, INIT);
    }

    #[test]
    fn unknown_names_require_manual_assignment_and_plan_is_bounded() {
        let mut scene = Scene::default();
        scene
            .add("other.rev".into(), Role::Outfit, block(0.))
            .unwrap();
        let mut review = Review::new(&scene, 0);
        assert!(review.plan(&scene).is_empty());
        review.picks.push((1, 3));
        assert_eq!(review.plan(&scene), vec![[3., 50., 50.]]);
        for i in 0..4 {
            scene
                .add(
                    format!("{i}.rev").into(),
                    Role::Outfit,
                    model::parse(OUTFIT).unwrap(),
                )
                .unwrap();
        }
        let review = Review::new(&scene, 0);
        assert_eq!(review.total, 32);
        assert_eq!(review.plan(&scene).len(), 24);
        assert_eq!(equipment("CONTROL_PANEL_07"), Some(3));
        assert_eq!(equipment("급수펌프"), Some(1));
        assert_eq!(equipment("VLV-202"), Some(2));
    }
}
