mod trials;
use super::*;
use electric::Rows;
pub type Snapshot = (
    D,
    [usize; 2],
    [f32; 16],
    f32,
    Vec<[f32; 3]>,
    usize,
    bool,
    Rows,
);
type Entry = (String, Snapshot);
type Advice = (String, String, bool, bool);
#[derive(Default)]
pub struct Manager {
    history: Vec<Entry>,
    loaded: bool,
    pub tab: usize,
    report: String,
    filter: usize,
    query: String,
    note: String,
    status: String,
    pending: Option<(Snapshot, std::sync::mpsc::Receiver<Result<Advice, String>>)>,
    advice: Option<(Snapshot, Advice)>,
}
impl Manager {
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}
pub fn valid(s: &Snapshot) -> bool {
    s.0.iter()
        .enumerate()
        .all(|(i, v)| (MIN[i]..=MAX[i]).contains(v))
        && s.0[3] <= s.0[2]
        && s.0[5].fract() == 0.
        && (1..=6).contains(&s.1[0])
        && (2..=24).contains(&s.1[1])
        && s.2.iter().all(|v| (0.0..=100.).contains(v))
        && (0.1..=5.).contains(&s.3)
        && outfit::valid(&s.4)
        && s.5 <= 300
        && electric::valid(&s.7)
}
fn path() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .with_file_name("versions.json")
}
fn corrected(s: &Snapshot, lengths: bool, balance: bool) -> Rows {
    let mut r = s.7.clone();
    if lengths {
        if let Ok(routes) = review::routes(s.0, &s.4) {
            for row in &mut r {
                if let Some(v) = routes.iter().find(|v| v.0 == row.0) {
                    row.2 = v.1;
                }
            }
        }
    }
    if balance {
        electric::balance(&mut r);
    }
    r
}
fn totals(r: &Rows) -> [f32; 2] {
    let mut v = [0.; 2];
    for a in r {
        v[a.3] += a.1;
    }
    v
}
fn diff(a: &Snapshot, b: &Snapshot) -> String {
    let mut changes = vec![];
    if a.0 != b.0 || a.1 != b.1 {
        changes.push("선체");
    }
    if a.2 != b.2 || a.3 != b.3 {
        changes.push("적재");
    }
    if a.4 != b.4 || a.5 != b.5 || a.6 != b.6 {
        changes.push("의장");
    }
    if a.7 != b.7 {
        changes.push("전장");
    }
    if changes.is_empty() {
        "현재와 동일".into()
    } else {
        changes.join(" · ")
    }
}
impl Studio {
    fn snapshot(&mut self) -> Snapshot {
        self.elec.initialize(self.d, &mut self.fit);
        (
            self.d,
            self.layout,
            self.fill,
            self.density,
            self.fit.items.clone(),
            if self.fit.dn == 0 { 100 } else { self.fit.dn },
            self.fit.route,
            self.elec.rows.clone(),
        )
    }
    fn load_history(&mut self) -> bool {
        let m = &mut self.manager;
        if !m.loaded {
            match std::fs::read(path()) {
                Ok(bytes) => match serde_json::from_slice::<Vec<Entry>>(&bytes) {
                    Ok(v) if v.iter().all(|e| valid(&e.1)) => m.history = v,
                    _ => {
                        m.status = "이력 형식 오류 · 원본 보존".into();
                        return false;
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    m.status = "이력 열기 실패".into();
                    return false;
                }
            }
            m.loaded = true;
        }
        true
    }
    pub fn archive(&mut self, name: &str) -> bool {
        if !self.load_history() {
            return false;
        }
        let s = self.snapshot();
        let m = &mut self.manager;
        if !valid(&s) {
            m.status = "입력 범위나 회로 태그를 확인하세요".into();
            return false;
        }
        m.history.push((name.into(), s));
        let tmp = path().with_extension("tmp");
        if std::fs::write(&tmp, serde_json::to_vec(&m.history).unwrap())
            .and_then(|_| std::fs::rename(tmp, path()))
            .is_err()
        {
            m.history.pop();
            m.status = "버전 저장 실패".into();
            return false;
        }
        m.status = format!("R{:03} 기록 완료", m.history.len());
        true
    }
    pub fn data_ui(&mut self, ui: &mut Ui) {
        self.load_history();
        let s = self.snapshot();
        let result = review::check(s.0, &s.4, &s.7);
        let loads = totals(&s.7);
        let green = rgb(0, 132, 119);
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("  {APP_NAME}   /   설계 데이터 관리"));
            ui.separator();
            for (i, t) in [
                "통합 목록",
                "버전 이력",
                "AI 자동 관리",
                "통합 시험",
                "자재·조달 (ERM)",
                "실증 선박 · 모듈 테스트",
            ]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.manager.tab, i, *t);
            }
        });
        ui.add_space(5.);
        ui.columns(4, |cols| {
            for (u, (title, value, color)) in cols.iter_mut().zip([
                ("선체 구획", format!("{} 개", s.0[5]), rgb(37, 94, 160)),
                ("의장 장비", format!("{} 대", s.4.len()), green),
                ("전장 회로", format!("{} 개", s.7.len()), rgb(86, 90, 158)),
                ("버전", format!("R{:03}", self.manager.history.len()), NAVY),
            ]) {
                Frame::new().fill(color).inner_margin(10).show(u, |ui| {
                    ui.set_width((ui.available_width() - 1.).max(60.));
                    ui.colored_label(Color32::WHITE, title);
                    ui.heading(RichText::new(value).color(Color32::WHITE));
                });
            }
        });
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            if let Err(e) = &result {
                ui.colored_label(Color32::DARK_RED, e);
            } else {
                ui.colored_label(green, "펌프 회로 검사 통과");
            }
            ui.separator();
            ui.label(format!(
                "MSB-1   {:.1} kW      MSB-2   {:.1} kW",
                loads[0], loads[1]
            ));
            if ui.button("통합 검토").clicked() {
                self.review = true;
            }
        });
        let (res, p) = ui.allocate_painter(vec2(ui.available_width(), 9.), Sense::hover());
        let mut a = res.rect;
        a.max.x = a.left() + a.width() * loads[0] / (loads[0] + loads[1]).max(0.01);
        p.rect_filled(res.rect, 0., green);
        p.rect_filled(a, 0., rgb(37, 94, 160));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.manager.note)
                    .hint_text("변경 내용")
                    .desired_width(190.),
            );
            if ui.button("버전 기록").clicked() {
                let n = self.manager.note.clone();
                if self.archive(if n.trim().is_empty() {
                    "수동 기록"
                } else {
                    &n
                }) {
                    self.manager.note.clear();
                }
            }
            ui.label(&self.manager.status);
        });
        ui.separator();
        match self.manager.tab {
            5 => {
                self.empirical_ui(ui);
            }
            4 => {
                let n = s.0[5] as usize;
                let hull_steel: f32 = (0..n).map(|k| block_steel_weight(s.0, s.1[0], k)).sum();
                let (pipe_len, pipe_kg, tray_len) = self.fit.summary(s.0);
                let eq_weight_t = s.4.len() as f32 * 1.85;
                let cable_len: f32 = s.7.iter().map(|r| r.2).sum();
                let cable_weight_t = (cable_len * 0.0022) + (tray_len * 0.012);
                let total_weight_t = hull_steel + eq_weight_t + pipe_kg / 1000. + cable_weight_t;
                // Rough conceptual material budget (kUSD)
                let hull_cost = hull_steel * 1.45;
                let eq_cost = s.4.len() as f32 * 28.0;
                let pipe_cost = pipe_len * 0.24;
                let elec_cost = cable_len * 0.08 + tray_len * 0.12 + s.7.len() as f32 * 4.5;
                let total_cost = hull_cost + eq_cost + pipe_cost + elec_cost;
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!(
                        "전 선박 통합 자재·조달 (ERM / MTO)   ·   추정 자재 총중량 {:.1} t   ·   추정 조달 예산 ${:.0}k",
                        total_weight_t, total_cost
                    ));
                    if ui.button("ERM 자재표 복사").clicked() {
                        let csv_mto = format!(
                            "분야\t품목\t수량/길이\t추정중량(t)\t추정예산(kUSD)\t상태\n선체·조립\tAH36 강판·부재 ({n}블록)\t{n} 블록\t{hull_steel:.1}\t{hull_cost:.1}\t발주 준비\n의장 장비\t탱크·펌프·밸브·분전반\t{} 대\t{eq_weight_t:.1}\t{eq_cost:.1}\t사양 확정\n의장 배관\t배관 DN{}\t{pipe_len:.1} m\t{:.2}\t{pipe_cost:.1}\t자재 집계\n전장·케이블\t전력케이블·트레이\t{cable_len:.1} m / {tray_len:.1} m\t{cable_weight_t:.2}\t{elec_cost:.1}\t물량 산출\n",
                            s.4.len(),
                            s.5,
                            pipe_kg / 1000.
                        );
                        ui.ctx().copy_text(csv_mto);
                        self.manager.status = "ERM 자재표를 복사했습니다".into();
                    }
                });
                // Visual tag breakdown bar (inspired by picture-159 Tag Browser)
                let counts = [
                    ("구획", n, rgb(37, 94, 160)),
                    ("의장", s.4.len(), green),
                    ("전장·계장", s.7.len(), rgb(86, 90, 158)),
                    ("블록", n, rgb(224, 138, 42)),
                ];
                let sum_tags: f32 = counts.iter().map(|c| c.1 as f32).sum::<f32>().max(1.);
                let (bar_r, bp) = ui.allocate_painter(vec2(ui.available_width(), 16.), Sense::hover());
                let mut cur_x = bar_r.rect.left();
                for (_, cnt, col) in counts {
                    let w = bar_r.rect.width() * cnt as f32 / sum_tags;
                    bp.rect_filled(
                        Rect::from_min_size(pos2(cur_x, bar_r.rect.top()), vec2(w, bar_r.rect.height())),
                        2.,
                        col,
                    );
                    cur_x += w;
                }
                ui.horizontal_wrapped(|ui| {
                    for (name, cnt, col) in counts {
                        ui.colored_label(col, format!("■ {name} {cnt}건"));
                    }
                });
                ui.separator();
                ScrollArea::vertical().show(ui, |ui| {
                    Grid::new("erm_mto")
                        .striped(true)
                        .min_col_width((ui.available_width() / 6.2).max(78.))
                        .spacing([12., 6.])
                        .show(ui, |ui| {
                            for h in ["분야", "품목", "수량 / 물량", "추정 중량", "추정 예산", "조달 상태"] {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for (disc, item, qty, wt, cost, st) in [
                                ("선체·조립", format!("선각 강재 ({n}개 블록)"), format!("갑판 {}층", s.1[0]), format!("{hull_steel:.1} t"), format!("${hull_cost:.0}k"), "발주 준비"),
                                ("의장 장비", "주요 기계·장비 패키지".into(), format!("{} 대", s.4.len()), format!("{eq_weight_t:.1} t"), format!("${eq_cost:.0}k"), "사양 검토"),
                                ("의장 배관", format!("배관 DN{} · 피팅", s.5), format!("{pipe_len:.1} m"), format!("{:.2} t", pipe_kg / 1000.), format!("${pipe_cost:.1}k"), "물량 집계"),
                                ("케이블 트레이", "300×60 사다리형 트레이".into(), format!("{tray_len:.1} m"), format!("{:.2} t", tray_len * 0.012), format!("${:.1}k", tray_len * 0.12), "물량 집계"),
                                ("전장·계장", "440V 전력·계장 케이블".into(), format!("{}회로 · {cable_len:.1} m", s.7.len()), format!("{:.2} t", cable_len * 0.0022), format!("${elec_cost:.1}k"), "사양 검토"),
                            ] {
                                ui.label(disc);
                                ui.label(item);
                                ui.label(qty);
                                ui.label(wt);
                                ui.label(cost);
                                ui.colored_label(green, st);
                                ui.end_row();
                            }
                        });
                });
            }
            3 => self.trials(ui),
            0 => {
                let mut records = vec![];
                for i in 0..s.0[5] as usize {
                    let cap = volume(s.0, s.0[2], i as f32 / s.0[5], (i + 1) as f32 / s.0[5]);
                    records.push((
                        1,
                        format!("C-{:02}", i + 1),
                        "구획".to_string(),
                        format!("{cap:.1} m³"),
                        format!("충전 {:.1} %", s.2[i]),
                        7,
                    ));
                }
                for (i, &a) in s.4.iter().enumerate() {
                    records.push((
                        2,
                        outfit::tag(i, a),
                        ["탱크", "펌프", "밸브", "분전반"][a[0] as usize].into(),
                        format!("X {:.1} %", a[1]),
                        format!("Y {:.1} %", a[2]),
                        8,
                    ));
                }
                for (n, p, m, b, _) in &s.7 {
                    records.push((
                        3,
                        n.clone(),
                        format!("MSB-{}", b + 1),
                        format!("{p:.1} kW"),
                        format!("{m:.2} m"),
                        9,
                    ));
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, n) in ["전체", "구획", "의장", "전장"].iter().enumerate() {
                        ui.selectable_value(&mut self.manager.filter, i, *n);
                    }
                    ui.add(
                        TextEdit::singleline(&mut self.manager.query)
                            .hint_text("태그 · 품목 검색")
                            .desired_width(160.),
                    );
                });
                let q = self.manager.query.to_lowercase();
                records.retain(|v| {
                    (self.manager.filter == 0 || self.manager.filter == v.0)
                        && format!("{} {}", v.1, v.2).to_lowercase().contains(&q)
                });
                if ui
                    .button(format!("검색 결과 {}건 복사", records.len()))
                    .clicked()
                {
                    let mut t = "태그\t품목\t값\t상세\n".to_string();
                    for (_, n, k, v, b, _) in &records {
                        t += &format!("{n}\t{k}\t{v}\t{b}\n");
                    }
                    ui.ctx().copy_text(t);
                }
                ScrollArea::both().show(ui, |ui| {
                    Grid::new("data")
                        .striped(true)
                        .min_col_width((ui.available_width() / 5.6).max(80.))
                        .spacing([10., 5.])
                        .show(ui, |ui| {
                            for h in ["태그", "품목 / 모선", "설계값", "상세", "연결 화면"]
                            {
                                ui.strong(h);
                            }
                            ui.end_row();
                            for (_, n, k, v, b, j) in records {
                                ui.label(n);
                                ui.label(k);
                                ui.label(v);
                                ui.label(b);
                                if ui.link(MODES[j]).clicked() {
                                    self.view = j;
                                }
                                ui.end_row();
                            }
                        });
                });
            }
            1 => {
                ui.label("현재와 다른 분야를 표시합니다. 복원 전 현재 버전이 자동 기록됩니다.");
                let mut restore = None;
                ScrollArea::vertical().show(ui, |ui| {
                    for (i, (name, v)) in self.manager.history.iter().enumerate().rev() {
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(format!("R{:03}  {name}", i + 1));
                            ui.label(diff(&s, v));
                            ui.label(format!(
                                "L {} m · 장비 {} · 회로 {}",
                                v.0[0],
                                v.4.len(),
                                v.7.len()
                            ));
                            if ui.button("복원").clicked() {
                                restore = Some(v.clone());
                            }
                        });
                        ui.separator();
                    }
                });
                if let Some(v) = restore {
                    if self.archive("복원 전 자동 기록") {
                        self.install_case(v);
                        self.manager.status = "복원 완료 · 저장 시 기본 설계에 반영".into();
                    }
                }
            }
            _ => {
                ui.label(
                    "AI가 변경 요약과 조치 순위를 작성합니다. 적용 전 현재 버전을 기록합니다.",
                );
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.key)
                            .password(true)
                            .hint_text("OpenAI API 키"),
                    );
                    ui.small("요청 시 현재 설계 수치와 태그, 검사 결과 전송");
                });
                let m = &mut self.manager;
                if let Some((base, rx)) = &m.pending {
                    ui.spinner();
                    if let Ok(reply) = rx.try_recv() {
                        match reply {
                            Ok(v) => m.advice = Some((base.clone(), v)),
                            Err(e) => m.status = e,
                        }
                        m.pending = None;
                    }
                } else if ui
                    .add_enabled(
                        !self.key.trim().is_empty(),
                        Button::new("AI 분석 및 관리안 생성"),
                    )
                    .clicked()
                {
                    let key = self.key.trim().to_string();
                    let change = m
                        .history
                        .last()
                        .map(|e| diff(&s, &e.1))
                        .unwrap_or("최초".into());
                    let prompt = format!(
                        "{APP_NAME} 한국어 선박 데이터 관리자. JSON 배열 [버전 제목 문자열, 우선순위별 조치 설명 문자열, 펌프 길이 동기화 여부 boolean, 모선 부하 균등배분 여부 boolean]만 반환. 실제 승인 판정 금지. 변경 분야 {change}, 검사 {result:?}, 모선 kW {loads:?}, 선체·구조·충전율·밀도·장비·DN·경로·회로: {s:?}"
                    );
                    let (tx, rx) = std::sync::mpsc::channel();
                    m.pending = Some((s.clone(), rx));
                    m.advice = None;
                    std::thread::spawn(move || {
                        let body = serde_json::json!({"model":"gpt-4.1-mini","messages":[{"role":"user","content":prompt}]});
                        let _ = tx.send(request(key, body).and_then(|v| {
                            serde_json::from_str::<Advice>(
                                v["choices"][0]["message"]["content"].as_str().unwrap_or(""),
                            )
                            .map_err(|_| "응답 형식 오류".into())
                        }));
                    });
                }
                let mut action = None;
                if let Some((base, (title, report, l, b))) = &m.advice {
                    if base != &s {
                        ui.label("설계가 변경되었습니다. 다시 분석하세요.");
                    } else {
                        ui.strong(title);
                        ScrollArea::vertical().max_height(110.).show(ui, |ui| {
                            ui.label(report);
                        });
                        action = Some((title.clone(), *l, *b));
                    }
                }
                if ui.button("로컬 자동 정리 미리보기").clicked() {
                    m.advice = Some((
                        s.clone(),
                        (
                            "로컬 정리".into(),
                            "펌프 길이 갱신 및 모선 균등 배분".into(),
                            true,
                            true,
                        ),
                    ));
                }
                if let Some((title, l, b)) = action {
                    let r = corrected(&s, l, b);
                    let t = totals(&r);
                    let count = r.iter().zip(&s.7).filter(|(a, b)| a != b).count();
                    ui.label(format!(
                        "변경 회로 {count}개 · 예상 부하 {:.1} / {:.1} kW",
                        t[0], t[1]
                    ));
                    if let Err(e) = review::check(s.0, &s.4, &r) {
                        ui.colored_label(Color32::DARK_RED, e);
                    } else if ui.button("검토안 적용 및 기록").clicked()
                        && self.archive("관리 전 자동 기록")
                    {
                        self.elec.rows = r;
                        self.archive(&title);
                        self.manager.advice = None;
                    }
                }
            }
        }
    }
}
#[test]
fn revisions() {
    let mut s: Snapshot = (
        INIT,
        [4, 7],
        [0.; 16],
        1.,
        vec![[3., 10., 50.], [1., 50., 50.]],
        100,
        false,
        vec![("P-102".into(), 15., 0., 0, 1)],
    );
    assert!(valid(&s));
    let original = s.clone();
    s.7 = corrected(&s, true, true);
    assert!(review::check(s.0, &s.4, &s.7).is_ok());
    assert_eq!(diff(&s, &original), "전장");
    assert_eq!(
        serde_json::from_str::<Snapshot>(&serde_json::to_string(&s).unwrap()).unwrap(),
        s
    );
}
