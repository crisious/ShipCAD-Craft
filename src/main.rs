mod beam;
mod electric;
mod manager;
mod outfit;
mod review;
use eframe::egui::*;
use std::f32::consts::PI;
type D = [f32; 6];
const INIT: D = [156., 26., 15., 10., 0.8, 7.];
fn width(d: D, x: f32, z: f32) -> f32 {
    let bow = (1. - x.powf(3. + 6. * d[4])).max(0.).powf(1.4 - d[4]);
    let stern = 1. - (1. - x).powi(12) * (0.85 - 0.62 * z);
    d[1] * 0.5 * bow * stern * (1. - (1. - z).powi(6)).sqrt()
}
fn volume(d: D, t: f32, a: f32, b: f32) -> f32 {
    let mut v = 0f64;
    for i in 0..120 {
        for j in 0..160 {
            v += width(
                d,
                a + (b - a) * (i as f32 + 0.5) / 120.,
                t / d[2] * (j as f32 + 0.5) / 160.,
            ) as f64;
        }
    }
    v as f32 * d[0] * (b - a) * t * 2. / 19200.
}
fn mass(d: D) -> f32 {
    volume(d, d[3], 0., 1.) * 1.025
}
struct Studio {
    manager: manager::Manager,
    review: bool,
    reply: String,
    fit: outfit::Fit,
    elec: electric::Panel,
    fill: [f32; 16],
    density: f32,
    beam: beam::Check,
    global: beam::Global,
    layout: [usize; 2],
    block: usize,
    shell: bool,
    decks: bool,
    posts: bool,
    brief: String,
    old_layout: [usize; 2],
    comparison: Option<(D, f32, Vec<f32>)>,
    kg: f32,
    angle: usize,
    cached: D,
    results: (f32, Vec<f32>),
    key: String,
    pending: Option<std::sync::mpsc::Receiver<Result<(D, [usize; 2]), String>>>,
    proposal: Option<(D, [usize; 2])>,
    d: D,
    prev: D,
    view: usize,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    goal: f32,
    plans: Vec<D>,
    msg: String,
    shot: Option<String>,
    frame: u32,
    grid: bool,
    water: bool,
    selected: usize,
}
const MODES: [&str; 11] = [
    "선체 모델",
    "선도",
    "구획 배치",
    "정수력",
    "자동 설계",
    "복원성",
    "선체 구조",
    "적재 계획",
    "의장 설계",
    "계통전장",
    "데이터 관리",
];
fn main() -> eframe::Result {
    let shot = std::env::args().skip_while(|s| s != "--screenshot").nth(1);
    let mut opt = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1340., 840.])
            .with_min_inner_size([940., 640.]),
        ..Default::default()
    };
    if shot.is_some() {
        opt.viewport = opt.viewport.with_active(false);
        #[cfg(windows)]
        {
            opt.viewport = opt.viewport.with_window_level(WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            opt.event_loop_builder = Some(Box::new(|b| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                b.with_activate_ignoring_other_apps(false);
            }));
        }
    }
    eframe::run_native(
        "Hull Studio   —   초기 선박 설계",
        opt,
        Box::new(move |cc| {
            let mut fonts = FontDefinitions::default();
            if let Ok(bytes) = std::fs::read("/System/Library/Fonts/AppleSDGothicNeo.ttc") {
                fonts
                    .font_data
                    .insert("kr".into(), FontData::from_owned(bytes).into());
                fonts
                    .families
                    .get_mut(&FontFamily::Proportional)
                    .unwrap()
                    .push("kr".into());
            }
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.set_visuals(Visuals::light());
            Ok(Box::new(Studio {
                manager: Default::default(),
                review: false,
                reply: review::ANSWER.into(),
                fit: Default::default(),
                elec: Default::default(),
                fill: [0.; 16],
                density: 1.025,
                d: INIT,
                prev: INIT,
                view: 10,
                layout: [4, 7],
                global: Default::default(),
                beam: beam::Check {
                    open: false,
                    values: [10., 1., 200., 4000., 160.],
                },
                old_layout: [4, 7],
                block: 4,
                shell: true,
                decks: true,
                posts: true,
                brief: String::new(),
                yaw: 0.91,
                pitch: 0.29,
                zoom: 1.,
                goal: 30000.,
                plans: vec![],
                msg: "준비".into(),
                shot,
                frame: 0,
                kg: 8.,
                angle: 6,
                comparison: None,
                cached: [0.; 6],
                results: Default::default(),
                key: std::env::var("OPENAI_API_KEY").unwrap_or_default(),
                pending: None,
                proposal: None,
                grid: true,
                water: true,
                selected: 0,
            }))
        }),
    )
}
fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}
const NAVY: Color32 = Color32::from_rgb(31, 65, 105);
fn label(p: &Painter, q: Pos2, s: impl ToString) {
    p.text(q, Align2::LEFT_TOP, s, FontId::proportional(13.), NAVY);
}
fn line(p: &Painter, a: Pos2, b: Pos2, c: Color32) {
    p.line_segment([a, b], (1., c));
}
impl Studio {
    fn hull(&mut self, ui: &mut Ui) {
        let (res, p) = ui.allocate_painter(ui.available_size(), Sense::drag());
        if res.dragged() {
            self.yaw += res.drag_delta().x * 0.008;
            self.pitch = (self.pitch + res.drag_delta().y * 0.007).clamp(-1.45, 1.55);
        }
        if res.hovered() {
            self.zoom =
                (self.zoom * ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp())).clamp(0.35, 5.);
        }
        let r = res.rect;
        let d = self.d;
        let n = d[5] as usize;
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let scale = self.zoom
            * (r.width() * 0.81 / (d[0] * cy.abs() + d[1] * sy.abs())).min(
                r.height() * 0.79 / ((d[0] * sy.abs() + d[1] * cy.abs()) * sp.abs() + d[2] * cp),
            );
        let project = |x: f32, y: f32, z: f32| {
            let a = (x - 0.5) * d[0];
            r.center()
                + vec2(
                    a * cy + y * sy,
                    (-a * sy + y * cy) * sp - (z - 0.5) * d[2] * cp,
                ) * scale
        };
        let pt = |x: f32, u: f32| {
            let z = u.abs().powi(2);
            project(x, width(d, x, z) * u.signum(), z)
        };
        let mut faces = vec![];
        let colors = [
            rgb(228, 138, 54),
            rgb(64, 159, 185),
            rgb(125, 170, 104),
            rgb(196, 105, 100),
        ];
        for i in 0..96 {
            let x = i as f32 / 96.;
            let b = x + 1. / 96.;
            for j in -14..14 {
                let u = j as f32 / 14.;
                let v = u + 1. / 14.;
                let shade = 0.66 + 0.31 * (u.abs() * PI * 0.78).sin();
                let k = (x * n as f32) as usize;
                let c = if self.view == 2 {
                    if self.selected == k + 1 {
                        Color32::YELLOW
                    } else {
                        colors[k % 4]
                    }
                } else if u.abs() < 0.72 {
                    rgb(105, 143, 204)
                } else {
                    rgb(233, 216, 180)
                };
                faces.push((
                    -(x - 0.5) * d[0] * sy
                        + width(d, x, u * u) * u.signum() * cy
                        + (u * u) * d[2] * sp,
                    vec![pt(x, u), pt(b, u), pt(b, v), pt(x, v)],
                    c.gamma_multiply(shade),
                ));
            }
        }
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, f, c) in faces {
            let mut mesh = Mesh::default();
            for v in f {
                mesh.colored_vertex(v, c);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            p.add(mesh);
        }
        if self.water {
            let z = d[3] / d[2];
            let w = d[1] * 0.74;
            p.add(Shape::convex_polygon(
                vec![
                    project(-0.04, -w, z),
                    project(1.05, -w, z),
                    project(1.05, w, z),
                    project(-0.04, w, z),
                ],
                Color32::from_rgba_unmultiplied(44, 161, 235, 43),
                (0.8, rgb(99, 178, 213)),
            ));
        }
        for i in 0..=n {
            let x = i as f32 / n as f32;
            let f: Vec<_> = (-24..=24).map(|j| pt(x, j as f32 / 24.)).collect();
            if i < n {
                p.add(Shape::convex_polygon(
                    f.clone(),
                    Color32::from_rgba_unmultiplied(61, 89, 145, 48),
                    (1., NAVY),
                ));
            }
            p.add(Shape::line(f, (1.2, NAVY)));
        }
        if self.grid {
            for i in 1..48 {
                let x = i as f32 / 48.;
                p.add(Shape::line(
                    (-20..=20).map(|j| pt(x, j as f32 / 20.)).collect(),
                    (0.65, Color32::from_black_alpha(82)),
                ));
            }
        }
        for j in -5i32..=5 {
            if !self.grid && j.abs() != 5 {
                continue;
            }
            p.add(Shape::line(
                (0..=96)
                    .map(|i| pt(i as f32 / 96., j as f32 / 5.))
                    .collect(),
                (if j.abs() == 5 { 1.7 } else { 0.7 }, NAVY),
            ));
        }
        let o = r.left_bottom() + vec2(57., -56.);
        for (v, c, t) in [
            (vec2(cy, -sy * sp), Color32::RED, "X"),
            (vec2(sy, cy * sp), rgb(0, 150, 80), "Y"),
            (vec2(0., -cp), Color32::BLUE, "Z"),
        ] {
            p.arrow(o, v * 46., (2., c));
            label(&p, o + v * 51., t);
        }
        label(
            &p,
            r.min + vec2(12., 10.),
            format!(
                "3D   /   {}     ·     {:.0}% ",
                MODES[self.view],
                self.zoom * 100.
            ),
        );
    }
    fn plot(&self, ui: &mut Ui) {
        let d = self.d;
        let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let r = p.clip_rect().shrink(55.);
        let q = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.bottom() - r.height() * y);
        for i in 0..=20 {
            let x = i as f32 / 20.;
            line(&p, q(x, 0.), q(x, 1.), Color32::LIGHT_GRAY);
            line(&p, q(0., x), q(1., x), Color32::LIGHT_GRAY);
        }
        if self.view == 1 {
            label(&p, q(0., 1.06), "반폭도  /  WATERLINES");
            label(&p, q(0., 0.46), "정면도  /  SECTIONS");
            for i in 1..=16 {
                let z = i as f32 / 16.;
                for s in [-1., 1.] {
                    p.add(Shape::line(
                        (0..=100)
                            .map(|j| {
                                let x = j as f32 / 100.;
                                q(x, 0.76 + s * width(d, x, z) / d[1] * 0.46)
                            })
                            .collect(),
                        (1., rgb(38, 154, 87)),
                    ));
                    p.add(Shape::line(
                        (0..=80)
                            .map(|j| {
                                let h = (j as f32 / 80.).powi(2);
                                q(0.5 + s * width(d, z - 0.03, h) / d[1] * 0.55, h * 0.39)
                            })
                            .collect(),
                        (1., NAVY),
                    ));
                }
            }
        }
    }
    fn search(&mut self) {
        self.plans.clear();
        for ratio in [0.9, 1., 1.1] {
            let mut best = (f32::MAX, self.d);
            for k in 0..=15 {
                let mut a = self.d;
                a[0] = (a[0] * ratio).clamp(20., 400.);
                a[4] = 0.35 + k as f32 * 0.07;
                a[1] = (a[1] * self.goal / mass(a)).clamp(5., 75.);
                let cost = (mass(a) / self.goal - 1.).abs() * 1000.
                    + (a[0] / a[1] - 6.).abs()
                    + 0.3 * (a[4] - self.d[4]).abs();
                if cost < best.0 {
                    best = (cost, a)
                }
            }
            self.plans.push(best.1);
        }
        self.plans.sort_by(|a, b| {
            (mass(*a) - self.goal)
                .abs()
                .total_cmp(&(mass(*b) - self.goal).abs())
        });
    }
}
fn csv(d: D) -> String {
    d.map(|v| v.to_string()).join(",")
}
impl eframe::App for Studio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(file) = &self.shot {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame == 120 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            ctx.input(|i| {
                for e in &i.events {
                    if let Event::Screenshot { image: im, .. } = e {
                        image::save_buffer(
                            file,
                            im.as_raw(),
                            im.width() as _,
                            im.height() as _,
                            image::ColorType::Rgba8,
                        )
                        .unwrap();
                        std::process::exit(0);
                    }
                }
            });
        }
        let path = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .join("design.csv");
        self.review_window(ctx);
        let mut input = None;
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Paste(s) = e {
                    input = Some(s.clone())
                }
            }
        });
        TopBottomPanel::top("menu")
            .frame(Frame::new().fill(rgb(232, 238, 246)).inner_margin(6))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("HULL STUDIO");
                    ui.separator();
                    if ui.button("새 설계").clicked() {
                        self.old_layout = self.layout;
                        self.prev = self.d;
                        self.d = INIT;
                        self.fit = Default::default();
                        self.elec = Default::default();
                        self.fill = [0.; 16];
                        self.density = 1.025;
                        self.layout = [4, 7];
                    }
                    if ui.button("저장").clicked() {
                        self.msg = if std::fs::write(
                            &path,
                            format!(
                                "{},{},{},{},{}",
                                csv(self.d),
                                self.layout[0],
                                self.layout[1],
                                self.density,
                                self.fill.map(|v| v.to_string()).join(",")
                            ),
                        )
                        .is_ok()
                        {
                            if self.fit.save(&path) && self.elec.save(&path) {
                                {
                                    self.archive("설계 저장");
                                    "설계 저장 완료"
                                }
                            } else {
                                "의장·전장 저장 실패"
                            }
                        } else {
                            "저장 실패"
                        }
                        .into();
                    }
                    if ui.button("열기").clicked() {
                        self.fit = outfit::Fit::load(&path);
                        self.elec = electric::Panel::load(&path);
                        input = Some(std::fs::read_to_string(&path).unwrap_or_default());
                    }
                    if ui.button("이전 설계").clicked() {
                        std::mem::swap(&mut self.layout, &mut self.old_layout);
                        std::mem::swap(&mut self.d, &mut self.prev);
                    }
                    ui.separator();
                    for (i, t) in MODES.iter().enumerate() {
                        if ui.selectable_label(self.view == i, *t).clicked() {
                            self.view = i;
                        }
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    for (name, y, h) in [
                        ("등각", 0.62, 0.49),
                        ("측면", 0., 0.),
                        ("평면", 0., 1.55),
                        ("정면", 1.57, 0.),
                    ] {
                        if ui.button(name).clicked() {
                            self.yaw = y;
                            self.pitch = h;
                            self.zoom = 1.;
                            if self.view != 2 && self.view != 6 {
                                self.view = 0
                            }
                        }
                    }
                    ui.separator();
                    ui.checkbox(&mut self.grid, "프레임");
                    ui.checkbox(&mut self.water, "수선면");
                    ui.separator();
                    if ui.button("에이전트 통합 검토").clicked() {
                        self.review = true;
                    }
                    let eq = self.fit.equipment();
                    if !self.elec.rows.is_empty() {
                        if let Err(e) = review::check(self.d, &eq, &self.elec.rows) {
                            if ui
                                .colored_label(Color32::DARK_RED, e)
                                .interact(Sense::click())
                                .clicked()
                            {
                                self.review = true;
                            }
                        } else {
                            ui.colored_label(rgb(0, 120, 80), "펌프 회로 일치");
                        }
                    }
                });
            });
        if let Some(s) = input.filter(|_| !ctx.wants_keyboard_input()) {
            let vals: Vec<_> = s
                .trim()
                .split(',')
                .map(|s| s.trim().parse::<f32>().unwrap_or(f32::NAN))
                .collect();
            if (vals.len() == 6
                || ((vals.len() == 8
                    || (vals.len() == 25
                        && (0.1..=5.).contains(&vals[8])
                        && vals[9..].iter().all(|v| (0.0..=100.).contains(v))))
                    && (1.0..=6.).contains(&vals[6])
                    && (2.0..=24.).contains(&vals[7])
                    && vals[6].fract() == 0.
                    && vals[7].fract() == 0.))
                && vals[..6]
                    .iter()
                    .enumerate()
                    .all(|(i, x)| x.is_finite() && *x >= MIN[i] && *x <= MAX[i])
                && vals[3] <= vals[2]
                && vals[5].fract() == 0.
            {
                self.old_layout = self.layout;
                self.prev = self.d;
                self.d.copy_from_slice(&vals[..6]);
                if vals.len() == 25 {
                    self.density = vals[8];
                    self.fill.copy_from_slice(&vals[9..]);
                } else {
                    self.fill = [0.; 16];
                }
                if vals.len() >= 8 {
                    self.layout = [vals[6] as usize, vals[7] as usize];
                }
                self.msg = "설계 불러오기 완료".into()
            } else {
                self.msg = "설계 데이터 없음 또는 범위 오류".into()
            }
        }
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(&self.msg);
                ui.separator();
                ui.label("개념 설계 추정값   ·   실제 건조 및 운항 판단에 사용 금지");
            });
        });
        SidePanel::left("tree").exact_width(228.).show(ctx, |ui| {
            ui.add_space(6.);
            ui.colored_label(NAVY, "설계 탐색기   /   MODEL");
            ui.separator();
            ui.strong("▾   Vessel 01");
            ScrollArea::vertical().show(ui, |ui| {
                ui.indent("a", |ui| {
                    for i in [0, 10, 9, 8, 6, 1, 2, 7, 3, 5] {
                        if ui
                            .selectable_label(
                                self.view == i,
                                format!("{}    {}", if i == 2 { "▾" } else { "◇" }, MODES[i]),
                            )
                            .clicked()
                        {
                            self.view = i;
                            self.selected = 0;
                        }
                        if i == 2 {
                            ui.indent("b", |ui| {
                                for k in 1..=self.d[5] as usize {
                                    if ui
                                        .selectable_label(
                                            self.selected == k,
                                            format!("C-{k:02}    구획 {k}"),
                                        )
                                        .clicked()
                                    {
                                        self.selected = k;
                                        self.view = 2;
                                    }
                                }
                            });
                        }
                    }
                });
                ui.separator();
                ui.colored_label(NAVY, "주요 치수   /   DIMENSIONS");
                ui.add_space(5.);
                Grid::new("data").spacing([14., 7.]).show(ui, |ui| {
                    for (i, t) in [
                        "길이 L (m)",
                        "폭 B (m)",
                        "깊이 D (m)",
                        "흘수 T (m)",
                        "선형 충실도",
                        "구획 수",
                    ]
                    .iter()
                    .enumerate()
                    {
                        ui.label(*t);
                        let old = self.d;
                        let v = ui.add(
                            DragValue::new(&mut self.d[i])
                                .range(MIN[i]..=MAX[i])
                                .speed(if i == 4 { 0.01 } else { 0.1 })
                                .max_decimals(if i == 5 { 0 } else { 2 }),
                        );
                        if v.drag_started() || v.gained_focus() {
                            self.prev = old;
                        }
                        ui.end_row();
                    }
                });
                self.d[5] = self.d[5].round();
                self.d[3] = self.d[3].min(self.d[2]);
                ui.separator();
                if ui
                    .add_sized(
                        [206., 31.],
                        Button::new(RichText::new("자동 설계 에이전트").color(Color32::WHITE))
                            .fill(NAVY),
                    )
                    .clicked()
                {
                    self.view = 4;
                    self.search();
                }
            });
        });
        let d = self.d;
        let m = mass(d);
        TopBottomPanel::bottom("results")
            .exact_height(90.)
            .show(ctx, |ui| {
                ui.colored_label(NAVY, "계산 결과   /   HYDROSTATICS");
                ui.separator();
                ui.columns(5, |cols| {
                    for (u, (t, s)) in cols.iter_mut().zip([
                        ("배수량", format!("{m:.1} t")),
                        ("침수 체적", format!("{:.1} m³", m / 1.025)),
                        (
                            "방형계수 Cb",
                            format!("{:.3}", m / 1.025 / d[0] / d[1] / d[3]),
                        ),
                        ("건현", format!("{:.2} m", d[2] - d[3])),
                        ("구획 간격", format!("{:.2} m", d[0] / d[5])),
                    ]) {
                        u.label(t);
                        u.heading(s);
                    }
                });
            });
        if self.view == 4 || self.view == 2 {
            SidePanel::right("props").exact_width(270.).show(ctx,|ui|{ ScrollArea::vertical().show(ui,|ui|{
 if self.view==4{ui.heading("자동 설계");ui.label("현재 깊이와 흘수를 유지하고 길이·폭·선형을 탐색합니다.");ui.horizontal(|ui|{ui.label("목표 배수량");ui.add(DragValue::new(&mut self.goal).range(10.0..=800000.).speed(100.).suffix(" t"));});
 if ui.button("후보 계산").clicked(){self.search();}
 for (i,a) in self.plans.iter().enumerate(){ui.separator();ui.strong(format!("안 {}     {:.0} t   ({:+.1}%)",i+1,mass(*a),(mass(*a)/self.goal-1.)*100.));ui.label(format!("L {:.1}   B {:.2}   충실도 {:.2}",a[0],a[1],a[4]));if ui.button("설계 적용").clicked(){self.old_layout=self.layout;self.prev=self.d;self.d=*a;self.msg=format!("설계안 {} 적용",i+1);}}
 ui.separator();ui.strong("OpenAI 직접 연결");
ui.label("설계 요구사항, 현재 치수와 목표 배수량을 전송합니다. API 요금이 발생할 수 있습니다.");
ui.add(TextEdit::multiline(&mut self.brief).desired_rows(2).hint_text("예: 차량 운반선, 갑판 4층, 프레임 간격 3 m"));ui.add(TextEdit::singleline(&mut self.key).password(true).hint_text("API 키 · 이번 실행 동안만 사용"));
if let Some(rx)=&self.pending{
ui.spinner();ctx.request_repaint_after(std::time::Duration::from_millis(150));
match rx.try_recv(){Ok(result)=>{self.pending=None;match result{Ok(a)=>{self.proposal=Some(a);self.msg="AI 제안 도착".into()},Err(e)=>self.msg=e}},Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.pending=None;self.msg="요청 중단".into()},_=>{}}
}else if ui.add_enabled(!self.key.trim().is_empty(),Button::new("AI 설계 요청")).clicked(){
let (tx,rx)=std::sync::mpsc::channel();self.pending=Some(rx);self.proposal=None;let key=self.key.trim().to_owned();let goal=self.goal;
let brief=self.brief.clone();self.msg="AI 설계 중".into();std::thread::spawn(move||{let _=tx.send(suggest(brief,key,d,goal));});
}
if let Some((a,layout))=self.proposal{ui.label(format!("갑판 {}층 · 프레임 간격 {:.2} m",layout[0],a[0]/a[5]/layout[1] as f32));ui.strong(format!("AI 제안   {:.0} t",mass(a)));ui.label(format!("L {}  B {}  D {}  T {}  충실도 {}  구획 {}",a[0],a[1],a[2],a[3],a[4],a[5]));if ui.button("AI 제안 적용").clicked(){self.old_layout=self.layout;self.prev=self.d;self.layout=layout;self.view=6;self.d=a;self.msg="AI 설계 적용".into();}}
ui.separator();
 if ui.button("요청 복사").clicked(){ctx.copy_text(format!("개념 선박 목표 {}t. 현재 L,B,D,T(m),충실도,구획수 {}. 범위 {:?} ~ {:?}. T<=D. 개선안 숫자 6개만 CSV 한 줄로 반환",self.goal,csv(d),MIN,MAX));}
 if ui.button("응답 붙여넣기").clicked(){ctx.send_viewport_cmd(ViewportCommand::RequestPaste);}
 }else{ui.heading("구획별 총 체적");for k in 0..d[5] as usize{let v=volume(d,d[2],k as f32/d[5],(k+1)as f32/d[5]);if ui.selectable_label(self.selected==k+1,format!("C-{:02}         {v:.1} m³",k+1)).clicked(){self.selected=k+1;}}}
 });});
        }
        CentralPanel::default()
            .frame(Frame::new().fill(rgb(251, 252, 254)))
            .show(ctx, |ui| {
                if self.view == 10 {
                    self.data_ui(ui)
                } else if self.view == 9 {
                    self.elec.show(ui, self.d, &mut self.fit, &mut self.key)
                } else if self.view == 8 {
                    self.fit.show(ui, self.d, &mut self.key)
                } else if self.view == 7 {
                    self.loading(ui)
                } else if self.view == 3 {
                    self.hydro(ui)
                } else if self.view == 6 {
                    self.structure(ui)
                } else if self.view == 5 {
                    self.stability_ui(ui)
                } else if matches!(self.view, 1 | 3) {
                    self.plot(ui)
                } else {
                    self.hull(ui)
                }
            });
    }
}
const MIN: D = [20., 5., 2., 1., 0.35, 2.];
const MAX: D = [400., 75., 45., 40., 1.4, 16.];

