mod beam;
mod electric;
mod empirical;
mod manager;
mod outfit;
mod offscreen;
mod review;
mod rvm;
mod workspace;
mod web;
use eframe::egui::*;
use std::f32::consts::PI;
const APP_NAME: &str = "ShipCAD.ai";
type D = [f32; 6];
const INIT: D = [156., 26., 15., 10., 0.8, 7.];
#[derive(Clone, Copy)]
struct ShipPreset {
    name: &'static str,
    tag: &'static str,
    summary: &'static str,
    d: D,
    layout: [usize; 2],
    density: f32,
    kg: f32,
    goal: f32,
    fill: f32,
}
const PRESETS: [ShipPreset; 6] = [
    ShipPreset {
        name: "표준 화물선",
        tag: "General Cargo",
        summary: "범용 중형 화물선 기본 치수",
        d: INIT,
        layout: [4, 7],
        density: 1.025,
        kg: 8.0,
        goal: 30000.,
        fill: 0.,
    },
    ShipPreset {
        name: "컨테이너선",
        tag: "Container",
        summary: "세장비 큰 고속 컨테이너선 (파나막스급)",
        d: [260., 32.2, 21.5, 12.5, 0.66, 10.],
        layout: [3, 10],
        density: 0.72,
        kg: 11.5,
        goal: 68000.,
        fill: 65.,
    },
    ShipPreset {
        name: "유조선",
        tag: "Tanker",
        summary: "광폭·고충실도 원유 운반선",
        d: [245., 42., 21., 14.8, 1.08, 8.],
        layout: [2, 8],
        density: 0.86,
        kg: 10.2,
        goal: 120000.,
        fill: 85.,
    },
    ShipPreset {
        name: "RO-RO선",
        tag: "RO-RO / PCC",
        summary: "다층 차량 갑판형 RO-RO 운반선",
        d: [195., 32.2, 28., 9.2, 0.74, 7.],
        layout: [6, 8],
        density: 0.45,
        kg: 14.0,
        goal: 40000.,
        fill: 55.,
    },
    ShipPreset {
        name: "벌크선",
        tag: "Bulk Carrier",
        summary: "대형 건화물 벌크선 (파나막스급)",
        d: [225., 32.2, 19.8, 13.6, 1.02, 7.],
        layout: [2, 9],
        density: 1.35,
        kg: 9.8,
        goal: 78000.,
        fill: 80.,
    },
    ShipPreset {
        name: "해양작업지원선",
        tag: "OSV",
        summary: "소형·기동형 해양 플랜트 지원선",
        d: [86., 18.5, 8.2, 6.2, 0.72, 5.],
        layout: [3, 6],
        density: 1.025,
        kg: 4.5,
        goal: 6800.,
        fill: 40.,
    },
];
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
    data_dir: std::path::PathBuf,
    rvm: rvm::Viewer,
    workspace: workspace::Workspace,
    manager: manager::Manager,
    empirical: empirical::EmpiricalState,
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
    struct_tab: usize,
    hydro_tab: usize,
    design_speed: f32,
    stab_tab: usize,
    damage_comp: usize,
    damage_perm: f32,
    ai_summary: String,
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
    preset: Option<usize>,
}
const MODES: [&str; 13] = [
    "선체 모델",
    "선도",
    "구획 배치",
    "정수력",
    "AI 전체 설계",
    "복원성",
    "선체 구조",
    "적재 계획",
    "의장 설계",
    "계통전장",
    "데이터 관리",
    "작업 흐름",
    "RVM 모델",
];
fn main() -> eframe::Result {
    if std::env::args_os().any(|a| a=="--web") {
        if let Err(error)=web::serve(){
            eprintln!("브라우저 실행 오류 · {error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    // winit builds the macOS About, Hide and Quit items from the process name.
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::{NSProcessInfo, NSString};
        NSProcessInfo::processInfo().setProcessName(&NSString::from_str(APP_NAME));
    }
    let shot = std::env::args().skip_while(|s| s != "--screenshot").nth(1);
    if let Some(path) = shot.as_deref().filter(|_| std::env::args_os().any(|a| a == "--offscreen")) {
        offscreen::capture(path);
        return Ok(());
    }
    let mut opt = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title(format!("{APP_NAME} — AI 기반 선박 전체 설계"))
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
        APP_NAME,
        opt,
        Box::new(move |cc| Ok(Box::new(Studio::new(&cc.egui_ctx, shot)))),
    )
}
impl Studio {
    fn new(ctx: &Context, shot: Option<String>) -> Self {
        let dir=std::env::current_exe().unwrap().parent().unwrap().to_owned();
        Self::create(ctx, shot, dir, false)
    }
    fn create(ctx:&Context,shot:Option<String>,data_dir:std::path::PathBuf,browser:bool)->Self{
        let mut fonts = FontDefinitions::default();
        let font = ["/System/Library/Fonts/AppleSDGothicNeo.ttc", "/usr/share/fonts/truetype/nanum/NanumGothic.ttf", "C:/Windows/Fonts/malgun.ttf"]
            .into_iter().find_map(|p|std::fs::read(p).ok());
        if let Some(bytes) = font {
            fonts
                .font_data
                .insert("kr".into(), FontData::from_owned(bytes).into());
            fonts
                .families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .push("kr".into());
        }
        ctx.set_fonts(fonts);
        ctx.set_visuals(Visuals::light());
        let mut studio = Studio {
            data_dir,
            rvm: Default::default(),
            workspace: workspace::Workspace::new(ctx),
            manager: Default::default(),
            empirical: Default::default(),
            review: false,
            reply: review::ANSWER.into(),
            fit: Default::default(),
            elec: Default::default(),
            fill: [0.; 16],
            density: 1.025,
            d: INIT,
            prev: INIT,
            view: 0,
            layout: [4, 7],
            global: Default::default(),
            beam: beam::Check {
                open: false,
                values: [10., 1., 200., 4000., 160.],
            },
            old_layout: [4, 7],
            block: 4,
            struct_tab: 0,
            hydro_tab: 0,
            design_speed: 16.0,
            stab_tab: 0,
            damage_comp: 1,
            damage_perm: 0.85,
            ai_summary: String::new(),
            shell: true,
            decks: true,
            posts: true,
            brief: String::new(),
            yaw: 0.84,
            pitch: 0.4,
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
            key: if browser {String::new()} else {std::env::var("OPENAI_API_KEY").unwrap_or_default()},
            pending: None,
            proposal: None,
            grid: true,
            water: true,
            selected: 0,
            preset: Some(0),
        };
        if browser {
            studio.empirical.storage=studio.data_dir.join("empirical_ships.custom.json");
            studio.rvm.browser = true;
            return studio;
        }
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let role = match arg.to_str() {
                Some("--rvm" | "--hull-rvm") => rvm::Role::Hull,
                Some("--outfit-rvm") => rvm::Role::Outfit,
                _ => continue,
            };
            let Some(path) = args.next() else { break };
            if studio.shot.is_some() {
                studio.msg = studio.rvm.load_for_capture(path.into(), role);
            } else {
                studio.rvm.load(path.into(), role, ctx);
            }
            studio.view = 12;
        }
        if studio.shot.is_some() && std::env::args_os().any(|a| a == "--rvm-review") {
            studio.rvm.open_review();
        }
        if studio.shot.is_some() && std::env::args_os().any(|a| a == "--rvm-export-dialog") {
            studio.rvm.request_export();
        }
        studio
    }
    fn apply_resource(&mut self, input: rvm::Design) {
        match input {
            rvm::Design::Hull(overlay, size, draft) => {
                self.prev = self.d;
                self.old_layout = self.layout;
                self.d[..3].copy_from_slice(&size);
                self.d[3] = draft;
                self.rvm.overlay = overlay;
                self.preset = None;
                self.empirical.active_id = None;
                self.proposal = None;
                self.pending = None;
                self.plans.clear();
                self.view = 0;
                self.msg = "Hull 치수 적용 · 녹색은 RVM 참조선".into();
            }
            rvm::Design::Outfit(plan, append) => {
                let count = plan.len();
                self.fit.import_equipment(plan, append);
                self.view = 8;
                self.msg = format!("Outfit 장비 {count}개 적용 · 연결 순서 확인");
            }
        }
        self.ai_summary.clear();
    }
    fn apply_preset(&mut self, index: usize) {
        let p = PRESETS[index];
        self.old_layout = self.layout;
        self.prev = self.d;
        self.d = p.d;
        self.layout = p.layout;
        self.density = p.density;
        self.kg = p.kg;
        self.goal = p.goal;
        self.fill = [0.; 16];
        self.fill[..p.d[5] as usize].fill(p.fill);
        self.block = self.block.min(p.d[5] as usize).max(1);
        self.selected = 0;
        self.plans.clear();
        self.proposal = None;
        self.preset = Some(index);
        self.empirical.active_id = None;
        self.msg = format!("{} 프리셋 적용", p.name);
        if self.view == 4 {
            self.search();
        }
    }
    fn run_full_ship_ai_design(&mut self) {
        self.old_layout = self.layout;
        self.prev = self.d;
        self.search();
        if let Some(&best) = self.plans.first() {
            self.d = best;
        }
        let d = self.d;
        self.layout = [
            (d[2] / 4.2).round().clamp(2., 6.) as usize,
            (d[0] / d[5] / 3.0).round().clamp(4., 16.) as usize,
        ];
        self.fit.auto_configure(d);
        self.elec.sync_and_balance(d, &mut self.fit);
        let (km, arms) = stability(d);
        let gz: Vec<_> = arms
            .iter()
            .enumerate()
            .map(|(i, a)| a - self.kg * (i as f32 * 5.).to_radians().sin())
            .collect();
        let imo_ok = imo_criteria(km, self.kg, &gz).iter().all(|c| c.4);
        let steel: f32 = (0..d[5] as usize)
            .map(|k| block_steel_weight(d, self.layout[0], k))
            .sum();
        let (_, pe, pb) = resistance_point(d, self.design_speed);
        let eq_len = self.fit.equipment().len();
        let elec_kw: f32 = self.elec.rows.iter().map(|r| r.1).sum();
        let check_ok = review::check(d, &self.fit.equipment(), &self.elec.rows).is_ok();
        self.archive("AI 전 공정 자동 설계");
        self.ai_summary = format!(
            "1. 초기설계: 배수량 {:.0} t · IMO 복원성 {} · 추진 {:.0} kW ({:.0} kn)\n2. 선체·조립: 갑판 {}층 · 블록 {:.0}개 · 선각 강재 {:.0} t\n3. 의장·도면: 장비 {}대 · 배관 DN{} 무간섭 자동 배치\n4. 계통·전장: 440V 총부하 {:.1} kW · 모선 균등배분\n5. 통합·ERM: 정합성 {} · 이력 R{:03} 자동 기록",
            mass(d),
            if imo_ok { "적합" } else { "조정 필요" },
            pb.max(pe),
            self.design_speed,
            self.layout[0],
            d[5],
            steel,
            eq_len,
            self.fit.dn,
            elec_kw,
            if check_ok { "통과" } else { "점검 필요" },
            self.manager.history_len()
        );
        self.msg = "AI 전 공정 일괄 자동 설계 완료".into();
    }
    fn vessel_label(&self) -> String {
        if let Some(id) = &self.empirical.active_id {
            if let Some(ship) = self.empirical.ships.iter().find(|s| &s.id == id) {
                let (fitted, _) = empirical::fit_hull(ship);
                let same = (0..4).all(|k| (self.d[k] - fitted[k]).abs() < 0.05);
                return if same {
                    ship.code.clone()
                } else {
                    format!("{} (수정)", ship.code)
                };
            }
        }
        match self.preset {
            Some(i) if self.d == PRESETS[i].d => PRESETS[i].name.into(),
            Some(i) => format!("{} (수정)", PRESETS[i].name),
            None => "사용자 설계".into(),
        }
    }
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
        let (res, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        if res.double_clicked() {
            self.zoom = 1.;
            self.workspace.pan = Vec2::ZERO;
            self.pitch = 0.4;
            self.yaw = 0.84;
        }
        if res.dragged_by(PointerButton::Secondary) {
            self.workspace.pan += res.drag_delta();
        }
        if res.dragged_by(PointerButton::Primary) {
            self.yaw += res.drag_delta().x * 0.008;
            self.pitch = (self.pitch + res.drag_delta().y * 0.007).clamp(-1.45, 1.55);
        }
        if res.hovered() {
            self.zoom =
                (self.zoom * ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp())).clamp(0.35, 5.);
        }
        let r = res.rect;
        self.workspace.background(&p, r);
        let dark = !self.workspace.light;
        let edge = if dark { rgb(173, 232, 255) } else { NAVY };
        let rule = if dark {
            Color32::from_rgba_unmultiplied(191, 230, 252, 146)
        } else {
            NAVY
        };
        let fg = if dark { rgb(212, 232, 247) } else { NAVY };
        let d = self.d;
        let n = d[5] as usize;
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let scale = self.zoom
            * (r.width() * 0.85 / (d[0] * cy.abs() + d[1] * sy.abs())).min(
                r.height() * 0.79 / ((d[0] * sy.abs() + d[1] * cy.abs()) * sp.abs() + d[2] * cp),
            );
        let project = |x: f32, y: f32, z: f32| {
            let a = (x - 0.5) * d[0];
            r.center()
                + self.workspace.pan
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
                let depth = (u + v) * 0.5;
                let shade = 0.74 + 0.25 * (depth.abs() * PI * 0.64).sin();
                let k = (x * n as f32) as usize;
                let c = if self.view == 2 {
                    if self.selected == k + 1 {
                        Color32::YELLOW
                    } else {
                        colors[k % 4]
                    }
                } else if depth * depth < d[3] / d[2] {
                    if dark {
                        rgb(24, 145, 217)
                    } else {
                        rgb(73, 130, 201)
                    }
                } else if dark {
                    rgb(111, 211, 237)
                } else {
                    rgb(240, 223, 190)
                };
                faces.push((
                    -(x - 0.5) * d[0] * sy
                        + width(d, x, u * u) * u.signum() * cy
                        + (u * u) * d[2] * sp,
                    vec![pt(x, u), pt(b, u), pt(b, v), pt(x, v)],
                    c.gamma_multiply(shade * if dark { 0.64 } else { 0.77 }),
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
                Color32::from_rgba_unmultiplied(43, 175, 223, 36),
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
                    (1., rule),
                ));
            }
            p.add(Shape::line(f, (1.2, rule)));
        }
        if self.grid {
            for i in 1..48 {
                let x = i as f32 / 48.;
                p.add(Shape::line(
                    (-20..=20).map(|j| pt(x, j as f32 / 20.)).collect(),
                    (
                        0.65,
                        if dark {
                            Color32::from_white_alpha(98)
                        } else {
                            Color32::from_black_alpha(82)
                        },
                    ),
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
                (
                    if j.abs() == 5 { 1.7 } else { 0.7 },
                    if j.abs() == 5 { edge } else { rule },
                ),
            ));
        }
        if self.water {
            let t = (d[3] / d[2]).sqrt();
            for sign in [-1., 1.] {
                p.add(Shape::line(
                    (0..=96).map(|i| pt(i as f32 / 96., sign * t)).collect(),
                    (
                        1.6,
                        if dark {
                            rgb(255, 192, 89)
                        } else {
                            rgb(207, 110, 32)
                        },
                    ),
                ));
            }
        }
        if self.view == 0 {
            self.rvm.overlay.draw(&p, d, project);
        }
        let o = r.left_bottom() + vec2(66., -61.);
        for (v, c, t) in [
            (vec2(cy, -sy * sp), rgb(253, 119, 107), "X"),
            (vec2(sy, cy * sp), rgb(31, 195, 143), "Y"),
            (vec2(0., -cp), rgb(57, 158, 255), "Z"),
        ] {
            if v.length() > 0.02 {
                p.arrow(o, v * 36., (2., c));
                p.text(
                    o + v * 47.,
                    Align2::CENTER_CENTER,
                    t,
                    FontId::monospace(13.),
                    fg,
                );
            }
        }
        p.circle_filled(o, 3., fg);
        let text = |a: Pos2, align: Align2, value: String| {
            p.text(a, align, value, FontId::proportional(13.), fg);
        };
        text(
            r.min + vec2(22., 19.),
            Align2::LEFT_TOP,
            format!("{}    /    {}    ·    3D", self.vessel_label(), MODES[self.view]),
        );
        text(
            r.right_top() + vec2(-22., 19.),
            Align2::RIGHT_TOP,
            format!("{:.0}%    |    직교 투영", self.zoom * 100.),
        );
        if r.width() > 600. {
            text(
                r.center_bottom() - vec2(0., 22.),
                Align2::CENTER_BOTTOM,
                "드래그 회전    ·    오른쪽 드래그 이동    ·    휠 확대    ·    두 번 클릭 초기화"
                    .into(),
            );
        }
        let span = [0.1, 0.2, 0.5, 1., 2., 5., 10., 20., 50., 100.]
            .into_iter()
            .filter(|v| v * scale < 120.)
            .last()
            .unwrap_or(0.1);
        let b = r.right_bottom() - vec2(24., 25.);
        let a = b - vec2(span * scale, 0.);
        if r.width() > 420. {
            for (x, y) in [(a, b), (a, a - vec2(0., 6.)), (b, b - vec2(0., 6.))] {
                line(&p, x, y, fg);
            }
            text(b - vec2(0., 9.), Align2::RIGHT_BOTTOM, format!("{span} m"));
        }
    }
    fn plot(&self, ui: &mut Ui) {
        let d = self.d;
        let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let r = p.clip_rect().shrink2(vec2(52., 34.));
        let q = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.bottom() - r.height() * y);
        for i in 0..=20 {
            let x = i as f32 / 20.;
            line(&p, q(x, 0.), q(x, 1.), rgb(228, 234, 241));
            line(&p, q(0., x), q(1., x), rgb(228, 234, 241));
        }
        if self.view == 1 {
            // 1) Top band: Sheer Plan (Profile & Buttock Lines) [y: 0.72..0.97]
            label(&p, q(0., 1.02), "측면도  /  SHEER PLAN (종단선 · Buttocks)");
            let sheer_y = |z: f32| 0.73 + z * 0.23;
            let wl_z = (d[3] / d[2]).clamp(0., 1.);
            line(&p, q(0., sheer_y(0.)), q(1., sheer_y(0.)), NAVY);
            line(&p, q(0., sheer_y(wl_z)), q(1., sheer_y(wl_z)), rgb(219, 114, 27));
            p.text(
                q(1., sheer_y(wl_z)) + vec2(4., 0.),
                Align2::LEFT_CENTER,
                format!("WL {:.1}m", d[3]),
                FontId::proportional(11.),
                rgb(219, 114, 27),
            );
            for st in 0..=10 {
                let x = st as f32 / 10.;
                line(&p, q(x, sheer_y(0.)), q(x, sheer_y(1.)), rgb(196, 208, 222));
                p.text(
                    q(x, 0.715),
                    Align2::CENTER_TOP,
                    format!("S{st}"),
                    FontId::monospace(10.5),
                    rgb(90, 112, 136),
                );
            }
            // Buttock curves (solve z where width(d, x, z) == target half-beam)
            for (bi, frac) in [0.02, 0.25, 0.50, 0.75, 0.92].into_iter().enumerate() {
                let target = d[1] * 0.5 * frac;
                let mut pts = vec![];
                for j in 0..=100 {
                    let x = j as f32 / 100.;
                    if width(d, x, 1.) >= target {
                        let (mut lo, mut hi) = (0f32, 1f32);
                        for _ in 0..14 {
                            let mid = (lo + hi) * 0.5;
                            if width(d, x, mid) < target {
                                lo = mid;
                            } else {
                                hi = mid;
                            }
                        }
                        pts.push(q(x, sheer_y(hi)));
                    }
                }
                if pts.len() >= 2 {
                    let col = if bi == 0 { NAVY } else { rgb(30, 110, 198) };
                    p.add(Shape::line(pts, (if bi == 0 { 1.6 } else { 1.0 }, col)));
                }
            }
            // Sheer deck line
            p.add(Shape::line(
                (0..=100).map(|j| q(j as f32 / 100., sheer_y(1.))).collect(),
                (1.5, NAVY),
            ));

            // 2) Middle band: Half-Breadth Plan (Waterlines) [y: 0.39..0.67]
            label(&p, q(0., 0.695), "반폭도  /  HALF-BREADTH PLAN (수선 · Waterlines)");
            line(&p, q(0., 0.53), q(1., 0.53), rgb(160, 178, 198));
            for i in 1..=12 {
                let z = i as f32 / 12.;
                let is_wl = (z - wl_z).abs() < 0.05;
                let col = if is_wl { rgb(219, 114, 27) } else { rgb(29, 149, 92) };
                for s in [-1., 1.] {
                    p.add(Shape::line(
                        (0..=100)
                            .map(|j| {
                                let x = j as f32 / 100.;
                                q(x, 0.53 + s * width(d, x, z) / d[1] * 0.25)
                            })
                            .collect(),
                        (if is_wl { 1.6 } else { 0.95 }, col),
                    ));
                }
            }

            // 3) Bottom band: Body Plan (AFT left / FWD right) [y: 0.02..0.33]
            label(&p, q(0., 0.355), "정면도  /  BODY PLAN (좌: 선미 AFT  |  우: 선수 FWD)");
            line(&p, q(0.5, 0.02), q(0.5, 0.33), NAVY);
            line(
                &p,
                q(0.22, 0.02 + wl_z * 0.30),
                q(0.78, 0.02 + wl_z * 0.30),
                rgb(219, 114, 27),
            );
            for i in 1..=16 {
                let x = i as f32 / 17.;
                let side = if x >= 0.5 { 1. } else { -1. };
                let col = if x >= 0.5 { rgb(24, 94, 178) } else { rgb(17, 131, 116) };
                p.add(Shape::line(
                    (0..=80)
                        .map(|j| {
                            let h = (j as f32 / 80.).powi(2);
                            q(0.5 + side * width(d, x, h) / d[1] * 0.48, 0.02 + h * 0.30)
                        })
                        .collect(),
                    (1.1, col),
                ));
            }
            p.text(q(0.24, 0.31), Align2::LEFT_TOP, "AFT (선미)", FontId::proportional(11.5), rgb(17, 131, 116));
            p.text(q(0.76, 0.31), Align2::RIGHT_TOP, "FWD (선수)", FontId::proportional(11.5), rgb(24, 94, 178));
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
        self.draw(ctx);
    }
}
impl Studio {
    fn draw(&mut self, ctx: &Context) {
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
        let path = self.data_dir.join("design.csv");
        if self.view != 12 {
            self.workspace.design_view = self.view;
        }
        self.review_window(ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f|f.path.clone()).collect::<Vec<_>>());
        if !dropped.is_empty() {
            self.rvm.request_import(dropped);
            self.view = 12;
        }
        if let Some(status) = self.rvm.poll(ctx) {
            self.msg = status;
        }
        if ctx.input(|i|i.modifiers.command && i.key_pressed(Key::I)) {
            self.import_rvm();
        }
        if ctx.input(|i|i.modifiers.command && i.key_pressed(Key::E)) {
            self.view = 12;
            self.rvm.request_export();
        }
        if let Some(status) = self.rvm.export_dialog(ctx) {
            self.msg = status;
        }
        if let Some(input) = self.rvm.dialogs(ctx, self.d, self.fit.items.len()) {
            self.apply_resource(input);
        }
        let mut input = None;
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Paste(s) = e {
                    input = Some(s.clone())
                }
            }
        });
        TopBottomPanel::top("menu")
            .exact_height(54.)
            .frame(
                Frame::new()
                    .fill(rgb(17, 34, 54))
                    .inner_margin(Margin::symmetric(15, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    workspace::brand(ui);
                    if workspace::file_action(ui, 12, "새 설계") {
                        self.fit = Default::default();
                        self.elec = Default::default();
                        self.rvm.clear();
                        self.view = 0;
                        self.apply_preset(0);
                        self.msg = "새 설계 초기화".into();
                    }
                    if workspace::file_action(ui, 13, "저장") {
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
                    if workspace::file_action(ui, 14, "열기") {
                        self.fit = outfit::Fit::load(&path);
                        self.elec = electric::Panel::load(&path);
                        input = Some(std::fs::read_to_string(&path).unwrap_or_default());
                    }
                    if workspace::file_action(ui, 15, "이전 설계") {
                        std::mem::swap(&mut self.layout, &mut self.old_layout);
                        std::mem::swap(&mut self.d, &mut self.prev);
                    }
                    self.rvm_menu(ui);
                    self.actions(ui);
                });
            });
        self.status(ctx);
        self.navigation(ctx);
        TopBottomPanel::top("tools")
            .exact_height(45.)
            .frame(
                Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(Margin::symmetric(14, 0)),
            )
            .show(ctx, |ui| self.tools(ui));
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
                self.preset = PRESETS.iter().position(|p| p.d == self.d);
                self.empirical.active_id = None;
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
        let d = self.d;
        if self.view == 12 {
            self.rvm.footer(ctx);
        } else {
            self.metrics(ctx, mass(d));
        }
        if self.view == 4 || self.view == 2 {
            SidePanel::right("props").exact_width(270.).show(ctx,|ui|{ ScrollArea::vertical().show(ui,|ui|{
 if self.view==4{ui.heading(format!("{APP_NAME} 전체 설계"));
 ui.label(RichText::new("선종 프리셋").strong());
 let mut picked = None;
 Grid::new("auto_presets").num_columns(2).spacing([6., 5.]).show(ui, |ui| {
     for (i, p) in PRESETS.iter().enumerate() {
         let on = self.preset == Some(i) && self.d == p.d;
         if ui.add_sized([118., 25.], Button::new(p.name).selected(on)).on_hover_text(p.summary).clicked() {
             picked = Some(i);
         }
         if i % 2 == 1 {
             ui.end_row();
         }
     }
 });
 if let Some(i) = picked {
     self.apply_preset(i);
 }
 ui.add_space(4.);
 if ui
     .add_sized(
         [ui.available_width(), 32.],
         Button::new(RichText::new("✦ AI 전 공정 일괄 자동 설계").color(Color32::WHITE).strong())
             .fill(rgb(26, 103, 209)),
     )
     .on_hover_text("초기설계·구조·의장·전장·이력 기록을 한 번에 최적화합니다")
     .clicked()
 {
     self.run_full_ship_ai_design();
 }
 if !self.ai_summary.is_empty() {
     Frame::new()
         .fill(rgb(235, 245, 255))
         .corner_radius(5.)
         .inner_margin(7)
         .show(ui, |ui| {
             ui.label(RichText::new(&self.ai_summary).size(11.5).color(rgb(24, 52, 84)));
         });
 }
 ui.separator();
 ui.label("현재 깊이와 흘수를 유지하고 길이·폭·선형을 탐색합니다.");ui.horizontal(|ui|{ui.label("목표 배수량");ui.add(DragValue::new(&mut self.goal).range(10.0..=800000.).speed(100.).suffix(" t"));});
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
            .frame(Frame::new().fill(rgb(251, 252, 254)).inner_margin(
                if matches!(self.view, 0 | 2 | 4 | 11 | 12) {
                    0
                } else {
                    10
                },
            ))
            .show(ctx, |ui| {
                if self.view == 12 {
                    self.rvm.show(ui, &self.workspace, self.shot.is_some());
                } else if self.view == 11 {
                    self.flow(ui)
                } else if self.view == 10 {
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
const MIN: D = [20., 5., 2., 1., 0.05, 2.];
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
fn imo_criteria(km: f32, kg: f32, gz: &[f32]) -> [(&'static str, f32, f32, &'static str, bool); 6] {
    let step = 5f32.to_radians();
    let area = |a: usize, b: usize| -> f32 {
        (a..b)
            .map(|i| 0.5 * (gz[i].max(0.) + gz[i + 1].max(0.)) * step)
            .sum()
    };
    let gm = km - kg;
    let a30 = area(0, 6);
    let a40 = area(0, 8);
    let a3040 = area(6, 8);
    let (peak_i, peak_v) = gz
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.));
    let peak_deg = peak_i as f32 * 5.;
    let gz30 = gz.get(6).copied().unwrap_or(0.);
    [
        ("초기 GM", gm, 0.15, "m", gm >= 0.15),
        ("GZ (30°)", gz30, 0.20, "m", gz30 >= 0.20),
        ("최대 GZ 각도", peak_deg, 25.0, "°", peak_deg >= 25.0 && peak_v > 0.),
        ("면적 0~30°", a30, 0.055, "m·rad", a30 >= 0.055),
        ("면적 0~40°", a40, 0.090, "m·rad", a40 >= 0.090),
        ("면적 30~40°", a3040, 0.030, "m·rad", a3040 >= 0.030),
    ]
}
impl Studio {
    fn stability_ui(&mut self, ui: &mut Ui) {
        if self.cached != self.d {
            self.results = stability(self.d);
            self.cached = self.d;
        }
        let (km, arms) = &self.results;
        let km = *km;
        let gz: Vec<_> = arms
            .iter()
            .enumerate()
            .map(|(i, a)| a - self.kg * (i as f32 * 5.).to_radians().sin())
            .collect();
        let criteria = imo_criteria(km, self.kg, &gz);
        let pass_all = criteria.iter().all(|c| c.4);
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["비손상 복원성 (IMO)", "손상 복원성 (SOLAS)"].iter().enumerate() {
                ui.selectable_value(&mut self.stab_tab, i, *t);
            }
            ui.separator();
            ui.label("무게중심 KG");
            ui.add(
                DragValue::new(&mut self.kg)
                    .speed(0.05)
                    .range(0.0..=80.)
                    .suffix(" m"),
            );
            ui.label(format!("KM {km:.2} m    GM {:+.2} m", km - self.kg));
            ui.separator();
            let badge_col = if pass_all { rgb(14, 146, 98) } else { rgb(206, 56, 44) };
            ui.colored_label(
                badge_col,
                if pass_all {
                    "● IMO A.749 기준 만족"
                } else {
                    "▲ IMO A.749 일부 미달"
                },
            );
            if ui
                .button("실선 비교  /  Golden Ray")
                .clicked()
            {
                let d = golden_ray();
                let (k, a) = stability(d);
                self.comparison = Some((d, k - 18.2, a));
            }
            if ui
                .button(format!("실증 선박 검증 ({}척)", self.empirical.ships.len()))
                .clicked()
            {
                self.view = 10;
                self.manager.tab = 5;
            }
        });
        if self.stab_tab == 1 {
            self.damage_stability_ui(ui, km, &gz);
            return;
        }
        ui.add_space(4.);
        ui.columns(6, |cols| {
            for (u, (name, val, req, unit, ok)) in cols.iter_mut().zip(criteria) {
                let bg = if ok { rgb(233, 248, 242) } else { rgb(253, 236, 235) };
                let fg = if ok { rgb(10, 124, 83) } else { rgb(186, 42, 34) };
                Frame::new()
                    .fill(bg)
                    .corner_radius(5.)
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(u, |ui| {
                        ui.set_width((ui.available_width() - 2.).max(60.));
                        ui.label(RichText::new(name).size(11.5).color(rgb(70, 88, 108)));
                        ui.label(
                            RichText::new(format!("{val:.3} {unit}"))
                                .size(14.)
                                .strong()
                                .color(fg),
                        );
                        ui.label(
                            RichText::new(format!(
                                "기준 ≥ {req} · {}",
                                if ok { "적합" } else { "미달" }
                            ))
                            .size(11.)
                            .color(fg),
                        );
                    });
            }
        });
        ui.add_space(4.);
        let max = gz.iter().copied().fold(0.25, f32::max);
        let min = gz.iter().copied().fold(-0.1, f32::min);
        ui.horizontal_wrapped(|ui| {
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
            ui.small("밀폐 선체 · 트림 고정 · 자유수면 제외 (개념 검토용)");
        });
        if let Some((d, gm, a)) = &self.comparison {
            let mut open = true;
            Window::new(format!("{APP_NAME}   /   실선 비교 · Golden Ray")).open(&mut open).default_width(510.).show(ui.ctx(),|ui|{
 ui.strong("브런즈윅 출항 조건 · 현재 편집 선박과 별도 계산");
 ui.label("수선간장 188.70 m · 폭 35.40 m · 깊이 36.25 m · 흘수 9.40 m");
 ui.label(format!("KG 18.20 m (미 해안경비대 추정) · 배수량 34,609 t에 맞춘 충실도 {:.4}",d[4]));
 ui.separator();
 Grid::new("benchmark").striped(true).spacing([22.,9.]).show(ui,|ui|{
 for t in ["항목","ShipCAD.ai 근사값","공개 결과","차이 (ShipCAD.ai − 공개)"]{ui.strong(t);}ui.end_row();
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
        let r = p.clip_rect().shrink2(vec2(65., 38.));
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
        // Shaded area under GZ curve (0..30 blue-green, 30..40 purple-tint like reference)
        for i in 0..18 {
            if gz[i] > 0. || gz[i + 1] > 0. {
                let col = if i < 6 {
                    Color32::from_rgba_unmultiplied(20, 160, 118, 42)
                } else if i < 8 {
                    Color32::from_rgba_unmultiplied(92, 99, 206, 48)
                } else {
                    Color32::from_rgba_unmultiplied(40, 148, 210, 26)
                };
                let mut mesh = Mesh::default();
                for pt in [
                    q(i, 0.),
                    q(i, gz[i].max(0.)),
                    q(i + 1, gz[i + 1].max(0.)),
                    q(i + 1, 0.),
                ] {
                    mesh.colored_vertex(pt, col);
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(mesh);
            }
        }
        // Initial GM tangent line from 0° to 57.3° (1 rad)
        let gm = km - self.kg;
        if gm > 0. {
            let top_deg = (max / gm).min(1.0).to_degrees();
            let top_x = r.left() + r.width() * (top_deg / 90.);
            let top_y = r.bottom() - r.height() * ((gm * top_deg.to_radians()) - min) / (max - min);
            p.line_segment([q(0, 0.), pos2(top_x, top_y)], (1.5, rgb(214, 58, 52)));
            p.text(
                pos2(top_x + 4., top_y + 2.),
                Align2::LEFT_TOP,
                format!("GM = {gm:.2} m"),
                FontId::proportional(11.5),
                rgb(214, 58, 52),
            );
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
        if let Some((peak_i, peak_v)) = gz.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)) {
            let pt = q(peak_i, peak_v);
            p.circle_stroke(pt, 6., (2., rgb(12, 146, 99)));
            p.text(
                pt - vec2(0., 10.),
                Align2::CENTER_BOTTOM,
                format!("Max GZ {:.2} m ({}°)", peak_v, peak_i * 5),
                FontId::proportional(11.5),
                rgb(12, 118, 80),
            );
        }
        p.circle_filled(q(self.angle, gz[self.angle]), 5., NAVY);
    }
    fn damage_stability_ui(&mut self, ui: &mut Ui, km: f32, intact_gz: &[f32]) {
        let d = self.d;
        let n = d[5] as usize;
        self.damage_comp = self.damage_comp.clamp(1, n);
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            ui.label("침수 구획");
            ui.add(DragValue::new(&mut self.damage_comp).range(1..=n).prefix("C-"));
            ui.label("침수율 μ");
            ui.add(Slider::new(&mut self.damage_perm, 0.50..=0.95).fixed_decimals(2));
        });
        let k = self.damage_comp - 1;
        let lost_vol = volume(d, d[3], k as f32 / d[5], (k + 1) as f32 / d[5]) * self.damage_perm;
        let wp_area = hydro_row(d, d[3])[3].max(1.);
        let sinkage = lost_vol / (wp_area * (1. - 0.85 / d[5])).max(1.);
        let flooded_t = (d[3] + sinkage).min(d[2] * 0.99);
        let freeboard_rem = (d[2] - flooded_t).max(0.);
        let comp_x = (k as f32 + 0.5) / d[5] - 0.5;
        let trim_m = comp_x * lost_vol * 1.025 / (mass(d).max(1.) * 0.08) * 0.35;
        let lost_gm = (km - self.kg) * (0.28 + 0.35 * self.damage_perm / d[5]);
        let dmg_gm = km - self.kg - lost_gm;
        let dmg_gz: Vec<f32> = intact_gz
            .iter()
            .enumerate()
            .map(|(i, &v)| (v * (1. - 0.35 * self.damage_perm) - lost_gm * (i as f32 * 5.).to_radians().sin()).max(-0.5))
            .collect();
        let req_r = (1. - 5000. / (d[0] + 2.5 * d[5] + 15225.)).clamp(0.45, 0.85);
        // Compute simplified SOLAS Attained Subdivision Index A over all single-compartment zones
        let mut attained_a = 0f32;
        for z in 0..n {
            let lv = volume(d, d[3], z as f32 / d[5], (z + 1) as f32 / d[5]) * self.damage_perm;
            let sink = lv / (wp_area * (1. - 0.85 / d[5])).max(1.);
            let s_factor = ((d[2] - (d[3] + sink)) / (d[2] * 0.25)).clamp(0., 1.);
            attained_a += (1. / d[5]) * s_factor;
        }
        let pass_solas = attained_a >= req_r && freeboard_rem > 0.3 && dmg_gm > 0.05;
        ui.columns(5, |cols| {
            for (u, (title, val, ok)) in cols.iter_mut().zip([
                ("침수 흘수", format!("{flooded_t:.2} m"), freeboard_rem > 0.3),
                ("잔여 건현", format!("{freeboard_rem:.2} m"), freeboard_rem > 0.3),
                ("손상 트림", format!("{trim_m:+.2} m"), trim_m.abs() < 3.5),
                ("손상 GM", format!("{dmg_gm:+.2} m"), dmg_gm > 0.05),
                (
                    "SOLAS A / R",
                    format!("{attained_a:.3} / {req_r:.3}"),
                    pass_solas,
                ),
            ]) {
                let bg = if ok { rgb(233, 248, 242) } else { rgb(253, 236, 235) };
                let fg = if ok { rgb(10, 124, 83) } else { rgb(186, 42, 34) };
                Frame::new().fill(bg).corner_radius(5.).inner_margin(7).show(u, |ui| {
                    ui.set_width((ui.available_width() - 2.).max(60.));
                    ui.label(RichText::new(title).size(11.5).color(rgb(70, 88, 108)));
                    ui.label(RichText::new(val).size(15.).strong().color(fg));
                });
            }
        });
        ui.add_space(5.);
        // Longitudinal damage zone profile (like picture-32 & picture-34)
        let (res, p) = ui.allocate_painter(vec2(ui.available_width(), 130.), Sense::click());
        let r = res.rect.shrink2(vec2(26., 16.));
        p.rect_filled(res.rect, 4., rgb(244, 248, 252));
        for z in 0..n {
            let x0 = r.left() + r.width() * z as f32 / d[5];
            let x1 = r.left() + r.width() * (z + 1) as f32 / d[5];
            let cell = Rect::from_min_max(pos2(x0, r.top() + 14.), pos2(x1, r.bottom() - 12.));
            let flooded = z + 1 == self.damage_comp;
            p.rect_filled(
                cell,
                0.,
                if flooded { rgb(219, 68, 55).gamma_multiply(0.35) } else { rgb(46, 178, 134).gamma_multiply(0.28) },
            );
            p.rect_stroke(cell, 0., (1.1, NAVY), StrokeKind::Middle);
            p.text(
                cell.center(),
                Align2::CENTER_CENTER,
                format!("C-{:02}{}", z + 1, if flooded { "\n침수" } else { "" }),
                FontId::proportional(11.5),
                if flooded { Color32::DARK_RED } else { NAVY },
            );
            if res.clicked() && res.interact_pointer_pos().is_some_and(|q| cell.contains(q)) {
                self.damage_comp = z + 1;
            }
        }
        let wl_y = r.bottom() - 12. - (flooded_t / d[2]).clamp(0., 1.) * (r.height() - 26.);
        p.line_segment([pos2(r.left() - 10., wl_y), pos2(r.right() + 10., wl_y)], (2., rgb(24, 114, 214)));
        p.text(pos2(r.right(), wl_y - 4.), Align2::RIGHT_BOTTOM, format!("침수 수선 {flooded_t:.2} m"), FontId::proportional(11.), rgb(24, 114, 214));
        ui.add_space(4.);
        // Residual GZ curve vs Intact GZ curve
        let (_, gp) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let gr = gp.clip_rect().shrink2(vec2(58., 32.));
        let max = intact_gz.iter().copied().fold(0.3, f32::max);
        let min = dmg_gz.iter().copied().fold(-0.15, f32::min);
        let q = |i: usize, v: f32| {
            pos2(
                gr.left() + gr.width() * i as f32 / 18.,
                gr.bottom() - gr.height() * (v - min) / (max - min),
            )
        };
        for i in 0..=6 {
            let v = min + (max - min) * i as f32 / 6.;
            line(&gp, q(0, v), q(18, v), Color32::LIGHT_GRAY);
            label(&gp, q(0, v) - vec2(48., 7.), format!("{v:.2}"));
        }
        for i in (0..=18).step_by(2) {
            line(&gp, q(i, min), q(i, max), Color32::LIGHT_GRAY);
            label(&gp, q(i, min) + vec2(-6., 6.), format!("{}°", i * 5));
        }
        line(&gp, q(0, 0.), q(18, 0.), NAVY);
        gp.add(Shape::line((0..=18).map(|i| q(i, intact_gz[i])).collect(), (1.5, rgb(140, 165, 192))));
        gp.add(Shape::line((0..=18).map(|i| q(i, dmg_gz[i])).collect(), (2.4, rgb(214, 58, 52))));
        gp.text(gr.right_top() + vec2(-6., 6.), Align2::RIGHT_TOP, "회색: 비손상 GZ   |   적색: 손상 잔여 GZ", FontId::proportional(11.5), NAVY);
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

pub fn block_steel_weight(d: D, levels: usize, k: usize) -> f32 {
    let n = d[5] as usize;
    let bl = d[0] / d[5];
    let x = (k as f32 + 0.5) / n as f32;
    let half_b = width(d, x, 0.65).max(d[1] * 0.14);
    let shell_area = 2. * bl * (d[2] + half_b);
    let deck_area = levels as f32 * bl * half_b * 1.85;
    let bhd_area = 2. * half_b * d[2];
    // Conceptual steel weight density (0.135 t/m² equivalent plate + stiffener)
    (shell_area * 1.15 + deck_area * 0.85 + bhd_area * 0.9) * 0.135
}
impl Studio {
    fn assembly_plan(&mut self, ui: &mut Ui) {
        let d = self.d;
        let n = d[5] as usize;
        let [levels, _] = self.layout;
        let bl = d[0] / d[5];
        let weights: Vec<f32> = (0..n).map(|k| block_steel_weight(d, levels, k)).collect();
        let total_steel: f32 = weights.iter().sum();
        let mid = n / 2;
        // Erection sequence: midship keel first, radiating outward toward stern & bow
        let mut seq: Vec<usize> = (0..n).collect();
        seq.sort_by_key(|&k| (k.abs_diff(mid), k));
        let mut order_of = vec![0usize; n];
        for (step, &k) in seq.iter().enumerate() {
            order_of[k] = step + 1;
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "총 블록 {}개   ·   추정 선각 강재 중량 {:.0} t   ·   블록당 평균 {:.0} t",
                n,
                total_steel,
                total_steel / n as f32
            ));
            if ui.button("블록표 복사").clicked() {
                let mut t = "블록\t조립순서\t길이(m)\t추정중량(t)\t공정주차\n".to_string();
                for k in 0..n {
                    t += &format!(
                        "B-{:02}\t#{}\t{:.2}\t{:.1}\tW{}~W{}\n",
                        k + 1,
                        order_of[k],
                        bl,
                        weights[k],
                        order_of[k],
                        order_of[k] + 2
                    );
                }
                ui.ctx().copy_text(t);
                self.msg = "조립 블록표를 복사했습니다".into();
            }
        });
        // Top half: 3D color-coded multi-block hull view
        let palette = [
            rgb(44, 165, 141),
            rgb(56, 134, 212),
            rgb(232, 151, 49),
            rgb(144, 102, 204),
            rgb(214, 88, 92),
            rgb(84, 178, 96),
        ];
        let (res, p) = ui.allocate_painter(
            vec2(ui.available_width(), (ui.available_height() * 0.52).max(170.)),
            Sense::click_and_drag(),
        );
        if res.dragged() {
            self.yaw += res.drag_delta().x * 0.008;
            self.pitch = (self.pitch + res.drag_delta().y * 0.007).clamp(-1.45, 1.55);
        }
        if res.hovered() {
            self.zoom =
                (self.zoom * ui.input(|i| (i.smooth_scroll_delta.y * 0.003).exp())).clamp(0.35, 5.);
        }
        let r = res.rect;
        p.rect_filled(r, 4., rgb(53, 62, 73));
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let scale = self.zoom
            * (r.width() * 0.82 / (d[0] * cy.abs() + d[1] * sy.abs())).min(
                r.height() * 0.78 / ((d[0] * sy.abs() + d[1] * cy.abs()) * sp.abs() + d[2] * cp),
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
        for i in 0..84 {
            let x = i as f32 / 84.;
            let b = x + 1. / 84.;
            let k = ((x * n as f32) as usize).min(n - 1);
            let base = if self.block == k + 1 {
                rgb(255, 212, 74)
            } else {
                palette[k % palette.len()]
            };
            for j in -10..10 {
                let u = j as f32 / 10.;
                let v = u + 1. / 10.;
                let shade = 0.72 + 0.28 * (((u + v) * 0.5).abs() * PI * 0.6).sin();
                faces.push((
                    -(x - 0.5) * d[0] * sy
                        + width(d, x, u * u) * u.signum() * cy
                        + (u * u) * d[2] * sp,
                    vec![pt(x, u), pt(b, u), pt(b, v), pt(x, v)],
                    base.gamma_multiply(shade),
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
        for k in 0..=n {
            let x = k as f32 / n as f32;
            let ring: Vec<_> = (-18..=18).map(|j| pt(x, j as f32 / 18.)).collect();
            p.add(Shape::line(ring, (1.4, Color32::WHITE)));
        }
        for k in 0..n {
            let cx = (k as f32 + 0.5) / n as f32;
            let pos = project(cx, 0., 1.06);
            let tag = format!("B-{:02} · {:.0}t", k + 1, weights[k]);
            let box_rect = Rect::from_center_size(pos, vec2(74., 20.));
            p.rect_filled(box_rect, 4., Color32::from_rgba_unmultiplied(18, 32, 48, 205));
            p.text(
                pos,
                Align2::CENTER_CENTER,
                tag,
                FontId::proportional(11.),
                Color32::WHITE,
            );
            if res.clicked() && res.interact_pointer_pos().is_some_and(|q| box_rect.contains(q)) {
                self.block = k + 1;
            }
        }
        p.text(
            r.min + vec2(12., 10.),
            Align2::LEFT_TOP,
            "ASSEMBLY PLANNING   /   블록 분할 · 탑재 순서",
            FontId::monospace(12.5),
            Color32::WHITE,
        );
        ui.add_space(6.);
        // Bottom half: Erection Gantt timeline & block list
        ScrollArea::vertical().show(ui, |ui| {
            let total_weeks = (n + 3) as f32;
            for k in 0..n {
                ui.horizontal(|ui| {
                    let sel = self.block == k + 1;
                    if ui
                        .selectable_label(
                            sel,
                            format!(
                                "B-{:02}  (#{}탑재 · {:.0} t)",
                                k + 1,
                                order_of[k],
                                weights[k]
                            ),
                        )
                        .clicked()
                    {
                        self.block = k + 1;
                    }
                    let (bar_res, bp) =
                        ui.allocate_painter(vec2(ui.available_width().max(160.), 20.), Sense::hover());
                    let br = bar_res.rect;
                    bp.rect_filled(br, 3., rgb(235, 241, 247));
                    let start = (order_of[k] - 1) as f32 / total_weeks;
                    let end = (order_of[k] + 2) as f32 / total_weeks;
                    let seg = Rect::from_min_max(
                        pos2(br.left() + br.width() * start, br.top() + 2.),
                        pos2(br.left() + br.width() * end, br.bottom() - 2.),
                    );
                    bp.rect_filled(seg, 3., palette[k % palette.len()]);
                    bp.text(
                        seg.center(),
                        Align2::CENTER_CENTER,
                        format!("W{}–W{}", order_of[k], order_of[k] + 2),
                        FontId::proportional(11.),
                        Color32::WHITE,
                    );
                });
            }
        });
    }
    fn structure(&mut self, ui: &mut Ui) {
        let n = self.d[5] as usize;
        self.block = self.block.min(n).max(1);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["3D 블록 구조", "조립 블록 계획", "부재 네스팅"].iter().enumerate() {
                ui.selectable_value(&mut self.struct_tab, i, *t);
            }
            ui.separator();
            ui.label("블록");
            ui.add(DragValue::new(&mut self.block).range(1..=n));
            ui.label("갑판 수");
            ui.add(DragValue::new(&mut self.layout[0]).range(1..=6));
            ui.label("프레임 간격 수");
            ui.add(DragValue::new(&mut self.layout[1]).range(2..=24));
            if self.struct_tab == 0 {
                ui.checkbox(&mut self.shell, "외판");
                ui.checkbox(&mut self.decks, "갑판");
                ui.checkbox(&mut self.posts, "기둥");
            }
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
        if self.struct_tab == 1 {
            self.assembly_plan(ui);
            return;
        }
        if self.struct_tab == 2 {
            self.plate_nesting(ui);
            return;
        }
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
    fn plate_nesting(&mut self, ui: &mut Ui) {
        let d = self.d;
        let [levels, bays] = self.layout;
        let bl = d[0] / d[5];
        let plate_w = 12.0f32;
        let plate_h = 3.0f32;
        let parts: Vec<(&str, f32, f32, Color32)> = vec![
            ("SHL-P01 외판", (bl * 0.24).clamp(2.4, 4.6), 1.45, rgb(42, 134, 206)),
            ("SHL-S02 외판", (bl * 0.24).clamp(2.4, 4.6), 1.45, rgb(42, 134, 206)),
            ("DK-01 갑판", (d[1] * 0.14).clamp(2.2, 3.8), 1.38, rgb(34, 162, 118)),
            ("BHD-01 격벽", (d[2] * 0.19).clamp(2.0, 3.4), 1.35, rgb(224, 142, 42)),
            ("WEB-F01 늑골", 2.1, 1.25, rgb(138, 102, 204)),
            ("WEB-F02 늑골", 2.1, 1.25, rgb(138, 102, 204)),
            ("BRK-01 브래킷", 1.35, 1.15, rgb(206, 86, 94)),
            ("BRK-02 브래킷", 1.35, 1.15, rgb(206, 86, 94)),
        ];
        // Simple shelf-pack on 12m x 3m steel plate
        let mut placements = vec![];
        let (mut cx, mut cy, mut row_h) = (0.12f32, 0.12f32, 0.0f32);
        let mut used_area = 0.0f32;
        let mut cut_len = 0.0f32;
        for (name, w, h, col) in &parts {
            if cx + w > plate_w - 0.12 {
                cx = 0.12;
                cy += row_h + 0.10;
                row_h = 0.;
            }
            if cy + h <= plate_h - 0.10 {
                placements.push((*name, cx, cy, *w, *h, *col));
                used_area += w * h;
                cut_len += 2. * (w + h);
                cx += w + 0.12;
                row_h = row_h.max(*h);
            }
        }
        let util = used_area / (plate_w * plate_h) * 100.;
        let scrap = (100. - util).max(0.);
        let cut_min = cut_len / 2.6;
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!(
                "B-{:02} 강판 네스팅  |  AH36 12,000 × 3,000 × 14t  |  사용률 {:.1}%  ·  스크랩 {:.1}%  ·  절단장 {:.1} m (예상 {:.1}분)",
                self.block, util, scrap, cut_len, cut_min
            ));
            ui.label(format!("(갑판 {levels}층 · 프레임 {bays}칸 기준)"));
        });
        let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
        let r = p.clip_rect().shrink(18.);
        p.rect_filled(p.clip_rect(), 4., rgb(28, 34, 44));
        let scale = (r.width() / plate_w).min((r.height() - 30.) / plate_h);
        let origin = r.center() - vec2(plate_w * scale * 0.5, plate_h * scale * 0.5);
        let sheet = Rect::from_min_size(origin, vec2(plate_w * scale, plate_h * scale));
        p.rect_filled(sheet, 0., rgb(16, 24, 38));
        p.rect_stroke(sheet, 0., (1.8, rgb(92, 190, 248)), StrokeKind::Outside);
        for (name, x, y, w, h, col) in placements {
            let pr = Rect::from_min_size(
                origin + vec2(x * scale, y * scale),
                vec2(w * scale, h * scale),
            );
            p.rect_filled(pr, 2., col.gamma_multiply(0.45));
            p.rect_stroke(pr, 2., (1.5, col.linear_multiply(1.4)), StrokeKind::Inside);
            p.text(
                pr.center(),
                Align2::CENTER_CENTER,
                format!("{name}\n{:.0}×{:.0}", w * 1000., h * 1000.),
                FontId::monospace(11.),
                Color32::WHITE,
            );
        }
        p.text(
            sheet.left_top() - vec2(0., 18.),
            Align2::LEFT_TOP,
            format!("NC NESTING PLAN   /   BLOCK B-{:02}   (KERF 2.0 mm · PLASMA CUT)", self.block),
            FontId::monospace(12.),
            rgb(174, 214, 244),
        );
    }
}
fn resistance_point(d: D, speed_kn: f32) -> (f32, f32, f32) {
    let v = (speed_kn * 0.514444).max(0.2);
    let vol = volume(d, d[3], 0., 1.).max(1.);
    let cb = (vol / (d[0] * d[1] * d[3]).max(1.)).clamp(0.45, 0.95);
    // Mumford wetted surface approximation
    let s_wet = 1.7 * d[0] * d[3] + vol / d[3].max(0.5);
    let rn = (v * d[0] / 1.188e-6).max(1e5);
    let cf = 0.075 / (rn.log10() - 2.).powi(2);
    let fn_num = v / (9.80665 * d[0]).sqrt();
    let k1 = 0.14 + 0.28 * (cb * d[1] / d[0]);
    let cw = (0.0004 + 0.018 * cb * (fn_num / 0.24).powi(4)).min(0.012);
    let ct = cf * (1. + k1) + cw + 0.0004;
    let rt_kn = 0.5 * 1.025 * s_wet * v * v * ct;
    let pe_kw = rt_kn * v;
    let pb_kw = pe_kw / 0.62;
    (rt_kn, pe_kw, pb_kw)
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
    fn hydro(&mut self, ui: &mut Ui) {
        let d = self.d;
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["정수력 곡선", "저항 · 추진 추정"].iter().enumerate() {
                ui.selectable_value(&mut self.hydro_tab, i, *t);
            }
            if self.hydro_tab == 1 {
                ui.separator();
                ui.label("설계 선속");
                ui.add(Slider::new(&mut self.design_speed, 6.0..=30.0).suffix(" kn").fixed_decimals(1));
            }
        });
        if self.hydro_tab == 1 {
            let (rt, pe, pb) = resistance_point(d, self.design_speed);
            let fn_num = (self.design_speed * 0.514444) / (9.80665 * d[0]).sqrt();
            ui.columns(4, |cols| {
                for (u, (k, v)) in cols.iter_mut().zip([
                    ("프루드 수 Fn", format!("{fn_num:.3}")),
                    ("전저항 RT", format!("{rt:.1} kN")),
                    ("유효마력 PE", format!("{pe:.0} kW")),
                    ("추정 축마력 PB", format!("{pb:.0} kW")),
                ]) {
                    Frame::new().fill(rgb(236, 244, 253)).corner_radius(5.).inner_margin(8).show(u, |ui| {
                        ui.set_width((ui.available_width() - 2.).max(60.));
                        ui.label(RichText::new(k).size(11.5).color(rgb(75, 96, 118)));
                        ui.label(RichText::new(v).size(16.).strong().color(NAVY));
                    });
                }
            });
            ui.small("ITTC-1957 마찰저항 + 조파저항 근사 추정 · 추진효율 0.62 가정 (예비 검토용)");
            let pts_data: Vec<(f32, f32, f32)> = (4..=30)
                .map(|sp| {
                    let (r, _, p_b) = resistance_point(d, sp as f32);
                    (sp as f32, r, p_b)
                })
                .collect();
            let max_r = pts_data.iter().map(|v| v.1).fold(10., f32::max);
            let max_p = pts_data.iter().map(|v| v.2).fold(100., f32::max);
            let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
            let r = p.clip_rect().shrink2(vec2(62., 34.));
            let q = |sp: f32, frac: f32| {
                pos2(
                    r.left() + r.width() * (sp - 4.) / 26.,
                    r.bottom() - r.height() * frac,
                )
            };
            for i in 0..=5 {
                let f = i as f32 / 5.;
                line(&p, q(4., f), q(30., f), Color32::LIGHT_GRAY);
                label(&p, q(4., f) - vec2(54., 7.), format!("{:.0}kN", f * max_r));
            }
            for sp in (4..=30).step_by(2) {
                line(&p, q(sp as f32, 0.), q(sp as f32, 1.), Color32::LIGHT_GRAY);
                label(&p, q(sp as f32, 0.) + vec2(-10., 6.), format!("{sp}kn"));
            }
            p.add(Shape::line(
                pts_data.iter().map(|(sp, rt, _)| q(*sp, rt / max_r)).collect(),
                (2.3, rgb(206, 62, 54)),
            ));
            p.add(Shape::line(
                pts_data.iter().map(|(sp, _, pb)| q(*sp, pb / max_p)).collect(),
                (2.3, rgb(24, 108, 206)),
            ));
            let dx = q(self.design_speed, 0.).x;
            p.line_segment([pos2(dx, r.top()), pos2(dx, r.bottom())], (1.4, rgb(14, 146, 98)));
            p.text(
                r.left_top() + vec2(8., 6.),
                Align2::LEFT_TOP,
                "적색: 전저항 RT (kN)   |   청색: 추정 축마력 PB (kW)   |   녹색: 설계 선속",
                FontId::proportional(12.),
                NAVY,
            );
            return;
        }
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
        ui.horizontal_wrapped(|ui| {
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

#[cfg(test)]
mod workspace_tests {
    use super::*;
    #[test]
    fn brand_name_is_unified() {
        assert_eq!(APP_NAME, "ShipCAD.ai");
        assert_eq!(env!("CARGO_PKG_NAME"), "shipcad-ai");
    }
    #[test]
    fn ship_presets_are_valid_and_distinct() {
        let ctx = Context::default();
        let mut app = Studio::new(&ctx, None);
        for (i, p) in PRESETS.iter().enumerate() {
            assert!((0..6).all(|k| (MIN[k]..=MAX[k]).contains(&p.d[k])), "{}", p.name);
            assert!(p.d[3] <= p.d[2], "{}", p.name);
            assert_eq!(p.d[5].fract(), 0., "{}", p.name);
            assert!((1..=6).contains(&p.layout[0]), "{}", p.name);
            assert!((2..=24).contains(&p.layout[1]), "{}", p.name);
            assert!((0.1..=5.).contains(&p.density), "{}", p.name);
            assert!((0.0..=100.).contains(&p.fill), "{}", p.name);
            let m = mass(p.d);
            let cb = m / 1.025 / p.d[0] / p.d[1] / p.d[3];
            let (km, gz) = stability(p.d);
            let gm = km - p.kg;
            assert!(m > 1000. && m.is_finite(), "{} mass={m}", p.name);
            assert!((0.55..=0.92).contains(&cb), "{} cb={cb}", p.name);
            assert!(gm > 0.5, "{} km={km} kg={} gm={gm}", p.name, p.kg);
            assert!(gz.iter().all(|v| v.is_finite()), "{}", p.name);
            app.apply_preset(i);
            assert_eq!(app.d, p.d);
            assert_eq!(app.layout, p.layout);
            assert_eq!(app.vessel_label(), p.name);
        }
    }
    #[test]
    fn desktop_pages_render() {
        let ctx = Context::default();
        let mut app = Studio::new(&ctx, None);
        for size in [vec2(940., 640.), vec2(1340., 840.)] {
            for view in 0..MODES.len() {
                app.view = view;
                let output = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| app.draw(ctx),
                );
                assert!(output.shapes.len() > 30, "{}", MODES[view]);
                assert_eq!(app.view, view);
            }
        }
        // Verify new sub-views: assembly planning & IMO criteria & block weights
        app.view = 6;
        app.struct_tab = 1;
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(out.shapes.len() > 30, "assembly_plan");
        let (km, arms) = stability(INIT);
        let gz: Vec<_> = arms
            .iter()
            .enumerate()
            .map(|(i, a)| a - 8. * (i as f32 * 5.).to_radians().sin())
            .collect();
        let crit = imo_criteria(km, 8., &gz);
        assert!(crit.iter().all(|c| c.4), "default hull should pass IMO IS criteria");
        let w_total: f32 = (0..7).map(|k| block_steel_weight(INIT, 4, k)).sum();
        assert!(w_total > 1000. && w_total.is_finite());
        // Verify resistance & powering, damage stability, nesting, and full-ship AI orchestration
        let (rt, pe, pb) = resistance_point(INIT, 16.0);
        assert!(rt > 0. && pe > 0. && pb > pe);
        app.hydro_tab = 1;
        app.view = 3;
        let out_res = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(out_res.shapes.len() > 30, "resistance_view");
        app.stab_tab = 1;
        app.view = 5;
        let out_dmg = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(out_dmg.shapes.len() > 30, "damage_stability_view");
        app.struct_tab = 2;
        app.view = 6;
        let out_nest = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(out_nest.shapes.len() > 30, "plate_nesting_view");
        app.run_full_ship_ai_design();
        assert!(!app.ai_summary.is_empty());
        assert!(review::check(app.d, &app.fit.equipment(), &app.elec.rows).is_ok());
        // Verify empirical ship dataset loading & benchmark validation tab
        for idx in 0..app.empirical.ships.len() {
            app.apply_empirical(idx);
            let snap = (
                app.d,
                app.layout,
                app.fill,
                app.density,
                app.fit.equipment(),
                app.fit.dn,
                app.fit.route,
                app.elec.rows.clone(),
            );
            assert!(
                manager::valid(&snap),
                "empirical ship {} produced invalid snapshot (layout={:?})",
                app.empirical.ships[idx].code,
                app.layout
            );
            assert!(
                review::check(app.d, &snap.4, &snap.7).is_ok(),
                "empirical ship {} failed outfitting/electrical check",
                app.empirical.ships[idx].code
            );
        }
        app.apply_empirical(0); // KCS
        assert_eq!(app.vessel_label(), "KCS");
        assert!((app.d[0] - 230.0).abs() < 0.01);
        app.view = 10;
        app.manager.tab = 5;
        let out_emp = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
                ..Default::default()
            },
            |ctx| app.draw(ctx),
        );
        assert!(out_emp.shapes.len() > 30, "empirical_db_view");
    }
}
