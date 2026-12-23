use super::*;
use std::path::Path;
type Plan = Vec<[f32; 3]>;
const TYPES: [&str; 4] = ["탱크", "펌프", "밸브", "분전반"];
const TAG: [&str; 4] = ["TK", "P", "V", "DB"];
const SPECS: [(&str, f32, f32); 4] = [
    ("CS SCH-40", 1.0, 7850.),
    ("CS SCH-80", 1.38, 7850.),
    ("SUS316L", 0.92, 8000.),
    ("CuNi 90/10", 0.95, 8900.),
];
fn pipe_unit_weight(dn: usize, spec: usize) -> f32 {
    let (_, sch, rho) = SPECS[spec.min(SPECS.len() - 1)];
    let d_m = (dn as f32).max(15.) * 0.001 + 0.006;
    let t_m = (0.0028 + d_m * 0.036) * sch;
    PI * (d_m - t_m).max(0.004) * t_m * rho
}
#[derive(Default)]
pub struct Fit {
    pub(super) items: Plan,
    active: usize,
    mode: usize,
    angle: f32,
    zoom: f32,
    pub(super) dn: usize,
    spec: usize,
    brief: String,
    pending: Option<std::sync::mpsc::Receiver<Result<Plan, String>>>,
    proposal: Option<Plan>,
    msg: String,
    pub(super) route: bool,
    hidden: [bool; 3],
    moving: Option<usize>,
}
pub(super) fn valid(a: &Plan) -> bool {
    (1..=24).contains(&a.len())
        && a.iter().all(|[k, x, y]| {
            k.fract() == 0.
                && (0.0..=3.).contains(k)
                && (6.0..=94.).contains(x)
                && (10.0..=90.).contains(y)
        })
}
fn automatic() -> Plan {
    vec![
        [0., 12., 24.],
        [1., 31., 24.],
        [2., 54., 24.],
        [0., 82., 24.],
        [0., 82., 72.],
        [2., 58., 72.],
        [1., 38., 72.],
        [3., 12., 75.],
    ]
}
pub(super) fn tag(i: usize, a: [f32; 3]) -> String {
    format!("{}-{:03}", TAG[a[0] as usize], 101 + i)
}
impl Fit {
    pub fn import_equipment(&mut self, plan: Plan, append: bool) {
        if !append { self.items.clear(); }
        self.active = self.items.len();
        self.items.extend(plan);
        self.mode = 0;
        self.moving = None;
        self.zoom = 0.;
        self.pending = None;
        self.proposal = None;
        self.msg.clear();
    }
    pub fn save(&self, path: &Path) -> bool {
        std::fs::write(
            path.with_extension("fit.json"),
            serde_json::to_string(&(&self.items, self.dn, self.route)).unwrap(),
        )
        .is_ok()
    }
    pub fn load(path: &Path) -> Self {
        let mut f = Self::default();
        if let Some((items, dn, route)) = std::fs::read(path.with_extension("fit.json"))
            .ok()
            .and_then(|v| serde_json::from_slice::<(Plan, usize, bool)>(&v).ok())
            .filter(|(a, n, _)| valid(a) && *n <= 300)
        {
            f.items = items;
            f.dn = dn;
            f.route = route;
        }
        f
    }
    pub fn show(&mut self, ui: &mut Ui, d: D, key: &mut String) {
        if self.items.is_empty() {
            self.items = automatic();
        }
        if self.zoom == 0. {
            self.zoom = 1.;
            self.angle = 0.55;
        }
        if self.dn == 0 {
            self.dn = 100;
        }
        let l = d[0] * 0.25;
        let w = d[1] * 0.8;
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["3D 의장", "평면 배치", "계통도", "2D 도면", "자재표", "배관 카탈로그"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.mode, i, *name);
            }
            ui.separator();
            if ui.button("기본 자동 배치").clicked() {
                self.items = automatic();
            }
            ui.checkbox(&mut self.route, "Y축 우선");
            if ui.button("시점 초기화").clicked() {
                self.zoom = 1.;
                self.angle = 0.55;
            }