fn suggest(brief: String, key: String, d: D, goal: f32) -> Result<(D, [usize; 2]), String> {
    let body = serde_json::json!({"model":"gpt-4.1-mini","messages":[{"role":"user","content":format!("Propose a concept ship L,B,D,T,fullness,compartments. Current {:?} displaces {} tonnes. Target {} tonnes. Preserve D,T. Bounds {:?} to {:?}. Integer compartments. Append integer deck count (1 to 6) and integer frame bays per compartment (2 to 24). User design preferences: {brief}. Return ONLY a JSON array of eight numbers.",d,mass(d),goal,MIN,MAX)}]});
    let v = request(key, body)?;
    let raw: [f32; 8] =
        serde_json::from_str(v["choices"][0]["message"]["content"].as_str().unwrap_or(""))
            .map_err(|_| "AI 형식 오류 · 다시 시도하세요")?;
    let a: D = raw[..6].try_into().unwrap();
    if raw[6].fract() != 0.
        || raw[7].fract() != 0.
        || !(1.0..=6.).contains(&raw[6])
        || !(2.0..=24.).contains(&raw[7])
    {
        return Err("구조 제안 범위 오류".into());
    }
    if (0..6).all(|i| (MIN[i]..=MAX[i]).contains(&a[i])) && a[3] <= a[2] && a[5].fract() == 0. {
        Ok((a, [raw[6] as usize, raw[7] as usize]))
    } else {
        Err("AI 제안 범위 오류".into())
    }
}
fn stability(d: D) -> (f32, Vec<f32>) {
    solve(d, width)
}
fn solve(d: D, beam: fn(D, f32, f32) -> f32) -> (f32, Vec<f32>) {
    // Combine equal-height strips along length. Solve water level at constant immersed volume.
    let mut strips = Vec::new();
    let mut vol = 0f64;
    let mut moment = 0.;
    let mut inertia = 0f64;
    for i in 0..120 {
        let x = (i as f32 + 0.5) / 120.;
        inertia += (2. * beam(d, x, d[3] / d[2])).powi(3) as f64 / 12.;
        for k in 0..160 {
            let z = (k as f32 + 0.5) / 160.;
            strips.push((beam(d, x, z), z * d[2]));
            let h = z * d[3];
            let dv = 2. * beam(d, x, h / d[2]) * d[3] / 160.;
            vol += dv as f64;
            moment += (dv * h) as f64;
        }
    }
    let km = (moment + inertia) / vol;
    let mut curve = vec![0.];
    for deg in (5..=90).step_by(5) {
        let (s, c) = (deg as f32).to_radians().sin_cos();
        let mut lo = -d[1];
        let mut hi = d[2] + d[1];
        let mut arm = 0.;
        for _ in 0..19 {
            let h = (lo + hi) * 0.5;
            let mut area = 0f64;
            let mut m = 0.;
            for &(w, z) in &strips {
                let y = ((z * c - h) / s).clamp(-w, w);
                area += (w - y) as f64;
                m += (w - y) as f64 * ((w + y) * 0.5 * c + z * s) as f64;
            }
            arm = m / area.max(1e-8);
            if area * d[2] as f64 / 160. < vol {
                lo = h
            } else {
                hi = h
            }
        }
        curve.push(arm as f32);
    }
    (km as f32, curve)
}
impl Studio {
    fn stability_ui(&mut self, ui: &mut Ui) {
        if self.cached != self.d {
            self.results = stability(self.d);
            self.cached = self.d;
        }
        let (km, arms) = &self.results;
        ui.add_space(14.);
        ui.horizontal(|ui| {
            ui.heading("  횡복원성   /   GZ");
            ui.label("무게중심 KG");
            ui.add(
                DragValue::new(&mut self.kg)
                    .speed(0.05)
                    .range(0.0..=80.)
                    .suffix(" m"),
            );
            ui.label(format!("KM {km:.2} m    GM {:+.2} m", km - self.kg));
        });
        let gz: Vec<_> = arms
            .iter()
            .enumerate()
            .map(|(i, a)| a - self.kg * (i as f32 * 5.).to_radians().sin())
            .collect();
        let max = gz.iter().copied().fold(0.1, f32::max);
        let min = gz.iter().copied().fold(-0.1, f32::min);
        ui.horizontal(|ui| {
            ui.add(
                Slider::new(&mut self.angle, 0..=18)
                    .custom_formatter(|x, _| format!("{}°", x * 5.))
                    .text("경사각"),
            );
            ui.strong(format!(
                "GZ {:+.3} m    복원 모멘트 {:+.0} kN·m",
                gz[self.angle],
                gz[self.angle] * mass(self.d) * 9.80665
            ));
        });
        ui.label("   KG 기본값 8 m는 예시입니다. 밀폐 선체 · 중심선상 무게중심 · 트림 고정 · 침수 및 자유수면 효과 제외");
        if ui
            .button("실선 비교  /  Golden Ray · LOADCOM 공개 결과")
            .clicked()
        {
            let d = golden_ray();
            let (k, a) = stability(d);
            self.comparison = Some((d, k - 18.2, a));
        }
        if let Some((d, gm, a)) = &self.comparison {
            let mut open = true;
            Window::new("실선 비교   /   Golden Ray").open(&mut open).default_width(510.).show(ui.ctx(),|ui|{
 ui.strong("브런즈윅 출항 조건 · 현재 편집 선박과 별도 계산");
 ui.label("수선간장 188.70 m · 폭 35.40 m · 깊이 36.25 m · 흘수 9.40 m");
 ui.label(format!("KG 18.20 m (미 해안경비대 추정) · 배수량 34,609 t에 맞춘 충실도 {:.4}",d[4]));
 ui.separator();
 Grid::new("benchmark").striped(true).spacing([22.,9.]).show(ui,|ui|{
 for t in ["항목","앱 근사값","공개 결과","차이 (앱 − 공개)"]{ui.strong(t);}ui.end_row();
 for (name,v,b) in [("GM · LOADCOM",*gm,1.81),("GM · 미 해안경비대",*gm,1.76),("GZ 30° · LOADCOM",a[6]-9.1,-0.03)]{
 ui.label(name);ui.label(format!("{v:.2} m"));ui.label(format!("{b:.2} m"));ui.colored_label(Color32::DARK_RED,format!("{:+.2} m",v-b));ui.end_row();
 }
 });
 ui.separator();ui.colored_label(Color32::DARK_RED,"GM 부호 불일치 · 실선 복원성 판정에 사용 금지");
 ui.label("배수량만 맞춘 단순 선형입니다. 실제 선체 단면과 탱크 자유수면, 트림을 재현하지 않았습니다. 자매선의 공개 재계산 결과와 비교했으며 선급 승인 검증은 아닙니다.");
 ui.hyperlink_to("NTSB MAR-21/03 · 그림 18 및 사고 분석","https://www-s.ntsb.gov/investigations/AccidentReports/Reports/MAR2103.pdf");
 ui.separator();
 ui.strong("검증 자료실  /  NTSB DCA19FM048");
 ui.hyperlink_to("사건 문서 목록 열기 · 아래 번호로 검색","https://data.ntsb.gov/Docket/?NTSBNumber=DCA19FM048");
 ui.hyperlink_to("미 해안경비대 조사 보고서","https://www.dco.uscg.mil/Portals/9/DCO%20Documents/5p/CG-5PC/INV/docs/documents/GOLDEN_RAY_ROI_Redacted_FINAL.pdf");
 ui.label("선체 · 29번 용량도만으로는 선체 단면 복원 불가");
 ui.label("적재 · 34번 화물 배치도, 58번 연료 기록, 88번 IMACS 관련 서신");
 ui.label("계산 · 26번 적재계산기 증서, 68~69번 자매선 재계산, 83번 해안경비대 분석");
 ui.label("원본 선형, 전체 탱크 실측표, 본선 동일 조건 승인 계산서 미확보");
 if ui.button("선주·선급에 보낼 원자료 요청서 복사").clicked(){
 ui.ctx().copy_text(REQUEST.into());self.msg="요청서를 복사했습니다".into();}
 ui.collapsing("요청 내용 확인",|ui|{ui.label(REQUEST);});
 ui.hyperlink_to("선박 제원 · Capacity Plan","https://data.ntsb.gov/Docket/Document/docBLOB?FileExtension=pdf&FileName=Golden+Ray+Capacity+Plan_Redacted-Rel.pdf&ID=9008769");
 });
            if !open {
                self.comparison = None;
            }
        }
        let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let r = p.clip_rect().shrink2(vec2(65., 45.));
        let q = |i: usize, v: f32| {
            pos2(
                r.left() + r.width() * i as f32 / 18.,
                r.bottom() - r.height() * (v - min) / (max - min),
            )
        };
        for i in 0..=8 {
            let v = min + (max - min) * i as f32 / 8.;
            line(&p, q(0, v), q(18, v), Color32::LIGHT_GRAY);
            label(&p, q(0, v) - vec2(53., 7.), format!("{v:.2}"));
        }
        for i in (0..=18).step_by(2) {
            line(&p, q(i, min), q(i, max), Color32::LIGHT_GRAY);
            label(&p, q(i, min) + vec2(-6., 8.), format!("{}°", i * 5));
        }
        line(&p, q(0, 0.), q(18, 0.), NAVY);
        for i in 1..=18 {
            p.line_segment(
                [q(i - 1, gz[i - 1]), q(i, gz[i])],
                (
                    2.5,
                    if gz[i] < 0. {
                        Color32::RED
                    } else {
                        rgb(12, 146, 99)
                    },
                ),
            );
        }
        p.circle_filled(q(self.angle, gz[self.angle]), 5., NAVY);
    }
}
#[test]
fn restoring() {
    let (km, g) = stability(INIT);
    assert!((g[1] / 5f32.to_radians().sin() - km).abs() < 0.2);
    assert!(g.iter().all(|a| a.is_finite()));
}
#[cfg(test)]
mod validation {
    use super::*;
    #[test]
    fn box_hull() {
        let (km, kn) = solve(INIT, |d, _, _| d[1] / 2.);
        let bm = 26f32.powi(2) / 120.;
        let mut worst = 0f32;
        for i in 0..=4 {
            let a = (5. * i as f32).to_radians();
            let exact = (5. + bm + 0.5 * bm * a.tan().powi(2)) * a.sin();
            worst = worst.max((kn[i] - exact).abs());
        }
        println!(
            "box KM error {} GZ max 0-20 {} 90 {}",
            (km - 5. - bm).abs(),
            worst,
            (kn[18] - 7.5).abs()
        );
        assert!((km - 5. - bm).abs() < 0.001 && worst < 0.002 && (kn[18] - 7.5).abs() < 0.001);
    }
    // Independent integration by clipping each transverse polygon at the inclined waterline.
    fn reference(d: D) -> (f64, Vec<f64>, f64) {
        let mut sections = vec![];
        let mut inertia = 0.;
        for i in 0..160 {
            let x = (i as f32 + 0.5) / 160.;
            inertia += (2. * width(d, x, d[3] / d[2]) as f64).powi(3) / 12.;
            let mut pts = vec![];
            for j in -160i32..=160 {
                let t = (j as f64 / 160.).powi(2);
                pts.push((
                    j.signum() as f64 * width(d, x, t as f32) as f64,
                    t * d[2] as f64,
                ));
            }
            sections.push(pts);
        }
        let submerged = |angle: f64, h: f64| {
            let (s, c) = angle.sin_cos();
            let (mut area, mut mx, mut mz) = (0., 0., 0.);
            for pts in &sections {
                let mut a = *pts.last().unwrap();
                let mut edge = |p: (f64, f64), q: (f64, f64)| {
                    let cross = p.0 * q.1 - q.0 * p.1;
                    area += cross;
                    mx += cross * (p.0 + q.0);
                    mz += cross * (p.1 + q.1);
                };
                let mut last = None;
                let mut first = None;
                for &b in pts {
                    let u = a.1 * c - a.0 * s - h;
                    let v = b.1 * c - b.0 * s - h;
                    let mut push = |p| {
                        if let Some(q) = last {
                            edge(q, p)
                        } else {
                            first = Some(p)
                        }
                        last = Some(p);
                    };
                    if (u < 0.) != (v < 0.) {
                        let f = u / (u - v);
                        push((a.0 + f * (b.0 - a.0), a.1 + f * (b.1 - a.1)));
                    }
                    if v < 0. {
                        push(b)
                    }
                    a = b;
                }
                if let (Some(p), Some(q)) = (last, first) {
                    edge(p, q)
                }
            }
            (area / 2., (mx * c + mz * s) / (3. * area), mz / 6.)
        };
        let (vol, _, moment) = submerged(0., d[3] as f64);
        let mut out = vec![0.];
        for i in 1..=18 {
            let angle = (i as f64 * 5.).to_radians();
            let (mut l, mut r) = (-80., 130.);
            for _ in 0..32 {
                let h = (l + r) / 2.;
                if submerged(angle, h).0 < vol {
                    l = h
                } else {
                    r = h
                }
            }
            out.push(submerged(angle, l).1);
        }
        (
            (moment + inertia) / vol,
            out,
            vol * d[0] as f64 / 160. * 1.025,
        )
    }
    #[test]
    fn compare() {
        let (km, kn) = stability(INIT);
        let (k, g, m) = reference(INIT);
        let mut worst = 0f64;
        for i in 0..19 {
            worst = worst.max((kn[i] as f64 - g[i]).abs());
        }
        println!(
            "KM {km} ref {k} GM error {} GZ max {worst} displacement {} ref {m}",
            (km as f64 - k).abs(),
            mass(INIT)
        );
        assert!(worst < 0.005 && (km as f64 - k).abs() < 0.005);
    }
}

