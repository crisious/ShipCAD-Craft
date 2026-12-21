use super::*;
use std::path::Path;
// Tag, input kW, route metres, bus, signal kind
pub(super) type Rows = Vec<(String, f32, f32, usize, usize)>;
const IO: [&str; 4] = ["DI", "DO", "AI", "AO"];
// 3-phase 440V 60Hz marine motor circuit sizing: returns (current A, cable mm2, voltage drop %, breaker A)
fn circuit_calc(kw: f32, length_m: f32) -> (f32, f32, f32, u32) {
    let current = (kw * 1000.) / (3f32.sqrt() * 440. * 0.85 * 0.90);
    let sizes = [
        (1.5, 16.),
        (2.5, 22.),
        (4., 30.),
        (6., 38.),
        (10., 53.),
        (16., 70.),
        (25., 94.),
        (35., 116.),
        (50., 145.),
        (70., 185.),
        (95., 225.),
        (120., 260.),
        (150., 300.),
        (185., 345.),
        (240., 405.),
    ];
    let cable = sizes
        .iter()
        .find(|(_, amp)| *amp >= current * 1.25)
        .map(|(s, _)| *s)
        .unwrap_or(240.);
    let vd_pct = (3f32.sqrt() * current * length_m * 0.0178 / cable) / 440. * 100.;
    let mccb = [16, 20, 32, 40, 63, 100, 125, 160, 250, 400, 630, 800, 1000, 1250]
        .into_iter()
        .find(|&a| a as f32 >= current * 1.25)
        .unwrap_or(1250);
    (current, cable, vd_pct, mccb)
}
pub(super) fn valid(r: &Rows) -> bool {
    (1..=32).contains(&r.len())
        && r.iter().enumerate().all(|(i, (name, p, m, b, s))| {
            !name.trim().is_empty()
                && name.chars().count() <= 18
                && !name.contains(['\n', '\r', '\t'])
                && !r[..i].iter().any(|a| a.0 == *name)
                && (0.0..=5000.).contains(p)
                && (0.0..=5000.).contains(m)
                && *b < 2
                && *s < 4
        })
}
pub(super) fn balance(rows: &mut Rows) {
    let mut order: Vec<_> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| rows[b].1.total_cmp(&rows[a].1));
    let mut sum = [0.; 2];
    for i in order {
        let b = usize::from(sum[0] > sum[1]);
        rows[i].3 = b;
        sum[b] += rows[i].1;
    }
}
#[derive(Default)]
pub struct Panel {
    pub(super) rows: Rows,
    selected: usize,
    mode: usize,
    brief: String,
    status: String,
    pending: Option<std::sync::mpsc::Receiver<Result<Rows, String>>>,
    proposal: Option<Rows>,
    old: Option<Rows>,
}
impl Panel {
    pub fn save(&self, path: &Path) -> bool {
        if !self.rows.is_empty() && !valid(&self.rows) {
            return false;
        }
        std::fs::write(
            path.with_extension("power.json"),
            serde_json::to_string(&self.rows).unwrap(),
        )
        .is_ok()
    }
    pub fn load(path: &Path) -> Self {
        Self {
            rows: std::fs::read(path.with_extension("power.json"))
                .ok()
                .and_then(|d| serde_json::from_slice(&d).ok())
                .filter(valid)
                .unwrap_or_default(),
            ..Default::default()
        }
    }
    fn apply(&mut self, r: Rows) {
        self.old = Some(std::mem::replace(&mut self.rows, r));
        self.selected = 0;
    }
    fn show_graph(&mut self, ui: &mut Ui) {
        let r = ui.available_rect_before_wrap();
        let height = (r.height() * 0.53).clamp(170., 335.);
        ScrollArea::horizontal()
            .id_salt("schematic")
            .show(ui, |ui| {
                let width = ui
                    .available_width()
                    .max(118. * self.rows.len() as f32 + 48.);
                let (res, p) = ui.allocate_painter(vec2(width, height), Sense::click());
                let r = res.rect;
                p.rect_filled(r, 0., Color32::WHITE);
                let colors = [rgb(24, 94, 178), rgb(10, 137, 101)];
                let title = |q: Pos2, t: String, c: Color32| {
                    p.text(q, Align2::CENTER_CENTER, t, FontId::proportional(13.), c);
                };
                let y = r.top();
                let x = r.left();
                if self.mode == 1 {
                    // Instrumentation 3-zone loop bands: Field -> Junction Box -> Marshalling/DCS
                    let z_top = y + 54.;
                    let z_h = (r.bottom() - z_top) / 3.;
                    for (zi, (zone_name, bg)) in [
                        ("제어실 / DCS·PLC", rgb(239, 246, 255)),
                        ("접속함 / JUNCTION BOX", rgb(246, 249, 252)),
                        ("현장 / FIELD INSTRUMENT", rgb(240, 250, 246)),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let band = Rect::from_min_size(pos2(x, z_top + zi as f32 * z_h), vec2(width, z_h));
                        p.rect_filled(band, 0., bg);
                        line(&p, band.left_top(), band.right_top(), rgb(210, 222, 236));
                        p.text(
                            band.left_top() + vec2(10., 8.),
                            Align2::LEFT_TOP,
                            zone_name,
                            FontId::proportional(11.5),
                            rgb(74, 96, 120),
                        );
                    }
                }
                for b in 0..2 {
                    let c = colors[b];
                    let a = y + 23. + b as f32 * 26.;
                    let total: f32 = self.rows.iter().filter(|e| e.3 == b).map(|e| e.1).sum();
                    title(
                        pos2(x + 77., a),
                        format!("MSB-{}   {:.1} kW", b + 1, total),
                        c,
                    );
                    p.line_segment([pos2(x + 150., a), pos2(r.right() - 14., a)], (2.5, c));
                }
                let mut j = 0;
                for b in 0..2 {
                    for (i, (name, kw, m, bus, signal)) in self.rows.iter().enumerate() {
                        if *bus != b {
                            continue;
                        }
                        let dx = (width - 154.) / self.rows.len() as f32;
                        let u = x + 150. + dx * (j as f32 + 0.5);
                        j += 1;
                        let a = y + 23. + b as f32 * 26.;
                        let z = r.bottom() - 78.;
                        let c = colors[b];
                        let cell = Rect::from_min_max(
                            pos2(u - dx * 0.48, y + 58.),
                            pos2(u + dx * 0.48, r.bottom() - 3.),
                        );
                        if i == self.selected {
                            p.rect_filled(cell, 3., rgb(226, 240, 254));
                        }
                        if res.clicked()
                            && res.interact_pointer_pos().is_some_and(|q| cell.contains(q))
                        {
                            self.selected = i;
                        }
                        p.circle_filled(pos2(u, a), 4., c);
                        line(&p, pos2(u, a), pos2(u, z), c);
                        let mid = (a + z) * 0.5;
                        let (amps, cable_mm2, vd_pct, mccb) = circuit_calc(*kw, *m);
                        if self.mode == 0 {
                            p.rect_filled(
                                Rect::from_center_size(pos2(u, mid), vec2(12., 22.)),
                                0.,
                                Color32::WHITE,
                            );
                            line(&p, pos2(u, mid + 11.), pos2(u - 8., mid - 10.), c);
                            title(pos2(u + 34., mid), format!("Q{:02} {mccb}A", i + 1), NAVY);
                            p.circle(pos2(u, z), 15., Color32::WHITE, (1.6, c));
                            title(pos2(u, z), "M".into(), c);
                            let vd_col = if vd_pct > 5. { Color32::RED } else { c };
                            title(pos2(u, z + 30.), name.clone(), NAVY);
                            title(
                                pos2(u, z + 47.),
                                format!("{kw:.0}kW · {amps:.0}A · {cable_mm2}mm²"),
                                c,
                            );
                            title(
                                pos2(u, z + 62.),
                                format!("Vd {vd_pct:.2}% · {m:.1}m"),
                                vd_col,
                            );
                        } else {
                            p.rect(
                                Rect::from_center_size(pos2(u, mid), vec2(62., 22.)),
                                2.,
                                Color32::WHITE,
                                (1., c),
                                StrokeKind::Middle,
                            );
                            title(pos2(u, mid), format!("JB-TB{:02}", i + 1), c);
                            p.circle(pos2(u, z - 4.), 15., Color32::WHITE, (1.4, c));
                            title(pos2(u, z - 4.), format!("{}", IO[*signal]), c);
                            title(pos2(u, z + 24.), name.clone(), NAVY);
                            title(
                                pos2(u, z + 42.),
                                format!("{}-{:02} · {}", IO[*signal], i + 1, if *signal >= 2 { "4-20mA" } else { "24VDC" }),
                                c,
                            );
                        }
                    }
                }
            });
    }
    pub fn show(&mut self, ui: &mut Ui, d: D, fit: &mut outfit::Fit, key: &mut String) {
        let mut imported = self.initialize(d, fit);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["전력 단선도", "계장 루프", "케이블 목록"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.mode, i, *t);
            }
            if ui
                .add_enabled(!imported.is_empty(), Button::new("의장 펌프로 교체"))
                .on_hover_text("첫 분전반 기준 수평 거리 · 펌프당 예시 15 kW")
                .clicked()
            {
                balance(&mut imported);
                self.apply(imported);
            }
            if ui.button("부하 균등 배분").clicked() {
                let mut r = self.rows.clone();
                balance(&mut r);
                self.apply(r);
            }
            if ui
                .add_enabled(self.old.is_some(), Button::new("이전 배치"))
                .clicked()
            {
                let r = self.old.take().unwrap();
                self.apply(r);
            }
        });
        SidePanel::right("power_edit").exact_width(228.).show_inside(ui,|ui|{ScrollArea::vertical().show(ui,|ui|{
self.selected=self.selected.min(self.rows.len()-1);
let i=self.selected;
ui.strong(format!("회로 속성   /   C-{:03}",i+1));
let (name,kw,m,b,s)=&mut self.rows[i];
ui.add(TextEdit::singleline(name).char_limit(18));
ui.horizontal(|ui|{ui.label("입력 전력");ui.add(DragValue::new(kw).range(0.0..=5000.).speed(0.1).suffix(" kW"));});
ui.horizontal(|ui|{ui.label("케이블 길이");ui.add(DragValue::new(m).range(0.0..=5000.).speed(0.1).suffix(" m"));});
ui.horizontal(|ui|{for j in 0..2{ui.selectable_value(b,j,format!("MSB-{}",j+1));}});
ui.horizontal(|ui|{for(j,t)in IO.iter().enumerate(){ui.selectable_value(s,j,*t);}});
ui.horizontal(|ui|{if ui.add_enabled(self.rows.len()<32,Button::new("회로 추가")).clicked(){let n=(1..).find(|n|!self.rows.iter().any(|a|a.0==format!("M-{n:03}"))).unwrap();self.selected=self.rows.len();self.rows.push((format!("M-{n:03}"),10.,20.,0,0));}
if ui.add_enabled(self.rows.len()>1,Button::new("삭제")).clicked(){self.rows.remove(i);self.selected=0;}});
if !valid(&self.rows){ui.colored_label(Color32::RED,"장비 태그는 빈칸 없이 고유하게 입력하세요");}
ui.separator();ui.strong("AI 계통전장 자동 설계");
ui.add(TextEdit::multiline(&mut self.brief).desired_rows(3).hint_text("예: 냉각 펌프 2대 추가, 서로 다른 모선에 배정"));
ui.add(TextEdit::singleline(key).password(true).hint_text("OpenAI API 키"));
ui.small("요청 시 회로 목록과 지시문을 전송합니다.");
if let Some(rx)=&self.pending{ui.spinner();if let Ok(r)=rx.try_recv(){self.pending=None;match r{Ok(a)=>self.proposal=Some(a),Err(e)=>self.status=e}}}
else if ui.add_enabled(valid(&self.rows)&&!key.trim().is_empty(),Button::new("AI 설계 요청")).clicked(){
let(tx,rx)=std::sync::mpsc::channel();self.pending=Some(rx);self.proposal=None;self.status.clear();
let key=key.trim().to_string();let prompt=format!("Concept ship electrical motor schedule. Balance active loads across two buses. Keep current tags and values unless requested. Return only JSON array of 1-32 rows [unique tag max 18 chars,input kW 0..5000,length m 0..5000,bus integer 0 or 1,signal integer 0 DI 1 DO 2 AI 3 AO]. Current {:?}. Request {}",self.rows,self.brief);
std::thread::spawn(move||{let body=serde_json::json!({"model":"gpt-4.1-mini","messages":[{"role":"user","content":prompt}]});
let _=tx.send(request(key,body).and_then(|v|serde_json::from_str::<Rows>(v["choices"][0]["message"]["content"].as_str().unwrap_or("")).ok().filter(valid).ok_or("회로 형식 오류 · 다시 요청하세요".into())));});}
ui.label(&self.status);
if let Some(r)=&self.proposal{ui.strong("AI 제안 · 전체 교체");for(n,p,m,b,s)in r{ui.label(format!("{n}  {p} kW  {m:.1} m  MSB-{} {}",b+1,IO[*s]));}
if ui.button("제안 적용").clicked(){let r=self.proposal.take().unwrap();self.apply(r);}}
});});
        let sum: f32 = self.rows.iter().map(|r| r.1).sum();
        let length: f32 = self.rows.iter().map(|r| r.2).sum();
        let max_vd: f32 = self
            .rows
            .iter()
            .map(|r| circuit_calc(r.1, r.2).2)
            .fold(0., f32::max);
        ui.colored_label(
            if max_vd > 5. { Color32::DARK_RED } else { NAVY },
            format!(
                "  {} 회로  |  440V 3상 60Hz  |  부하 합계 {sum:.1} kW  |  케이블 {length:.1} m  |  최대 전압강하 {max_vd:.2}% {}",
                self.rows.len(),
                if max_vd > 5. { "(5% 초과)" } else { "(적합)" }
            ),
        );
        if self.mode != 2 {
            self.show_graph(ui);
        }
        let mut table = "회로\t장비\t모선\tkW\t전류(A)\t규격(mm²)\t차단기\t전압강하(%)\t길이(m)\t신호\n".to_owned();
        for (i, (n, p, m, b, s)) in self.rows.iter().enumerate() {
            let (amps, cable, vd, mccb) = circuit_calc(*p, *m);
            table += &format!(
                "C-{:03}\t{n}\tMSB-{}\t{p:.1}\t{amps:.1}\t3C×{cable}\t{mccb}A\t{vd:.2}%\t{m:.1}\t{}-{:02}\n",
                i + 1,
                b + 1,
                IO[*s],
                i + 1
            );
        }
        ui.horizontal(|ui| {
            ui.strong("회로 · 케이블 · 입출력 목록");
            if ui.button("표 복사").clicked() {
                ui.ctx().copy_text(table.clone());
            }
        });
        ScrollArea::both().show(ui, |ui| {
            Grid::new("schedule")
                .striped(true)
                .spacing([24., 6.])
                .show(ui, |ui| {
                    for (i, row) in table.lines().enumerate() {
                        for col in row.split('\t') {
                            if i == 0 {
                                ui.strong(col);
                            } else if ui.selectable_label(i == self.selected + 1, col).clicked() {
                                self.selected = i - 1;
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    }
}
#[test]
fn schedule() {
    let mut rows = vec![("A".into(), 20., 10., 0, 1), ("B".into(), 20., 12., 0, 0)];
    balance(&mut rows);
    assert_ne!(rows[0].3, rows[1].3);
    assert!(valid(&rows));
    let (amps, cable, vd, mccb) = circuit_calc(20., 25.);
    assert!(amps > 30. && amps < 40.);
    assert!(cable >= 6. && mccb >= 40);
    assert!(vd > 0. && vd < 5.);
    rows[1].0 = "A".into();
    assert!(!valid(&rows));
}

impl Panel {
    pub fn initialize(&mut self, d: D, fit: &mut outfit::Fit) -> Rows {
        let eq = fit.equipment();
        let mut imported = Rows::new();
        if let Some(db) = eq.iter().find(|v| v[0] == 3.) {
            for (i, a) in eq.iter().enumerate() {
                if a[0] == 1. {
                    let m =
                        (db[1] - a[1]).abs() * d[0] * 0.0025 + (db[2] - a[2]).abs() * d[1] * 0.008;
                    imported.push((format!("P-{}", 101 + i), 15., m, 0, 1));
                }
            }
        }
        if self.rows.is_empty() {
            self.rows = imported.clone();
            for (i, p) in [45., 22., 11., 7.5].into_iter().enumerate() {
                self.rows
                    .push((format!("M-{}", 201 + i), p, 12. + i as f32 * 4., 0, 0));
            }
            balance(&mut self.rows);
        }
        imported
    }
}
