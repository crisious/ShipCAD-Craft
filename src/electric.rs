use super::*;
use std::path::Path;
// Tag, input kW, route metres, bus, signal kind
pub(super) type Rows = Vec<(String, f32, f32, usize, usize)>;
const IO: [&str; 4] = ["DI", "DO", "AI", "AO"];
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
                        let z = r.bottom() - 64.;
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
                        if self.mode == 0 {
                            p.rect_filled(
                                Rect::from_center_size(pos2(u, mid), vec2(12., 22.)),
                                0.,
                                Color32::WHITE,
                            );
                            line(&p, pos2(u, mid + 11.), pos2(u - 8., mid - 10.), c);
                            title(pos2(u + 28., mid), format!("Q{:02}", i + 1), NAVY);
                            p.circle(pos2(u, z), 15., Color32::WHITE, (1.6, c));
                            title(pos2(u, z), "M".into(), c);
                        } else {
                            p.rect(
                                Rect::from_center_size(pos2(u, mid), vec2(58., 22.)),
                                2.,
                                Color32::WHITE,
                                (1., c),
                                StrokeKind::Middle,
                            );
                            title(pos2(u, mid), format!("TB-{:02}", i + 1), c);
                            title(pos2(u, z + 6.), format!("{}-{:02}", IO[*signal], i + 1), c);
                        }
                        title(pos2(u, z + 30.), name.clone(), NAVY);
                        title(pos2(u, z + 48.), format!("{kw:.1} kW · {m:.1} m"), c);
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
        ui.colored_label(NAVY,format!("  {} 회로     |     부하 합계 {sum:.1} kW     |     케이블 {length:.1} m     ·     초기값은 예시",self.rows.len()));
        if self.mode != 2 {
            self.show_graph(ui);
        }
        let mut table = "회로\t장비\t모선\tkW\t길이(m)\t단자\t신호\n".to_owned();
        for (i, (n, p, m, b, s)) in self.rows.iter().enumerate() {
            table += &format!(
                "C-{:03}\t{n}\tMSB-{}\t{p:.2}\t{m:.2}\tTB-{:02}\t{}-{:02}\n",
                i + 1,
                b + 1,
                i + 1,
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