// NTSB MAR-21/03, Brunswick departure and Fig. 18. Capacity plan ID 9008769.
// Fit only displacement. No stability outputs are used in the fit.
fn golden_ray() -> D {
    let mut d = [188.70, 35.40, 36.25, 9.4, 0.8, 7.];
    let (mut l, mut h) = (MIN[4], MAX[4]);
    for _ in 0..22 {
        d[4] = (l + h) * 0.5;
        if mass(d) < 34609. { l = d[4] } else { h = d[4] }
    }
    d
}
#[test]
fn published_case() {
    let d = golden_ray();
    let (k, a) = stability(d);
    println!(
        "d {d:?} displacement {} GM {} GZ30 {}",
        mass(d),
        k - 18.2,
        a[6] - 9.1
    );
    assert!((mass(d) - 34609.).abs() < 1.);
}

const REQUEST:&str="골든레이호(IMO 9775816) 2019년 9월 8일 미국 브런즈윅 출항 직전 복원성 검증용 자료를 요청드립니다. 공유 가능한 범위에서 아래 자료와 각 자료의 기준 시각, 단위, 개정 번호를 부탁드립니다.

1. 준공 선형도 및 오프셋 표 또는 3차원 선체 모델, 좌표 원점과 축 방향, 수밀 구획 및 침수 개구부 위치, 정수력표와 KN 곡선
2. 출항 당시 탱크별 IMACS 기록과 검측표, 탱크 번호·액종·액위·밀도·부피·중량·무게중심 XYZ·자유수면 모멘트 및 탱크 용적표, 경하중량과 중심, 화물별 중량과 위치
3. 위 입력 조건으로 본선 선급 승인 적재계산기에서 산출한 입력 및 결과 보고서, 승인 증서와 프로그램 버전, 해수 밀도·선수/선미 흘수·트림·배수량·KG·KM·자유수면 보정 전후 GM·경사각별 GZ와 적용 기준