            ui.label("DN");
            ui.add(DragValue::new(&mut self.dn).range(15..=300));
            ComboBox::from_id_salt("pipe_spec")
                .width(106.)
                .selected_text(SPECS[self.spec].0)
                .show_ui(ui, |ui| {
                    for (idx, (name, _, _)) in SPECS.iter().enumerate() {
                        ui.selectable_value(&mut self.spec, idx, *name);
                    }
                });
        });
        ui.horizontal_wrapped(|ui| {
            for (j, (label, color)) in [
                ("배관", rgb(0, 126, 68)),
                ("케이블 트레이", rgb(195, 115, 0)),
                ("장비 번호", NAVY),
            ]
            .into_iter()
            .enumerate()
            {
                let mut on = !self.hidden[j];
                if ui
                    .checkbox(&mut on, RichText::new(label).color(color))
                    .changed()
                {
                    self.hidden[j] = !on;
                }
            }
            ui.separator();
            ui.label("장비 끌기 · 배경 회전 · 휠 확대");
        });
        SidePanel::right("fit").exact_width(220.).show_inside(ui,|ui|{ScrollArea::vertical().show(ui,|ui|{
ui.strong("장비 목록  /  EQUIPMENT");
self.active=self.active.min(self.items.len()-1);
for(i,a)in self.items.iter().enumerate(){ui.selectable_value(&mut self.active,i,format!("{}    {}",tag(i,*a),TYPES[a[0]as usize]));}
ui.separator();
let i=self.active;let a=&mut self.items[i];
ui.add(Slider::new(&mut a[1],6.0..=94.).text("X %"));
ui.add(Slider::new(&mut a[2],10.0..=90.).text("Y %"));
ui.horizontal_wrapped(|ui|{for(k,t)in TYPES.iter().enumerate(){if ui.add_enabled(self.items.len()<24,Button::new(format!("+{t}"))).clicked(){self.active=self.items.len();self.items.push([k as f32,50.,50.]);}}});
ui.horizontal(|ui|{if ui.add_enabled(i>0,Button::new("순서 올림")).clicked(){self.items.swap(i,i-1);self.active=i-1;}
if ui.add_enabled(self.items.len()>1,Button::new("삭제")).clicked(){self.items.remove(i);self.active=0;}});
ui.separator();ui.strong("AI 의장 자동 설계");
ui.add(TextEdit::multiline(&mut self.brief).desired_rows(2).hint_text("예: 펌프 3대, 탱크는 우측"));
ui.add(TextEdit::singleline(key).password(true).hint_text("OpenAI API 키"));
ui.small("요청 시 구역 크기와 지시문 전송");
if let Some(rx)=&self.pending{ui.spinner();if let Ok(result)=rx.try_recv(){self.pending=None;match result{Ok(a)=>self.proposal=Some(a),Err(e)=>self.msg=e}}}
else if ui.add_enabled(!key.trim().is_empty(),Button::new("AI 배치 요청")).clicked(){
let(tx,rx)=std::sync::mpsc::channel();self.pending=Some(rx);self.msg.clear();self.proposal=None;
let key=key.trim().to_string();let brief=self.brief.clone();
std::thread::spawn(move||{
let body=serde_json::json!({"model":"gpt-4.1-mini","messages":[{"role":"user","content":format!("Ship machinery deck {l} by {w} m. Plan equipment in pipe connection order, minimize Manhattan length and avoid overlap. Return ONLY JSON array of 2-24 rows [type,xPercent,yPercent], type integer 0 tank 1 pump 2 valve 3 electrical panel (excluded from pipes). x 6..94 y 10..90. Preferences: {brief}")}]});
let _=tx.send(request(key,body).and_then(|v|serde_json::from_str::<Plan>(v["choices"][0]["message"]["content"].as_str().unwrap_or("")).ok().filter(valid).ok_or("배치 범위 오류 · 다시 요청하세요".into())));});
}
ui.label(&self.msg);
if let Some(plan)=self.proposal.clone(){for [k,x,y] in &plan{ui.label(format!("{}   {x:.1}%  {y:.1}%",TYPES[*k as usize]));}
if ui.button("제안 적용").clicked(){self.items=plan;self.active=0;self.proposal=None;}}
});});
        let mut pipes = vec![];
        let mut trays = vec![];
        let point = |a: [f32; 3]| vec2(a[1] * l / 100., a[2] * w / 100.);
        let mut prev = None;
        let mut clash = 0;
        for (i, &a) in self.items.iter().enumerate() {
            let q = point(a);
            for &b in &self.items[..i] {
                if (q - point(b)).length() < 2. {
                    clash += 1;
                }
            }
            if a[0] != 3. {
                if let Some(j) = prev {
                    pipes.push((j, i));
                }
                prev = Some(i);
            }
            if a[0] == 1. {
                if let Some(j) = self.items.iter().position(|a| a[0] == 3.) {
                    trays.push((j, i));
                }
            }
        }
        let len = |links: &Vec<(usize, usize)>| {
            links
                .iter()
                .map(|&(i, j)| {
                    let v = (point(self.items[i]) - point(self.items[j])).abs();
                    v.x + v.y
                })
                .sum::<f32>()
        };
        let pipe_len = len(&pipes);
        let tray_len = len(&trays);
        let unit_kg = pipe_unit_weight(self.dn, self.spec);
        let pipe_kg = pipe_len * unit_kg;
        let tray_cables = (trays.len() * 2 + 4) as f32;
        let tray_fill = (tray_cables * 3.8).min(100.);
        let tray_kg_m = tray_cables * 1.45;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!(
                "중앙 갑판 {:.1} × {:.1} m  |  배관 {} DN{} {:.1} m ({:.0} kg)  |  트레이 300×60 {:.1} m (충전 {:.0}% · {:.1} kg/m)  |  간섭 {}쌍",
                l, w, SPECS[self.spec].0, self.dn, pipe_len, pipe_kg, tray_len, tray_fill, tray_kg_m, clash
            ));
            if tray_fill > 60. {
                ui.colored_label(Color32::DARK_RED, "트레이 충전율 60% 초과");
            }
        });
        ui.small("목록 순서로 배관 연결 · 첫 분전반에서 펌프로 연결 · 수평 길이 기준");
        if self.mode == 3 {
            let (_, p) = ui.allocate_painter(ui.available_size(), Sense::hover());
            let sheet = p.clip_rect().shrink(10.);
            p.rect_filled(sheet, 0., Color32::WHITE);
            p.rect_stroke(sheet, 0., (1.8, NAVY), StrokeKind::Inside);
            let inner = sheet.shrink(16.);
            p.rect_stroke(inner, 0., (1.0, NAVY), StrokeKind::Inside);
            for c in 0..6 {
                let x = inner.left() + inner.width() * (c as f32 + 0.5) / 6.;
                p.text(pos2(x, sheet.top() + 8.), Align2::CENTER_CENTER, format!("{}", c + 1), FontId::monospace(10.), NAVY);
            }
            for r_i in 0..4 {
                let y = inner.top() + inner.height() * (r_i as f32 + 0.5) / 4.;
                p.text(pos2(sheet.left() + 8., y), Align2::CENTER_CENTER, ["A", "B", "C", "D"][r_i], FontId::monospace(10.), NAVY);
            }
            let right_col = inner.width() * 0.28;
            let draw_area = Rect::from_min_max(inner.min, pos2(inner.right() - right_col, inner.bottom()));
            let info_area = Rect::from_min_max(pos2(draw_area.right(), inner.top()), inner.max);
            line(&p, pos2(draw_area.right(), inner.top()), pos2(draw_area.right(), inner.bottom()), NAVY);
            let plan_box = Rect::from_min_max(draw_area.min + vec2(18., 28.), pos2(draw_area.right() - 18., draw_area.top() + draw_area.height() * 0.55));
            let elev_box = Rect::from_min_max(pos2(draw_area.left() + 18., plan_box.bottom() + 34.), draw_area.max - vec2(18., 24.));
            p.text(plan_box.left_top() - vec2(0., 16.), Align2::LEFT_TOP, format!("PLAN VIEW  —  MACHINERY DECK ({l:.1} × {w:.1} m)"), FontId::monospace(11.5), NAVY);
            p.rect_stroke(plan_box, 0., (1.2, NAVY), StrokeKind::Middle);
            let to_plan = |q: Vec2| pos2(plan_box.left() + q.x / l * plan_box.width(), plan_box.top() + q.y / w * plan_box.height());
            for &(i, j) in &pipes {
                let a = point(self.items[i]);
                let b = point(self.items[j]);
                let m = if self.route { vec2(a.x, b.y) } else { vec2(b.x, a.y) };
                p.add(Shape::line(vec![to_plan(a), to_plan(m), to_plan(b)], (1.8, rgb(12, 134, 64))));
            }
            for &(i, j) in &trays {
                let a = point(self.items[i]);
                let b = point(self.items[j]);
                let m = if self.route { vec2(a.x, b.y) } else { vec2(b.x, a.y) };
                p.add(Shape::line(vec![to_plan(a), to_plan(m), to_plan(b)], (1.4, rgb(212, 132, 12))));
            }
            for (i, &a) in self.items.iter().enumerate() {
                let pt = to_plan(point(a));
                p.circle(pt, 7., Color32::WHITE, (1.2, NAVY));
                p.text(pt + vec2(0., -10.), Align2::CENTER_BOTTOM, tag(i, a), FontId::monospace(10.), NAVY);
            }
            // Elevation view
            p.text(elev_box.left_top() - vec2(0., 16.), Align2::LEFT_TOP, "ELEVATION VIEW  —  LONGITUDINAL ARRANGEMENT", FontId::monospace(11.5), NAVY);
            p.rect_stroke(elev_box, 0., (1.2, NAVY), StrokeKind::Middle);
            let deck_y = elev_box.bottom() - 18.;
            line(&p, pos2(elev_box.left(), deck_y), pos2(elev_box.right(), deck_y), NAVY);
            for (i, &a) in self.items.iter().enumerate() {
                let x = elev_box.left() + a[1] / 100. * elev_box.width();
                let h_px = [44., 22., 18., 34.][a[0] as usize];
                let box_r = Rect::from_min_max(pos2(x - 10., deck_y - h_px), pos2(x + 10., deck_y));
                p.rect_stroke(box_r, 0., (1.1, NAVY), StrokeKind::Middle);
                p.text(pos2(x, box_r.top() - 4.), Align2::CENTER_BOTTOM, tag(i, a), FontId::monospace(9.5), NAVY);
            }
            // Right column: MTO list + Title Block
            let tb_h = 112.;
            let mto_rect = Rect::from_min_max(info_area.min + vec2(8., 8.), pos2(info_area.right() - 8., info_area.bottom() - tb_h - 6.));
            p.text(mto_rect.left_top(), Align2::LEFT_TOP, "MTO / BILL OF MATERIALS", FontId::monospace(11.), NAVY);
            let mut y = mto_rect.top() + 18.;
            for line_txt in [
                format!("PIPE  {}  DN{}", SPECS[self.spec].0, self.dn),
                format!("  LEN {:.1} m  /  WT {:.0} kg", pipe_len, pipe_kg),
                format!("TRAY  300x60  {:.1} m  ({:.0}%)", tray_len, tray_fill),
                format!("EQUIP COUNT : {} EA", self.items.len()),
            ] {
                p.text(pos2(mto_rect.left(), y), Align2::LEFT_TOP, line_txt, FontId::monospace(10.5), NAVY);
                y += 15.;
            }
            y += 6.;
            for (i, &a) in self.items.iter().enumerate() {
                if y > mto_rect.bottom() - 14. {
                    break;
                }
                let q = point(a);
                p.text(
                    pos2(mto_rect.left(), y),
                    Align2::LEFT_TOP,
                    format!("{:<6} {:<4} ({:.1},{:.1})", tag(i, a), TYPES[a[0] as usize], q.x, q.y),
                    FontId::monospace(10.),
                    rgb(55, 76, 98),
                );
                y += 14.;
            }
            let tb = Rect::from_min_max(pos2(info_area.left(), info_area.bottom() - tb_h), info_area.max);
            p.rect_filled(Rect::from_min_size(tb.min, vec2(tb.width(), 24.)), 0., rgb(17, 34, 54));
            p.text(tb.min + vec2(8., 12.), Align2::LEFT_CENTER, format!("{APP_NAME}  ·  PRODUCTION DRAWING"), FontId::monospace(11.), Color32::WHITE);
            p.rect_stroke(tb, 0., (1.2, NAVY), StrokeKind::Inside);
            for (k, txt) in [
                format!("DWG NO : SC-OF-DN{}-01", self.dn),
                format!("TITLE  : MACHINERY OUTFITTING GA"),
                format!("SPEC   : {}  |  SCALE 1:100", SPECS[self.spec].0),
                format!("REV    : R01  |  SHEET A3 (CONCEPT)"),
            ]
            .into_iter()
            .enumerate()
            {
                let ly = tb.top() + 34. + k as f32 * 19.;
                line(&p, pos2(tb.left(), ly - 7.), pos2(tb.right(), ly - 7.), rgb(195, 208, 222));
                p.text(pos2(tb.left() + 8., ly), Align2::LEFT_TOP, txt, FontId::monospace(10.5), NAVY);
            }
            return;
        }
        if self.mode == 5 {
            ui.strong("배관 사양 · 카탈로그  /  PIPE CATALOGUE & SPEC");
            ui.label("항목을 클릭하면 현재 의장 배관 DN 및 사양에 즉시 적용됩니다.");
            ui.horizontal_wrapped(|ui| {
                for (idx, (name, _, rho)) in SPECS.iter().enumerate() {
                    if ui
                        .selectable_label(self.spec == idx, format!("{name} ({rho:.0} kg/m³)"))
                        .clicked()
                    {
                        self.spec = idx;
                    }
                }
            });
            ui.separator();
            ScrollArea::vertical().show(ui, |ui| {
                Grid::new("catalogue")
                    .striped(true)
                    .spacing([22., 6.])
                    .show(ui, |ui| {
                        for h in ["호칭경 DN", "외경 OD(mm)", "두께 t(mm)", "플랜지 등급", "단위중량(kg/m)", "적용"] {
                            ui.strong(h);
                        }
                        ui.end_row();
                        let (_, sch, _) = SPECS[self.spec];
                        for dn in [25usize, 40, 50, 65, 80, 100, 125, 150, 200, 250, 300] {
                            let od = dn as f32 + 6. + (dn as f32 * 0.06);
                            let thk = (2.8 + od * 0.036) * sch;
                            let wt = pipe_unit_weight(dn, self.spec);
                            let flg = if self.spec == 1 { "ANSI 300#" } else { "JIS 10K / ANSI 150#" };
                            ui.label(format!("DN {dn}"));
                            ui.label(format!("{od:.1}"));
                            ui.label(format!("{thk:.2}"));
                            ui.label(flg);
                            ui.label(format!("{wt:.2}"));
                            let active = self.dn == dn;
                            if ui.selectable_label(active, if active { "적용 중" } else { "선택" }).clicked() {
                                self.dn = dn;
                            }
                            ui.end_row();
                        }
                    });
            });
            return;
        }
        if self.mode == 4 {
            let mut rows = format!(
                "태그\t품목\t사양 / X(m)\t수량 / Y(m)\n배관 DN{}\t{}\t{:.2} m\t{:.1} kg ({:.1} kg/m)\n트레이\t300×60\t{:.2} m\t충전 {:.0}% ({:.1} kg/m)\n",
                self.dn,
                SPECS[self.spec].0,
                pipe_len,
                pipe_kg,
                unit_kg,
                tray_len,
                tray_fill,
                tray_kg_m
            );
            for (i, &a) in self.items.iter().enumerate() {
                let q = point(a);
                rows += &format!(
                    "{}\t{}\t{:.2}\t{:.2}\n",
                    tag(i, a),
                    TYPES[a[0] as usize],
                    q.x,
                    q.y
                );
            }
            if ui.button("자재표 복사").clicked() {
                ui.ctx().copy_text(rows.clone());
            }
            ScrollArea::vertical().show(ui, |ui| {
                Grid::new("materials")
                    .striped(true)
                    .spacing([36., 7.])
                    .show(ui, |ui| {
                        for row in rows.lines() {
                            for col in row.split('\t') {
                                ui.label(col);
                            }
                            ui.end_row();
                        }
                    });
            });
            return;
        }
        let (res, p) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let r = res.rect;
        if res.dragged() && self.moving.is_none() && self.mode == 0 {
            self.angle += res.drag_delta().x * 0.01;
        }
        if res.hovered() {
            self.zoom =
                (self.zoom * (ui.input(|i| i.smooth_scroll_delta.y) * 0.002).exp()).clamp(0.5, 3.);
        }
        let iso = self.mode == 0;
        let (s, c) = if iso { self.angle.sin_cos() } else { (0., 1.) };
        let h = if iso { 0.58 } else { 1. };
        let scale = self.zoom
            * 0.89
            * (r.width() / (l * c.abs() + w * s.abs()))
                .min(r.height() / ((l * s.abs() + w * c.abs()) * h + 5.));
        let proj = |q: Vec2, z: f32| {
            let v = q - vec2(l, w) * 0.5;
            r.center()
                + vec2(
                    v.x * c + v.y * s,
                    (-v.x * s + v.y * c) * h + if iso { 1.5 - z } else { 0. },
                ) * scale
        };
        let diagram = self.mode == 2;
        p.rect_filled(
            r,
            0.,
            if diagram {
                Color32::WHITE
            } else {
                rgb(235, 239, 244)
            },
        );
        if !diagram {
            p.add(Shape::convex_polygon(
                [Vec2::ZERO, vec2(l, 0.), vec2(l, w), vec2(0., w)]
                    .map(|q| proj(q, 0.))
                    .to_vec(),
                rgb(180, 210, 220),
                (1., NAVY),
            ));
            for i in 0..=16 {
                let x = l * i as f32 / 16.;
                line(
                    &p,
                    proj(vec2(x, 0.), 0.),
                    proj(vec2(x, w), 0.),
                    rgb(155, 170, 184),
                );
            }
        }
        if iso {
            let steel = rgb(45, 113, 141);
            for j in 0..=12 {
                let x = l * j as f32 / 12.;
                let a = vec2(x, 0.);
                let b = vec2(x, w);
                p.line_segment([proj(a, 0.), proj(b, 0.)], (1.2, steel));
                for q in [a, b] {
                    let height = if j % 3 == 0 { 1.5 } else { 0.8 };
                    p.line_segment([proj(q, 0.), proj(q, height)], (3., steel));
                }
            }
            for y in [0., w] {
                for z in [0., 0.8] {
                    p.line_segment([proj(vec2(0., y), z), proj(vec2(l, y), z)], (2., steel));
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.moving = None;
        }
        if let Some(i) = self.moving.filter(|&i| i < self.items.len()) {
            let v = res.drag_delta() / scale;
            let a = &mut self.items[i];
            a[1] = (a[1] + 100. * (v.x * c - v.y * s / h) / l).clamp(6., 94.);
            a[2] = (a[2] + 100. * (v.x * s + v.y * c / h) / w).clamp(10., 90.);
        }
        for (layer, (links, z, col, size)) in [
            (&pipes, 1., rgb(13, 164, 66), self.dn as f32 / 18.),
            (&trays, 3., rgb(232, 159, 18), 8.),
        ]
        .into_iter()
        .enumerate()
        {
            if self.hidden[layer] {
                continue;
            }
            for &(i, j) in links {
                let a = point(self.items[i]);
                let b = point(self.items[j]);
                let m = if self.route {
                    vec2(a.x, b.y)
                } else {
                    vec2(b.x, a.y)
                };
                let pts = [proj(a, 1.), proj(a, z), proj(m, z), proj(b, z), proj(b, 1.)];
                for (t, color) in [
                    (size + 2., col.gamma_multiply(0.55)),
                    (size, col),
                    (size * 0.28, col.linear_multiply(1.7)),
                ] {
                    p.add(Shape::line(
                        pts.to_vec(),
                        (if diagram { 1.5 } else { t }, color),
                    ));
                }
            }
        }
        let mut order: Vec<_> = self.items.iter().copied().enumerate().collect();
        order.sort_by(|a, b| proj(point(a.1), 0.).y.total_cmp(&proj(point(b.1), 0.).y));
        for (i, a) in order {
            let k = a[0] as usize;
            let q = point(a);
            let color = [
                rgb(236, 170, 20),
                rgb(24, 91, 201),
                rgb(13, 148, 80),
                rgb(103, 111, 137),
            ][k];
            let rad = ([1.2, 0.85, 0.45, 0.8][k] * scale).clamp(6., 38.);
            let top = proj(q, [3., 1., 1., 2.][k]);
            let bottom = proj(q, 0.);
            if iso {
                let oval = |at: Pos2, radius: f32, col: Color32| {
                    p.add(Shape::ellipse_filled(at, vec2(radius, radius * h), col));
                };
                let tube = |a: Pos2, b: Pos2, radius: f32, col: Color32| {
                    let normal = (b - a).normalized().rot90();
                    for j in -14..=14 {
                        let f = j as f32 / 14.;
                        let dx = normal * f * radius;
                        p.line_segment(
                            [a + dx, b + dx],
                            (
                                radius / 7. + 1.,
                                col.gamma_multiply((1.08 - 0.55 * (f - 0.25).abs()).clamp(0.4, 1.)),
                            ),
                        );
                    }
                };
                match k {
                    0 => {
                        oval(bottom, rad, color.gamma_multiply(0.55));
                        tube(bottom, top, rad, color);
                        for f in [0.12, 0.85] {
                            let center = bottom.lerp(top, f);
                            p.add(Shape::line(
                                (0..=32)
                                    .map(|n| {
                                        let t = n as f32 * PI / 32.;
                                        center + vec2(t.cos(), h * t.sin()) * rad
                                    })
                                    .collect(),
                                (1.6, rgb(156, 105, 28)),
                            ));
                        }
                        oval(top, rad, rgb(255, 213, 96));
                        oval(top, rad * 0.4, NAVY);
                        oval(top - vec2(0., 3.), rad * 0.35, color);
                    }
                    1 => {
                        let axis = vec2(c, -s * h) * rad;
                        p.line_segment(
                            [bottom - axis * 1.7, bottom + axis * 1.7],
                            (rad * 1.1, NAVY),
                        );
                        tube(top - axis * 1.3, top + axis, rad * 0.74, color);
                        for j in 0..6 {
                            let t = top + axis * (j as f32 * 0.2 - 1.2);
                            oval(t, rad * 0.54, rgb(56, 137, 221));
                        }
                        p.circle_filled(top + axis, rad * 0.83, color);
                        p.circle_filled(top + axis, rad * 0.43, NAVY);
                    }
                    2 => {
                        p.circle_filled(top, rad, color);
                        let hub = top - vec2(0., rad * 2.);
                        p.line_segment([top, hub], (3., NAVY));
                        p.add(Shape::ellipse_stroke(
                            hub,
                            vec2(rad * 1.35, rad * 0.8),
                            (2.5, Color32::DARK_RED),
                        ));
                        p.line_segment(
                            [hub - vec2(rad, 0.), hub + vec2(rad, 0.)],
                            (2., Color32::DARK_RED),
                        );
                    }
                    _ => {
                        let rect = Rect::from_min_max(top - vec2(rad, 0.), bottom + vec2(rad, 0.));
                        p.rect_filled(rect, 1., color);
                        p.rect_filled(rect.shrink(2.), 1., rgb(205, 216, 228));
                        for j in 0..3 {
                            p.circle_filled(
                                top + vec2((j as f32 - 1.) * rad * 0.48, rad * 0.5),
                                2.,
                                [Color32::GREEN, Color32::YELLOW, Color32::RED][j],
                            );
                        }
                    }
                }
            } else {
                p.circle(
                    top,
                    rad,
                    if diagram { Color32::WHITE } else { color },
                    (1., NAVY),
                );
                p.text(
                    top,
                    Align2::CENTER_CENTER,
                    TAG[k],
                    FontId::proportional(11.),
                    if diagram { NAVY } else { Color32::WHITE },
                );
            }
            if i == self.active {
                p.circle_stroke(bottom, rad + 4., (2., rgb(242, 78, 29)));
            }
            if !self.hidden[2] {
                p.text(
                    bottom + vec2(0., rad + 3.),
                    Align2::CENTER_TOP,
                    tag(i, a),
                    FontId::monospace(12.),
                    NAVY,
                );
            }
            if res.hovered()
                && ui.input(|i| i.pointer.primary_pressed())
                && res.interact_pointer_pos().is_some_and(|pt| {
                    Rect::from_two_pos(top, bottom)
                        .expand(rad + 3.)
                        .contains(pt)
                })
            {
                self.moving = Some(i);
                self.active = i;
            }
        }
    }
}
#[test]
fn check_plan() {
    assert!(valid(&automatic()));
    assert!(!valid(&vec![[4., 20., 50.]; 2]));
}
impl Fit {
    pub fn equipment(&mut self) -> Plan {
        if self.items.is_empty() {
            self.items = automatic();
        }
        self.items.clone()
    }
    pub fn auto_configure(&mut self, d: D) {
        self.items = automatic();
        self.dn = if d[0] > 220. {
            150
        } else if d[0] > 140. {
            100
        } else {
            65
        };
        self.route = false;
    }
    pub fn summary(&mut self, d: D) -> (f32, f32, f32) {
        let eq = self.equipment();
        if self.dn == 0 {
            self.dn = 100;
        }
        let l = d[0] * 0.25;
        let w = d[1] * 0.8;
        let pt = |a: [f32; 3]| vec2(a[1] * l / 100., a[2] * w / 100.);
        let mut pipe_len = 0.;
        let mut tray_len = 0.;
        let mut prev = None;
        let db = eq.iter().find(|v| v[0] == 3.).copied();
        for &a in &eq {
            if a[0] != 3. {
                if let Some(p) = prev {
                    let v = (pt(p) - pt(a)).abs();
                    pipe_len += v.x + v.y;
                }
                prev = Some(a);
            }
            if a[0] == 1. {
                if let Some(b) = db {
                    let v = (pt(b) - pt(a)).abs();
                    tray_len += v.x + v.y;
                }
            }
        }
        (pipe_len, pipe_len * pipe_unit_weight(self.dn, self.spec), tray_len)
    }
}