원본과 사고 후 재구성 자료를 구분하고 추정 또는 누락 항목을 명시해 주시면 감사하겠습니다.";

impl Studio {
    fn structure(&mut self, ui: &mut Ui) {
        let n = self.d[5] as usize;
        self.block = self.block.min(n).max(1);
        ui.horizontal_wrapped(|ui| {
            ui.label("블록");
            ui.add(DragValue::new(&mut self.block).range(1..=n));
            ui.label("갑판 수");
            ui.add(DragValue::new(&mut self.layout[0]).range(1..=6));
            ui.label("프레임 간격 수");
            ui.add(DragValue::new(&mut self.layout[1]).range(2..=24));
            ui.checkbox(&mut self.shell, "외판");
            ui.checkbox(&mut self.decks, "갑판");
            ui.checkbox(&mut self.posts, "기둥");
            if ui.button("선체 종강도").clicked() {
                self.global.open = true;
            }
            if ui.button("강도 검토").clicked() {
                self.beam.open = true;
            }
            if ui.button("AI 구조 설계").clicked() {
                self.view = 4;
            }
            if ui.button("자동 배치").clicked() {
                self.layout = [
                    (self.d[2] / 4.).round().clamp(1., 6.) as usize,
                    (self.d[0] / self.d[5] / 3.).round().clamp(2., 24.) as usize,
                ];
            }
        });
        let d = self.d;
        let [levels, bays] = self.layout;
        let l = d[0] / d[5];
        self.global.show(ui.ctx(), d);
        self.beam.show(ui.ctx(), (l / bays as f32) as f64);
        ui.label(format!("  B-{:02}    길이 {:.2} m    층고 {:.2} m    프레임 간격 {:.2} m    |    개념 배치 · 선급 판정 보류",self.block,l,d[2]/levels as f32,l/bays as f32));
        let (res, p) = ui.allocate_painter(ui.available_size(), Sense::drag());
        if res.dragged() {
            self.yaw += res.drag_delta().x * 0.008;
            self.pitch = (self.pitch + res.drag_delta().y * 0.007).clamp(-1.45, 1.55);
        }
        if res.hovered() {
            self.zoom =
                (self.zoom * ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp())).clamp(0.35, 5.);
        }
        let r = res.rect;
        p.rect_filled(r, 0., rgb(59, 67, 77));
        let (s, c) = self.yaw.sin_cos();
        let (t, u) = self.pitch.sin_cos();
        let k = self.zoom
            * 0.86
            * (r.width() / (l * c.abs() + d[1] * s.abs()))
                .min(r.height() / ((l * s.abs() + d[1] * c.abs()) * t.abs() + d[2] * u));
        let pt = |x: f32, y: f32, z: f32| {
            let w = width(d, ((self.block - 1) as f32 + x) / d[5], z);
            let a = (x - 0.5) * l;
            let b = w * y;
            let h = (z - 0.5) * d[2];
            (
                r.center() + vec2(a * c + b * s, (-a * s + b * c) * t - h * u) * k,
                (-a * s + b * c) * u + h * t,
            )
        };
        let mut items = vec![];
        let mut add = |points: Vec<(Pos2, f32)>, color: Color32, size: f32| {
            let depth = points.iter().map(|v| v.1).sum::<f32>() / points.len() as f32;
            let v: Vec<_> = points.into_iter().map(|v| v.0).collect();
            let sh = if size > 0. {
                Shape::line(v, (size, color))
            } else {
                Shape::convex_polygon(v, color, (0.6, color.gamma_multiply(0.75)))
            };
            items.push((depth, sh));
        };
        let cyan = rgb(55, 199, 228);
        let gold = rgb(255, 189, 41);
        for i in 0..=bays {
            let x = i as f32 / bays as f32;
            let b = (i + 1) as f32 / bays as f32;
            for side in [-1., 1.] {
                for j in 0..16 {
                    let z = (j as f32 / 16.).powi(2);
                    let h = ((j + 1) as f32 / 16.).powi(2);
                    if i < bays && self.shell && (side * c < 0. || h < 0.16) {
                        add(
                            vec![
                                pt(x, side, z),
                                pt(b, side, z),
                                pt(b, side, h),
                                pt(x, side, h),
                            ],
                            rgb(15, 88 + j * 4, 144 + j * 4),
                            0.,
                        );
                    }
                    if self.grid {
                        add(
                            vec![
                                pt(x, side, z),
                                pt(x, side, h),
                                pt(x, side * 0.92, h),
                                pt(x, side * 0.92, z),
                            ],
                            cyan,
                            0.,
                        );
                    }
                }
                if self.posts && i > 0 && i < bays {
                    for j in 0..levels {
                        let z = j as f32 / levels as f32;
                        let h = (j + 1) as f32 / levels as f32;
                        add(
                            vec![pt(x, side * 0.46, z.max(0.055)), pt(x, side * 0.46, h)],
                            gold,
                            (k * 0.46).max(2.),
                        );
                    }
                }
            }
            for j in 1..=levels {
                let z = j as f32 / levels as f32;
                if self.decks && i < bays && j < levels {
                    for m in -4..4 {
                        let y = m as f32 / 4.;
                        let e = y + 0.25;
                        add(
                            vec![pt(x, y, z), pt(b, y, z), pt(b, e, z), pt(x, e, z)],
                            rgb(23, 109, 138),
                            0.,
                        );
                    }
                }
                if self.grid {
                    for m in -4..4 {
                        let y = m as f32 / 4.;
                        add(
                            vec![
                                pt(x, y, z - 0.025),
                                pt(x, y + 0.25, z - 0.025),
                                pt(x, y + 0.25, z),
                                pt(x, y, z),
                            ],
                            cyan,
                            0.,
                        );
                    }
                }
                if i < bays {
                    for y in [-1., -0.46, 0., 0.46, 1.] {
                        add(
                            vec![pt(x, y, z), pt(b, y, z)],
                            if y == 0. { rgb(251, 87, 48) } else { cyan },
                            (k * 0.18).max(1.5),
                        );
                    }
                }
            }
        }
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.extend(items.into_iter().map(|v| v.1));
        p.text(
            r.min + vec2(14., 12.),
            Align2::LEFT_TOP,
            format!("BLOCK   {:02}    /    STRUCTURE", self.block),
            FontId::monospace(14.),
            Color32::WHITE,
        );
    }
}
fn hydro_row(d: D, t: f32) -> [f32; 5] {
    let v = volume(d, t, 0., 1.);
    let area = (0..200)
        .map(|i| width(d, (i as f32 + 0.5) / 200., t / d[2]))
        .sum::<f32>()
        * d[0]
        / 100.;
    [t, v * 1.025, v, area, area * 0.01025]
}
impl Studio {
    fn hydro(&self, ui: &mut Ui) {
        let d = self.d;
        let rows: Vec<_> = (0..=10)
            .map(|i| hydro_row(d, d[3] * i as f32 / 10.))
            .collect();
        let colors = [
            NAVY,
            rgb(20, 103, 203),
            rgb(178, 70, 159),
            rgb(14, 151, 99),
            rgb(229, 118, 30),
        ];
        let names = ["흘수 m", "배수량 t", "체적 m³", "수선면 m²", "TPC t/cm"];
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.heading("정수력 곡선");
            for i in [1, 3, 4] {
                ui.colored_label(colors[i], names[i]);
            }
            if ui.button("표 복사").clicked() {
                let mut data = names.join("\t");
                for row in &rows {
                    data.push('\n');
                    data += &row.map(|v| format!("{v:.3}")).join("\t");
                }
                ui.ctx().copy_text(data);
            }
        });
        ui.label(
            "   세로축은 흘수(m) · 가로축은 각 항목의 설계 흘수 값 대비 비율 · 해수 1.025 t/m³",
        );
        let (res, p) = ui.allocate_painter(
            vec2(ui.available_width(), ui.available_height() * 0.48),
            Sense::hover(),
        );
        let r = res.rect.shrink2(vec2(58., 26.));
        let q = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.bottom() - r.height() * y);
        for i in 0..=10 {
            let a = i as f32 / 10.;
            line(&p, q(a, 0.), q(a, 1.), Color32::LIGHT_GRAY);
            line(&p, q(0., a), q(1., a), Color32::LIGHT_GRAY);
            label(&p, q(a, 0.) + vec2(-10., 3.), format!("{}%", i * 10));
            label(&p, q(0., a) - vec2(42., 8.), format!("{:.1}", a * d[3]));
        }
        for j in [1, 3] {
            let pts = rows
                .iter()
                .map(|row| q(row[j] / rows[10][j], row[0] / d[3]))
                .collect();
            p.add(Shape::line(pts, (2., colors[j])));
        }
        ui.separator();
        ScrollArea::vertical().show(ui, |ui| {
            Grid::new("hydro")
                .striped(true)
                .min_col_width(ui.available_width() / 5.6)
                .show(ui, |ui| {
                    for i in 0..5 {
                        ui.colored_label(colors[i], names[i]);
                    }
                    ui.end_row();
                    for row in rows {
                        for x in row {
                            ui.label(format!("{x:.2}"));
                        }
                        ui.end_row();
                    }
                });
        });
    }
    fn loading(&mut self, ui: &mut Ui) {
        let d = self.d;
        let n = d[5] as usize;
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            ui.heading("구획별 적재 계획");
            ui.label("밀도");
            ui.add(
                DragValue::new(&mut self.density)
                    .speed(0.005)
                    .range(0.1..=5.)
                    .suffix(" t/m³"),
            );
            for (name, v) in [("비우기", 0.), ("절반", 50.), ("가득", 100.)] {
                if ui.button(name).clicked() {
                    self.fill[..n].fill(v);
                }
            }
        });
        ui.label("   선미 → 선수   /   총 구획 체적 기준 · 내부 구조물 공제 전 · 흘수와 복원성에 자동 반영되지 않음");
        let caps: Vec<_> = (0..n)
            .map(|i| volume(d, d[2], i as f32 / d[5], (i + 1) as f32 / d[5]))
            .collect();
        let (res, p) = ui.allocate_painter(
            vec2(ui.available_width(), ui.available_height() * 0.43),
            Sense::click(),
        );
        let r = res.rect.shrink2(vec2(35., 18.));
        let q = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
        if res.clicked() {
            if let Some(pt) = res.interact_pointer_pos() {
                if r.contains(pt) {
                    self.selected =
                        1 + (((pt.x - r.left()) / r.width() * d[5]) as usize).min(n - 1);
                }
            }
        }
        let mut total = 0.;
        for i in 0..n {
            let a = i as f32 / d[5];
            let b = (i + 1) as f32 / d[5];
            let f = self.fill[i] / 100.;
            total += caps[i] * f * self.density;
            let c = if self.selected == i + 1 {
                rgb(255, 174, 43)
            } else {
                rgb(27, 178, 132)
            };
            for (low, high, col) in [(0., 0.42, rgb(206, 220, 234)), (0.42 * (1. - f), 0.42, c)] {
                p.rect_filled(Rect::from_two_pos(q(a, low), q(b, high)), 0., col);
            }
            line(&p, q(a, 0.), q(a, 0.42), NAVY);
            label(
                &p,
                q((a + b) / 2., 0.15) - vec2(13., 0.),
                format!("{:.0}%", self.fill[i]),
            );
            let mut pts = vec![];
            for s in [-1., 1.] {
                for j in 0..=24 {
                    let x = if s < 0. { a } else { b } + s * (a - b) * j as f32 / 24.;
                    pts.push(q(x, 0.78 + s * 0.42 * width(d, x, 1.) / d[1]));
                }
            }
            p.add(Shape::convex_polygon(
                pts,
                if f == 0. { Color32::LIGHT_GRAY } else { c },
                (1., NAVY),
            ));
            label(
                &p,
                q((a + b) / 2., 0.78) - vec2(14., 8.),
                format!("C{:02}", i + 1),
            );
        }
        ui.heading(format!(
            "   적재 합계  {total:.1} t      /      {:.1} m³",
            total / self.density
        ));
        ui.separator();
        ScrollArea::vertical().show(ui, |ui| {
            Grid::new("cargo")
                .striped(true)
                .spacing([30., 5.])
                .show(ui, |ui| {
                    for t in ["구획", "총 체적 m³", "충전율 %", "적재량 t", "잔여 m³"]
                    {
                        ui.strong(t);
                    }
                    ui.end_row();
                    for (i, v) in caps.iter().enumerate() {
                        if ui
                            .selectable_label(self.selected == i + 1, format!("C-{:02}", i + 1))
                            .clicked()
                        {
                            self.selected = i + 1;
                        }
                        ui.label(format!("{v:.1}"));
                        ui.add(Slider::new(&mut self.fill[i], 0.0..=100.).fixed_decimals(1));
                        let used = v * self.fill[i] / 100.;
                        ui.label(format!("{:.1}", used * self.density));
                        ui.label(format!("{:.1}", v - used));
                        ui.end_row();
                    }
                });
        });
    }
}
#[test]
fn hydro_consistency() {
    let row = hydro_row(INIT, INIT[3]);
    assert_eq!(row[1], mass(INIT));
    let delta = (volume(INIT, 10.05, 0., 1.) - volume(INIT, 9.95, 0., 1.)) * 10.;
    assert!((delta / row[3] - 1.).abs() < 0.002);
}

fn request(key: String, body: serde_json::Value) -> Result<serde_json::Value, String> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    if key.is_empty()
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("API 키를 확인하세요".into());
    }
    let err = |_| "네트워크 연결 실패".to_string();
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-s",
            "--max-time",
            "40",
            "-H",
            "@-",
            "-H",
            "Content-Type: application/json",
            "--data-binary",
            &body.to_string(),
            "https://api.openai.com/v1/chat/completions",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(err)?;
    writeln!(child.stdin.take().unwrap(), "Authorization: Bearer {key}").map_err(err)?;
    let out = child.wait_with_output().map_err(err)?;
    if !out.status.success() {
        return Err("연결 오류 또는 시간 초과".into());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "응답 오류")?;
    if v.get("error").is_some() {
        return Err(format!("API 오류 · {}", v["error"]["code"]));
    }
    Ok(v)
}
